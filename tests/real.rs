// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Calls to the real PISTE portal, with the default settings. Ignored by default; to run
//! them, set the credentials of a PISTE application and run
//! `cargo test --test real -- --ignored`. They fail when the API no longer accepts the
//! requests that the server builds.

use legifrance_mcp::{Api, Credentials, Legifrance, Settings, Texts};
use serde_json::{json, Map, Value};

fn api() -> Api {
    let s = Settings::load(None).unwrap();
    let creds = Credentials::from_env(&s).expect("credentials in the environment");
    Api::new(s, Some(creds)).unwrap()
}

fn args(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

/// The first string value of `key` that starts with `prefix`, anywhere in `v`.
fn find(v: &Value, key: &str, prefix: &str) -> Option<String> {
    match v {
        Value::Object(o) => o.iter().find_map(|(k, x)| match x {
            Value::String(t) if k == key && t.starts_with(prefix) => Some(t.clone()),
            _ => find(x, key, prefix),
        }),
        Value::Array(a) => a.iter().find_map(|x| find(x, key, prefix)),
        _ => None,
    }
}

#[tokio::test]
#[ignore = "needs the network and PISTE credentials"]
async fn the_check_route_answers() {
    let api = api();
    let (route, body) = (
        api.settings().check_route.clone(),
        api.settings().check_body.clone(),
    );
    let answer = api.post(&route, &body).await.unwrap();
    assert!(answer.is_object(), "{answer}");
}

#[tokio::test]
#[ignore = "needs the network and PISTE credentials"]
async fn a_dated_search_then_a_get_answer() {
    let server = Legifrance::new(api(), Texts::load(None).unwrap());
    let (text, err) = server
        .run(
            "legifrance_search",
            &args(
                json!({"query": "contrat", "fund": "CODE_DATE", "date": "2026-01-01",
                         "page_size": 3}),
            ),
        )
        .await;
    assert!(!err, "{text}");
    let found: Value = serde_json::from_str(&text).expect("a JSON answer");
    let id = find(&found, "id", "LEGIARTI").expect("an article in the results");
    let (text, err) = server.run("legifrance_get", &args(json!({"id": id}))).await;
    assert!(!err, "{text}");
    let text_id = find(&found, "id", "LEGITEXT").or_else(|| find(&found, "cid", "LEGITEXT"));
    if let Some(text_id) = text_id {
        let (text, err) = server
            .run("legifrance_get", &args(json!({"id": text_id})))
            .await;
        assert!(!err, "{}", &text[..text.len().min(500)]);
    }
}
