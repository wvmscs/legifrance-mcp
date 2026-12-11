// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The client of the Légifrance API: an OAuth 2 token of PISTE (client credentials),
//! kept in memory and renewed before its end, then JSON requests in POST.
//!
//! Logs (standard error) hold the route, the HTTP status and the duration, never the
//! body of a request or of an answer.

use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::config::Settings;

/// The credentials of a PISTE application.
#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
}

impl Credentials {
    /// From the environment variables that the settings name; `None` when one is
    /// missing or empty. Spaces and line ends around a value are removed: a value
    /// copied from a web page or written in a file often carries them, and PISTE then
    /// refuses the credentials.
    pub fn from_env(s: &Settings) -> Option<Self> {
        Self::from_lookup(s, |name| std::env::var(name).ok())
    }

    /// As `from_env`, with the values given by `lookup`.
    pub fn from_lookup(s: &Settings, lookup: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let get = |name: &str| {
            lookup(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Some(Self {
            client_id: get(&s.client_id_env)?,
            client_secret: get(&s.client_secret_env)?,
        })
    }
}

/// Why a call failed. The server turns it into a message for the model.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("no credentials")]
    NoCredentials,
    #[error("token refused: HTTP {status}: {detail}")]
    Token { status: u16, detail: String },
    #[error("token answer not readable: {0}")]
    TokenUnreadable(String),
    #[error("answer larger than {0} bytes")]
    TooLarge(usize),
    #[error("HTTP {status}: {detail}")]
    Http { status: u16, detail: String },
    #[error("rate limited")]
    RateLimited { retry_after: Option<String> },
    #[error("network: {0}")]
    Network(String),
}

struct Token {
    value: String,
    renew_at: Instant,
}

/// The client. One token for every call of the process.
pub struct Api {
    http: reqwest::Client,
    settings: Settings,
    credentials: Option<Credentials>,
    token: Mutex<Option<Token>>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Longest part of an error answer given back, in characters.
const DETAIL_CHARS: usize = 500;

impl Api {
    pub fn new(settings: Settings, credentials: Option<Credentials>) -> anyhow::Result<Self> {
        tls();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(settings.timeout_secs))
            .user_agent(concat!("legifrance-mcp/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            settings,
            credentials,
            token: Mutex::new(None),
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// POSTs `body` to `route` (relative to `api_url`) and gives the answer: JSON, or
    /// the text of the answer as a JSON string when it is not JSON.
    pub async fn post(&self, route: &str, body: &Value) -> Result<Value, ApiError> {
        let mut renewed = false;
        loop {
            let token = self.token(renewed).await?;
            let url = format!(
                "{}/{}",
                self.settings.api_url.trim_end_matches('/'),
                route.trim_start_matches('/')
            );
            let started = Instant::now();
            let answer = self
                .http
                .post(&url)
                .bearer_auth(&token)
                .header(reqwest::header::ACCEPT, "application/json")
                .json(body)
                .send()
                .await
                .map_err(|e| ApiError::Network(cause(&e)))?;
            let status = answer.status();
            eprintln!(
                "legifrance-mcp: {route} HTTP {} {} ms",
                status.as_u16(),
                started.elapsed().as_millis()
            );
            // A token that PISTE no longer accepts is renewed once.
            if status == reqwest::StatusCode::UNAUTHORIZED && !renewed {
                renewed = true;
                continue;
            }
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                let retry_after = answer
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                return Err(ApiError::RateLimited { retry_after });
            }
            let text = self.read(answer).await?;
            if !status.is_success() {
                return Err(ApiError::Http {
                    status: status.as_u16(),
                    detail: cut_chars(&text, DETAIL_CHARS),
                });
            }
            return Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)));
        }
    }

    /// A valid token: the one kept, or a new one when it is near its end or when
    /// `renew` is set.
    async fn token(&self, renew: bool) -> Result<String, ApiError> {
        let mut kept = self.token.lock().await;
        if let Some(t) = kept.as_ref() {
            if !renew && Instant::now() < t.renew_at {
                return Ok(t.value.clone());
            }
        }
        let c = self.credentials.as_ref().ok_or(ApiError::NoCredentials)?;
        let form = [
            ("grant_type", "client_credentials"),
            ("client_id", c.client_id.as_str()),
            ("client_secret", c.client_secret.as_str()),
            ("scope", self.settings.scope.as_str()),
        ];
        let body = form
            .iter()
            .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        let started = Instant::now();
        let answer = self
            .http
            .post(&self.settings.token_url)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|e| ApiError::Network(cause(&e)))?;
        let status = answer.status();
        eprintln!(
            "legifrance-mcp: token HTTP {} {} ms",
            status.as_u16(),
            started.elapsed().as_millis()
        );
        let text = self.read(answer).await?;
        if !status.is_success() {
            return Err(ApiError::Token {
                status: status.as_u16(),
                detail: cut_chars(&text, DETAIL_CHARS),
            });
        }
        let t: TokenAnswer =
            serde_json::from_str(&text).map_err(|e| ApiError::TokenUnreadable(e.to_string()))?;
        // Without `expires_in`, the token is used until PISTE refuses it (HTTP 401).
        let life = t.expires_in.map_or(Duration::MAX, |s| {
            Duration::from_secs(s.saturating_sub(self.settings.token_margin_secs))
        });
        let renew_at = Instant::now()
            .checked_add(life)
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(u32::MAX as u64));
        *kept = Some(Token {
            value: t.access_token.clone(),
            renew_at,
        });
        Ok(t.access_token)
    }
}

impl Api {
    /// The body of an answer, at most `max_response_bytes`, read piece by piece.
    async fn read(&self, mut answer: reqwest::Response) -> Result<String, ApiError> {
        let max = self.settings.max_response_bytes;
        if answer.content_length().is_some_and(|n| n > max as u64) {
            return Err(ApiError::TooLarge(max));
        }
        let mut body = Vec::new();
        while let Some(piece) = answer
            .chunk()
            .await
            .map_err(|e| ApiError::Network(cause(&e)))?
        {
            if body.len() + piece.len() > max {
                return Err(ApiError::TooLarge(max));
            }
            body.extend_from_slice(&piece);
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

/// Makes `ring` the TLS provider of the process (rustls, no aws-lc, no OpenSSL).
///
/// rustls 0.23.48 marks the `ring` provider deprecated because it has no post-quantum
/// key exchange. It is kept on purpose, as in the other programs of the project:
/// `aws-lc-rs` needs a C toolchain and CMake to build for each target.
#[allow(deprecated)]
fn tls() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // Fails only when a provider is already installed, which is what we want.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// The error and its causes, on one line.
fn cause(e: &dyn std::error::Error) -> String {
    let mut text = e.to_string();
    let mut source = e.source();
    while let Some(s) = source {
        text.push_str(": ");
        text.push_str(&s.to_string());
        source = s.source();
    }
    text
}

/// `application/x-www-form-urlencoded` encoding of one value.
fn form_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The first `max` characters of `text`.
pub fn cut_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => text[..i].to_owned(),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_values_are_encoded() {
        assert_eq!(form_encode("a b&c=d/é"), "a+b%26c%3Dd%2F%C3%A9");
        assert_eq!(form_encode("client_credentials"), "client_credentials");
    }

    #[test]
    fn a_refused_token_shows_the_answer_of_piste() {
        let e = ApiError::Token {
            status: 400,
            detail: r#"{"error":"invalid_client"}"#.into(),
        };
        assert_eq!(
            e.to_string(),
            r#"token refused: HTTP 400: {"error":"invalid_client"}"#
        );
    }

    #[test]
    fn credentials_lose_the_spaces_around_them() {
        let s = Settings::load(None).unwrap();
        let env = |id: &'static str, secret: &'static str| {
            let (id_env, secret_env) = (s.client_id_env.clone(), s.client_secret_env.clone());
            move |name: &str| {
                (name == id_env)
                    .then(|| id.to_owned())
                    .or_else(|| (name == secret_env).then(|| secret.to_owned()))
            }
        };
        let c = Credentials::from_lookup(&s, env("  made-up-id\n", "\tmade-up-secret ")).unwrap();
        assert_eq!(
            (c.client_id.as_str(), c.client_secret.as_str()),
            ("made-up-id", "made-up-secret")
        );
        assert!(Credentials::from_lookup(&s, env("made-up-id", "   ")).is_none());
    }

    #[test]
    fn cut_keeps_whole_characters() {
        assert_eq!(cut_chars("éàü", 2), "éà");
        assert_eq!(cut_chars("ab", 5), "ab");
    }
}
