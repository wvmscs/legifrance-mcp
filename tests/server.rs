// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The MCP server against a fake PISTE (token and API), over an in-memory pipe.
//! No network: the fake listens on the loopback address of the test.

use std::sync::{Arc, Mutex};

use legifrance_mcp::{Api, Credentials, Legifrance, Settings, Texts};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// One request seen by the fake: path, headers (lower case) and body.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    auth: String,
    body: String,
}

/// What the fake answers.
#[derive(Clone, Copy)]
enum Mode {
    Normal,
    /// The first API call answers 401, as for a token that PISTE revoked.
    RevokeOnce,
    /// Every API call answers 429, with Retry-After in seconds.
    Quota,
    /// Every API call answers 429, with Retry-After as an HTTP date.
    QuotaDate,
    /// Every API call answers a JSON string of 3,000 bytes.
    Big,
}

async fn fake_piste(mode: Mode) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    tokio::spawn(async move {
        let mut tokens = 0u32;
        let mut api_calls = 0u32;
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            // One request per connection is enough: the answer closes it.
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head, body) = loop {
                let n = sock.read(&mut chunk).await.unwrap();
                if n == 0 {
                    break (String::new(), String::new());
                }
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let head = text[..end].to_owned();
                    let len: usize = head
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse().ok())?
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len {
                        let body = String::from_utf8_lossy(&buf[end + 4..end + 4 + len]);
                        break (head, body.to_string());
                    }
                }
            };
            let path = head
                .lines()
                .next()
                .unwrap_or("")
                .split(' ')
                .nth(1)
                .unwrap_or("")
                .to_owned();
            let auth = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("authorization")
                        .then(|| v.trim().to_owned())
                })
                .unwrap_or_default();
            log.lock().unwrap().push(Seen {
                path: path.clone(),
                auth: auth.clone(),
                body: body.clone(),
            });
            let (status, extra, answer) = if path == "/token" {
                tokens += 1;
                (
                    "200 OK",
                    "",
                    json!({"access_token": format!("tok{tokens}"), "expires_in": 3600}).to_string(),
                )
            } else {
                api_calls += 1;
                match mode {
                    Mode::Quota => ("429 Too Many Requests", "Retry-After: 7\r\n", String::new()),
                    Mode::QuotaDate => (
                        "429 Too Many Requests",
                        "Retry-After: Fri, 11 Dec 2026 23:00:00 GMT\r\n",
                        String::new(),
                    ),
                    Mode::Big => ("200 OK", "", format!("\"{}\"", "y".repeat(2998))),
                    Mode::RevokeOnce if api_calls == 1 => ("401 Unauthorized", "", String::new()),
                    _ => {
                        let route = path.trim_start_matches("/lf/");
                        let big = "x".repeat(200);
                        (
                            "200 OK",
                            "",
                            json!({"route": route, "text": big}).to_string(),
                        )
                    }
                }
            };
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let _ = sock.write_all(reply.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    (url, seen)
}

/// Settings that point at the fake, with `extra` TOML on top.
fn settings(url: &str, extra: &str) -> Settings {
    let dir = std::env::temp_dir().join(format!(
        "legifrance-mcp-test-{}-{}",
        std::process::id(),
        url.rsplit(':').next().unwrap()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    std::fs::write(
        &file,
        format!("token_url = \"{url}/token\"\napi_url = \"{url}/lf/\"\n{extra}"),
    )
    .unwrap();
    let s = Settings::load(Some(&file)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    s
}

fn credentials() -> Option<Credentials> {
    Some(Credentials {
        client_id: "made-up id".into(),
        client_secret: "made-up&secret".into(),
    })
}

/// A client that speaks JSON-RPC lines to the server.
struct Client {
    lines: tokio::io::Lines<BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>>,
    write: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    next: u64,
}

impl Client {
    async fn start(server: Legifrance) -> Self {
        let (client, srv) = tokio::io::duplex(1 << 20);
        tokio::spawn(async move {
            let (r, w) = tokio::io::split(srv);
            if let Ok(running) = server.serve((r, w)).await {
                let _ = running.waiting().await;
            }
        });
        let (read, write) = tokio::io::split(client);
        let mut c = Self {
            lines: BufReader::new(read).lines(),
            write,
            next: 0,
        };
        let init = c
            .request(
                "initialize",
                json!({"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "test", "version": "1"}}),
            )
            .await;
        assert_eq!(init["serverInfo"]["name"], "legifrance-mcp");
        assert!(init["instructions"]
            .as_str()
            .unwrap()
            .contains("legifrance_search"));
        c.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        c
    }

    async fn send(&mut self, v: Value) {
        self.write
            .write_all(format!("{v}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line = self.lines.next_line().await.unwrap().unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"] == id {
                return v["result"].clone();
            }
        }
    }

    /// Calls a tool; its text and whether it is an error.
    async fn call(&mut self, name: &str, args: Value) -> (String, bool) {
        let r = self
            .request("tools/call", json!({"name": name, "arguments": args}))
            .await;
        (
            r["content"][0]["text"].as_str().unwrap_or("").to_owned(),
            r["isError"].as_bool().unwrap_or(false),
        )
    }
}

fn server(s: Settings, creds: Option<Credentials>) -> Legifrance {
    Legifrance::new(Api::new(s, creds).unwrap(), Texts::load(None).unwrap())
}

#[tokio::test]
async fn tools_are_listed_read_only_with_their_settings() {
    let (url, _) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let list = c.request("tools/list", json!({})).await;
    let tools = list["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["legifrance_search", "legifrance_get", "legifrance_call"]
    );
    for t in tools {
        assert_eq!(t["annotations"]["readOnlyHint"], true, "{t}");
        assert!(!t["description"].as_str().unwrap().contains('{'), "{t}");
    }
    let search = &tools[0]["inputSchema"]["properties"];
    assert_eq!(search["page_size"]["maximum"], 100);
    assert!(search["fund"]["enum"]
        .as_array()
        .unwrap()
        .contains(&json!("JORF")));
    assert!(tools[1]["description"]
        .as_str()
        .unwrap()
        .contains("LEGIARTI"));
}

#[tokio::test]
async fn a_search_gets_a_token_then_posts_the_query() {
    let (url, seen) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call(
            "legifrance_search",
            json!({"query": "congé parental", "fund": "CODE_DATE", "date": "2026-01-01",
                   "page_size": 500}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(text.contains("\"route\":\"search\""), "{text}");

    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[0].path, "/token");
    assert!(seen[0].body.contains("grant_type=client_credentials"));
    assert!(seen[0].body.contains("client_secret=made-up%26secret"));
    assert!(seen[0].body.contains("scope=openid"));
    assert_eq!(seen[1].path, "/lf/search");
    assert_eq!(seen[1].auth, "Bearer tok1");
    let body: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(body["fond"], "CODE_DATE");
    let r = &body["recherche"];
    assert_eq!(r["pageSize"], 100, "clamped to max_page_size");
    assert_eq!(r["sort"], "PERTINENCE");
    assert_eq!(r["champs"][0]["typeChamp"], "ALL");
    assert_eq!(r["champs"][0]["criteres"][0]["valeur"], "congé parental");
    assert_eq!(r["filtres"][0]["facette"], "DATE_VERSION");
    assert_eq!(r["filtres"][0]["singleDate"], "2026-01-01");
}

#[tokio::test]
async fn the_token_is_kept_then_renewed_after_a_refusal() {
    let (url, seen) = fake_piste(Mode::RevokeOnce).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call("legifrance_get", json!({"id": "LEGIARTI000006419292"}))
        .await;
    assert!(!err, "{text}");
    let (_, err) = c
        .call("legifrance_get", json!({"id": "JORFTEXT000000000001"}))
        .await;
    assert!(!err);
    let seen = seen.lock().unwrap().clone();
    let paths: Vec<_> = seen.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/token",
            "/lf/consult/getArticle",
            "/token",
            "/lf/consult/getArticle",
            "/lf/consult/jorf"
        ]
    );
    assert_eq!(seen[3].auth, "Bearer tok2");
    assert_eq!(seen[4].auth, "Bearer tok2");
    assert_eq!(seen[4].body, r#"{"textCid":"JORFTEXT000000000001"}"#);
}

#[tokio::test]
async fn get_adds_the_date_where_the_route_takes_one() {
    let (url, seen) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (_, err) = c
        .call(
            "legifrance_get",
            json!({"id": "LEGITEXT000006070721", "date": "2020-05-01"}),
        )
        .await;
    assert!(!err);
    let (text, err) = c.call("legifrance_get", json!({"id": "ABC123"})).await;
    assert!(
        err && text.contains("ABC123") && text.contains("legifrance_call"),
        "{text}"
    );
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[1].path, "/lf/consult/legiPart");
    let body: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(
        body,
        json!({"textId": "LEGITEXT000006070721", "date": "2020-05-01"})
    );
}

#[tokio::test]
async fn call_keeps_to_the_allowed_routes() {
    let (url, seen) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call(
            "legifrance_call",
            json!({"route": "/list/code", "body": {"pageSize": 5}}),
        )
        .await;
    assert!(!err, "{text}");
    let (text, err) = c
        .call("legifrance_call", json!({"route": "admin/delete"}))
        .await;
    assert!(err && text.contains("admin/delete"), "{text}");
    let (_, err) = c
        .call(
            "legifrance_call",
            json!({"route": "consult/%2e%2e/%2E%2e/other/x"}),
        )
        .await;
    assert!(err, "an encoded dot-dot is refused");
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2, "the refused route reached nothing");
    assert_eq!(seen[1].path, "/lf/list/code");
    assert_eq!(seen[1].body, r#"{"pageSize":5}"#);
}

#[tokio::test]
async fn long_answers_are_cut_and_quota_is_reported() {
    let (url, _) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(
        settings(&url, "max_answer_chars = 50\n"),
        credentials(),
    ))
    .await;
    let (text, err) = c
        .call("legifrance_call", json!({"route": "list/code"}))
        .await;
    assert!(!err);
    assert!(text.contains("Answer cut"), "{text}");
    assert!(text.starts_with("{\"route\":\"list/code\""), "{text}");

    let (url, _) = fake_piste(Mode::Quota).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call("legifrance_call", json!({"route": "list/code"}))
        .await;
    assert!(
        err && text.contains("429") && text.contains("Wait 7 s"),
        "{text}"
    );

    let (url, _) = fake_piste(Mode::QuotaDate).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call("legifrance_call", json!({"route": "list/code"}))
        .await;
    assert!(err && text.contains("until Fri, 11 Dec 2026"), "{text}");
}

#[tokio::test]
async fn answers_over_the_byte_limit_are_refused() {
    let (url, _) = fake_piste(Mode::Big).await;
    let mut c = Client::start(server(
        settings(&url, "max_response_bytes = 1000\n"),
        credentials(),
    ))
    .await;
    let (text, err) = c
        .call("legifrance_call", json!({"route": "list/code"}))
        .await;
    assert!(err && text.contains("1000 bytes"), "{text}");

    let (url, _) = fake_piste(Mode::Big).await;
    let mut c = Client::start(server(settings(&url, ""), credentials())).await;
    let (text, err) = c
        .call("legifrance_call", json!({"route": "list/code"}))
        .await;
    assert!(!err && text.len() == 2998, "a JSON string is given as text");
}

#[tokio::test]
async fn without_credentials_the_model_is_told_what_is_missing() {
    let (url, seen) = fake_piste(Mode::Normal).await;
    let mut c = Client::start(server(settings(&url, ""), None)).await;
    let (text, err) = c.call("legifrance_search", json!({"query": "bail"})).await;
    assert!(err);
    assert!(text.contains("LEGIFRANCE_CLIENT_ID"), "{text}");
    assert!(seen.lock().unwrap().is_empty());
    let (text, err) = c.call("legifrance_search", json!({"query": " "})).await;
    assert!(err && text.contains("query"), "{text}");
    let (text, err) = c
        .call("legifrance_search", json!({"query": "bail", "fund": "XX"}))
        .await;
    assert!(
        err && text.contains("fund") && text.contains("JORF"),
        "{text}"
    );
    let (text, err) = c
        .call(
            "legifrance_search",
            json!({"query": "bail", "date": "1/2/2026"}),
        )
        .await;
    assert!(err && text.contains("YYYY-MM-DD"), "{text}");
    let (text, err) = c
        .call("legifrance_search", json!({"query": "bail", "page": -2}))
        .await;
    assert!(err && text.contains("page"), "{text}");
}
