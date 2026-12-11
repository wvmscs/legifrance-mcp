// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings and texts: the defaults built into the program, with the keys of an
//! operator's file on top.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

/// The default settings (`defaults/settings.toml`).
pub const DEFAULT_SETTINGS: &str = include_str!("../defaults/settings.toml");

/// The default texts for the model (`defaults/texts.toml`).
pub const DEFAULT_TEXTS: &str = include_str!("../defaults/texts.toml");

/// How the server reaches the API, and its limits. Explained in `defaults/settings.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub token_url: String,
    pub api_url: String,
    pub scope: String,
    pub client_id_env: String,
    pub client_secret_env: String,
    pub timeout_secs: u64,
    pub token_margin_secs: u64,
    pub max_response_bytes: usize,
    pub max_answer_chars: usize,
    pub default_page_size: u32,
    pub max_page_size: u32,
    pub default_sort: String,
    pub fields: Vec<String>,
    pub matches: Vec<String>,
    pub default_field: String,
    pub default_match: String,
    pub funds: Vec<String>,
    pub call_routes: Vec<String>,
    pub check_route: String,
    pub check_body: serde_json::Value,
    pub get: Vec<GetRoute>,
}

/// The route that reads a document whose identifier starts with `prefix`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetRoute {
    pub prefix: String,
    pub route: String,
    pub key: String,
    #[serde(default)]
    pub date: bool,
    #[serde(default = "date_key")]
    pub date_key: String,
}

fn date_key() -> String {
    "date".to_owned()
}

impl Settings {
    /// The defaults, with the keys of `file` on top.
    pub fn load(file: Option<&Path>) -> Result<Self> {
        let table = merged(DEFAULT_SETTINGS, file)?;
        let s: Settings = table.try_into().context("settings not valid")?;
        s.check()?;
        Ok(s)
    }

    fn check(&self) -> Result<()> {
        if self.default_page_size == 0 || self.default_page_size > self.max_page_size {
            bail!("default_page_size must be between 1 and max_page_size");
        }
        if self.max_answer_chars == 0 || self.max_response_bytes == 0 || self.timeout_secs == 0 {
            bail!("max_answer_chars, max_response_bytes and timeout_secs must be more than 0");
        }
        if self.funds.is_empty() {
            bail!("funds must hold at least one collection (fonds)");
        }
        if !self.fields.contains(&self.default_field) {
            bail!("default_field must be one of fields");
        }
        if !self.matches.contains(&self.default_match) {
            bail!("default_match must be one of matches");
        }
        if self.call_routes.iter().any(|r| !route_form(r)) {
            bail!("each value of call_routes must be a route: letters, digits, '/', '_', '-'");
        }
        if !route_form(&self.check_route) || !self.check_body.is_object() {
            bail!("check_route must be a route and check_body a table");
        }
        for g in &self.get {
            if g.prefix.is_empty() || !route_form(&g.route) || g.key.is_empty() {
                bail!("each [[get]] needs a prefix, a route and a key");
            }
        }
        Ok(())
    }

    /// The route for an identifier: the longest prefix that matches.
    pub fn route_for(&self, id: &str) -> Option<&GetRoute> {
        self.get
            .iter()
            .filter(|g| id.starts_with(&g.prefix))
            .max_by_key(|g| g.prefix.len())
    }

    /// Whether `legifrance_call` may use `route`: a route of the allowed form that
    /// starts with one of `call_routes`.
    pub fn route_allowed(&self, route: &str) -> bool {
        route_form(route)
            && self
                .call_routes
                .iter()
                .any(|r| route.starts_with(r.as_str()))
    }
}

/// A route of the API: parts of letters, digits, `_` and `-`, joined by `/` (a final
/// `/` is allowed). No dot, `%`, `?`, `#` or `\`: nothing that a URL parser can turn
/// into another path, and nothing else that could carry text into the log.
pub fn route_form(route: &str) -> bool {
    let route = route.strip_suffix('/').unwrap_or(route);
    !route.is_empty()
        && route.split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

/// The keys of `[messages]`; a texts file with another key is refused.
pub const MESSAGE_KEYS: &[&str] = &[
    "cut",
    "no_credentials",
    "token_failed",
    "token_unreadable",
    "http_error",
    "rate_limited",
    "wait_seconds",
    "wait_until",
    "wait_unknown",
    "too_large",
    "network",
    "arg_required",
    "arg_list",
    "arg_object",
    "arg_number",
    "arg_date",
    "arg_choice",
    "unknown_tool",
    "unknown_prefix",
    "route_refused",
];

/// The texts for the model. Explained in `defaults/texts.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texts {
    pub server: ServerTexts,
    pub tools: BTreeMap<String, ToolTexts>,
    pub messages: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerTexts {
    pub instructions: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolTexts {
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

impl Texts {
    /// The defaults, with the keys of `file` on top.
    pub fn load(file: Option<&Path>) -> Result<Self> {
        let table = merged(DEFAULT_TEXTS, file)?;
        let t: Texts = table.try_into().context("texts not valid")?;
        if let Some(k) = t
            .messages
            .keys()
            .find(|k| !MESSAGE_KEYS.contains(&k.as_str()))
        {
            bail!("texts not valid: unknown message {k}");
        }
        if let Some(name) = t
            .tools
            .keys()
            .find(|n| !crate::server::TOOLS.contains(&n.as_str()))
        {
            bail!("texts not valid: unknown tool {name}");
        }
        Ok(t)
    }

    /// The message `key`, with each `{name}` replaced by its value.
    pub fn message(&self, key: &str, values: &[(&str, &str)]) -> String {
        let text = self.messages.get(key).map(String::as_str).unwrap_or(key);
        fill(text, values)
    }

    /// The texts of tool `name`. Every tool of the server has texts in the defaults.
    pub fn tool(&self, name: &str) -> ToolTexts {
        self.tools.get(name).cloned().unwrap_or_else(|| ToolTexts {
            title: name.to_owned(),
            description: String::new(),
            params: BTreeMap::new(),
        })
    }
}

/// `text` with each `{name}` replaced by its value.
///
/// One pass from left to right: a value is never read again, so a value that holds
/// `{name}` (text from the model) stays as it is.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let known = after.find('}').and_then(|close| {
            let name = &after[..close];
            values
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v, close))
        });
        match known {
            Some((value, close)) => {
                out.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The table of `defaults`, with the keys of `file` on top. Tables merge key by key;
/// any other value (a list included) replaces the default.
fn merged(defaults: &str, file: Option<&Path>) -> Result<toml::Table> {
    let mut base: toml::Table = defaults.parse().context("built-in defaults not valid")?;
    if let Some(path) = file {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        let top: toml::Table = text
            .parse()
            .with_context(|| format!("{} is not valid TOML", path.display()))?;
        merge(&mut base, top);
    }
    Ok(base)
}

fn merge(base: &mut toml::Table, top: toml::Table) {
    for (k, v) in top {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(t)) => merge(b, t),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_load() {
        let s = Settings::load(None).unwrap();
        assert!(s.api_url.starts_with("https://"));
        assert!(s.funds.contains(&"ALL".to_owned()));
        let t = Texts::load(None).unwrap();
        for name in crate::server::TOOLS {
            assert!(t.tools.contains_key(*name), "no texts for {name}");
        }
        for key in MESSAGE_KEYS {
            assert!(t.messages.contains_key(*key), "no message {key}");
        }
    }

    #[test]
    fn a_file_changes_only_its_keys() {
        let dir = std::env::temp_dir().join(format!("legifrance-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.toml");
        std::fs::write(
            &file,
            "max_answer_chars = 5\ncall_routes = [\"consult/\"]\n",
        )
        .unwrap();
        let s = Settings::load(Some(&file)).unwrap();
        assert_eq!(s.max_answer_chars, 5);
        assert_eq!(s.call_routes, ["consult/"]);
        assert_eq!(s.scope, "openid");

        std::fs::write(&file, "[tools.legifrance_get]\ntitle = \"Lire\"\n").unwrap();
        let t = Texts::load(Some(&file)).unwrap();
        assert_eq!(t.tool("legifrance_get").title, "Lire");
        assert!(!t.tool("legifrance_get").description.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let dir = std::env::temp_dir().join(format!("legifrance-mcp-k-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.toml");
        std::fs::write(&file, "max_answer_char = 5\n").unwrap();
        assert!(Settings::load(Some(&file)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn routes_and_prefixes() {
        let s = Settings::load(None).unwrap();
        assert_eq!(
            s.route_for("LEGIARTI000006419292").unwrap().route,
            "consult/getArticle"
        );
        assert!(s.route_for("LEGITEXT000006070721").unwrap().date);
        assert!(s.route_for("XYZ").is_none());
        assert!(s.route_allowed("consult/code/tableMatieres"));
        assert!(s.route_allowed("list/code"));
        assert!(!s.route_allowed("admin/x"));
        assert!(!s.route_allowed("consult/../x"));
        assert!(!s.route_allowed("consult/%2e%2e/%2E%2e/other"));
        assert!(!s.route_allowed("consult/x?y=1"));
        assert!(!s.route_allowed("consult//x"));
        assert!(!s.route_allowed("consult/x\ny"));
    }

    #[test]
    fn settings_that_open_everything_are_refused() {
        let dir = std::env::temp_dir().join(format!("legifrance-mcp-o-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.toml");
        for bad in [
            "call_routes = [\"\"]\n",
            "timeout_secs = 0\n",
            "[[get]]\nprefix = \"\"\nroute = \"consult/x\"\nkey = \"id\"\n",
            "default_field = \"NOPE\"\n",
        ] {
            std::fs::write(&file, bad).unwrap();
            assert!(Settings::load(Some(&file)).is_err(), "{bad}");
        }
        std::fs::write(&file, "[messages]\ncutt = \"x\"\n").unwrap();
        assert!(Texts::load(Some(&file)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn values_are_not_filled_again() {
        let t = fill(
            "route {route}, allowed {routes}",
            &[("route", "x{routes}"), ("routes", "a/")],
        );
        assert_eq!(t, "route x{routes}, allowed a/");
        assert_eq!(fill("{a} {b} {", &[("a", "1")]), "1 {b} {");
        assert_eq!(fill("é{a}ü", &[("a", "1")]), "é1ü");
    }

    #[test]
    fn messages_are_filled() {
        let t = Texts::load(None).unwrap();
        let m = t.message("route_refused", &[("route", "x/y"), ("routes", "consult/")]);
        assert!(m.contains("x/y") && m.contains("consult/") && !m.contains('{'));
    }
}
