// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The MCP server: three read-only tools over the Légifrance API.

use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{json, Map, Value};

use crate::api::{cut_chars, Api, ApiError};
use crate::config::{fill, Texts};

/// The names of the tools.
pub const TOOLS: &[&str] = &["legifrance_search", "legifrance_get", "legifrance_call"];

/// The server: the API client and the texts for the model.
#[derive(Clone)]
pub struct Legifrance {
    api: Arc<Api>,
    texts: Arc<Texts>,
}

impl Legifrance {
    pub fn new(api: Api, texts: Texts) -> Self {
        Self {
            api: Arc::new(api),
            texts: Arc::new(texts),
        }
    }

    /// The tools, with their texts and the values of the settings.
    pub fn tools(&self) -> Vec<Tool> {
        let s = self.api.settings();
        let prefixes = self.prefixes();
        let routes = s.call_routes.join(", ");
        let funds = s.funds.join(", ");
        let fields = s.fields.join(", ");
        let matches = s.matches.join(", ");
        let values: &[(&str, &str)] = &[
            ("prefixes", &prefixes),
            ("routes", &routes),
            ("funds", &funds),
            ("fields", &fields),
            ("matches", &matches),
            ("default_sort", &s.default_sort),
        ];
        TOOLS
            .iter()
            .map(|name| {
                let t = self.texts.tool(name);
                let p = |k: &str| fill(t.params.get(k).map_or("", String::as_str), values);
                let schema = match *name {
                    "legifrance_search" => json!({
                        "type": "object",
                        "properties": {
                            "query": {"type": "string", "description": p("query")},
                            "fund": {"type": "string", "enum": s.funds, "default": s.funds[0],
                                     "description": p("fund")},
                            "page": {"type": "integer", "minimum": 1, "default": 1,
                                     "description": p("page")},
                            "page_size": {"type": "integer", "minimum": 1,
                                          "maximum": s.max_page_size,
                                          "default": s.default_page_size,
                                          "description": p("page_size")},
                            "date": {"type": "string", "description": p("date")},
                            "field": {"type": "string", "enum": s.fields,
                                      "default": s.default_field,
                                      "description": p("field")},
                            "match": {"type": "string", "enum": s.matches,
                                      "default": s.default_match,
                                      "description": p("match")},
                            "sort": {"type": "string", "default": s.default_sort,
                                     "description": p("sort")},
                            "filters": {"type": "array", "items": {"type": "object"},
                                        "description": p("filters")}
                        },
                        "required": ["query"]
                    }),
                    "legifrance_get" => json!({
                        "type": "object",
                        "properties": {
                            "id": {"type": "string", "description": p("id")},
                            "date": {"type": "string", "description": p("date")}
                        },
                        "required": ["id"]
                    }),
                    _ => json!({
                        "type": "object",
                        "properties": {
                            "route": {"type": "string", "description": p("route")},
                            "body": {"type": "object", "description": p("body")}
                        },
                        "required": ["route"]
                    }),
                };
                let schema = match schema {
                    Value::Object(m) => m,
                    _ => Map::new(),
                };
                let description = fill(t.description.trim(), values);
                Tool::new(*name, description, Arc::new(schema))
                    .with_title(t.title.clone())
                    .with_annotations(
                        ToolAnnotations::with_title(t.title.clone())
                            .read_only(true)
                            .destructive(false),
                    )
            })
            .collect()
    }

    /// Runs tool `name`; the text for the model, and whether it is an error.
    pub async fn run(&self, name: &str, args: &Map<String, Value>) -> (String, bool) {
        let request = match name {
            "legifrance_search" => self.search_request(args),
            "legifrance_get" => self.get_request(args),
            "legifrance_call" => self.call_request(args),
            _ => Err(self.texts.message("unknown_tool", &[("name", name)])),
        };
        let (route, body) = match request {
            Ok(r) => r,
            Err(message) => return (message, true),
        };
        match self.api.post(&route, &body).await {
            Ok(answer) => (self.answer(&answer), false),
            Err(e) => (self.error(&route, e), true),
        }
    }

    fn required(&self, name: &str) -> String {
        self.texts.message("arg_required", &[("name", name)])
    }

    /// The text argument `name`, which must be one of `choices`; `default` when absent.
    fn choice<'a>(
        &self,
        args: &'a Map<String, Value>,
        name: &str,
        choices: &'a [String],
        default: &'a str,
    ) -> Result<&'a str, String> {
        let value = text_arg(args, name).unwrap_or(default);
        if choices.iter().any(|c| c == value) {
            Ok(value)
        } else {
            Err(self.texts.message(
                "arg_choice",
                &[("name", name), ("choices", &choices.join(", "))],
            ))
        }
    }

    fn number(&self, args: &Map<String, Value>, name: &str) -> Result<Option<u64>, String> {
        number_arg(args, name).map_err(|()| self.texts.message("arg_number", &[("name", name)]))
    }

    fn date(&self, args: &Map<String, Value>, name: &str) -> Result<Option<String>, String> {
        match text_arg(args, name) {
            None => Ok(None),
            Some(d) if is_date(d) => Ok(Some(d.to_owned())),
            Some(d) => Err(self
                .texts
                .message("arg_date", &[("name", name), ("value", d)])),
        }
    }

    /// The body of `search`. Its form follows `SearchRequestDTO`,
    /// `RechercheSpecifiqueDTO`, `ChampDTO`, `CritereDTO` and `FiltreDTO` of the API
    /// description (PISTE OpenAPI, as generated in pylegifrance 1.7.2,
    /// `models/generated/model.py`): `operateur` "ET" joins the criteria and the fields,
    /// `typePagination` "DEFAUT" pages by result, and the facet `DATE_VERSION` with
    /// `singleDate` selects the versions in force on a date. The ignored test
    /// `tests/real.rs` sends it to the real API.
    fn search_request(&self, args: &Map<String, Value>) -> Result<(String, Value), String> {
        let s = self.api.settings();
        let query = text_arg(args, "query")
            .filter(|q| !q.trim().is_empty())
            .ok_or_else(|| self.required("query"))?;
        let fund = self.choice(args, "fund", &s.funds, &s.funds[0])?;
        let field = self.choice(args, "field", &s.fields, &s.default_field)?;
        let kind = self.choice(args, "match", &s.matches, &s.default_match)?;
        let page = self.number(args, "page")?.unwrap_or(1).max(1);
        let page_size = self
            .number(args, "page_size")?
            .unwrap_or(s.default_page_size.into())
            .clamp(1, s.max_page_size.into());
        let sort = text_arg(args, "sort").unwrap_or(&s.default_sort);
        let mut filters = match args.get("filters") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(f)) if f.iter().all(Value::is_object) => f.clone(),
            Some(_) => return Err(self.texts.message("arg_list", &[("name", "filters")])),
        };
        if let Some(date) = self.date(args, "date")? {
            filters.push(json!({"facette": "DATE_VERSION", "singleDate": date}));
        }
        let body = json!({
            "fond": fund,
            "recherche": {
                "champs": [{
                    "typeChamp": field,
                    "criteres": [{"typeRecherche": kind, "valeur": query, "operateur": "ET"}],
                    "operateur": "ET"
                }],
                "filtres": filters,
                "pageNumber": page,
                "pageSize": page_size,
                "operateur": "ET",
                "sort": sort,
                "typePagination": "DEFAUT"
            }
        });
        Ok(("search".to_owned(), body))
    }

    fn get_request(&self, args: &Map<String, Value>) -> Result<(String, Value), String> {
        let s = self.api.settings();
        let id = text_arg(args, "id")
            .map(str::trim)
            .filter(|i| !i.is_empty())
            .ok_or_else(|| self.required("id"))?;
        let Some(g) = s.route_for(id) else {
            return Err(self.texts.message(
                "unknown_prefix",
                &[("id", id), ("prefixes", &self.prefixes())],
            ));
        };
        let mut body = Map::new();
        body.insert(g.key.clone(), Value::String(id.to_owned()));
        if g.date {
            let date = self.date(args, "date")?.unwrap_or_else(today_utc);
            body.insert(g.date_key.clone(), Value::String(date));
        }
        Ok((g.route.clone(), Value::Object(body)))
    }

    fn call_request(&self, args: &Map<String, Value>) -> Result<(String, Value), String> {
        let s = self.api.settings();
        let route = text_arg(args, "route")
            .map(|r| r.trim().trim_start_matches('/'))
            .filter(|r| !r.is_empty())
            .ok_or_else(|| self.required("route"))?;
        if !s.route_allowed(route) {
            // The refused route goes back to the model only, never to the log.
            return Err(self.texts.message(
                "route_refused",
                &[("route", route), ("routes", &s.call_routes.join(", "))],
            ));
        }
        let body = match args.get("body") {
            None | Some(Value::Null) => json!({}),
            Some(b @ Value::Object(_)) => b.clone(),
            Some(_) => return Err(self.texts.message("arg_object", &[("name", "body")])),
        };
        Ok((route.to_owned(), body))
    }

    fn prefixes(&self) -> String {
        let s = self.api.settings();
        s.get
            .iter()
            .map(|g| g.prefix.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The answer of the API as compact JSON, cut at `max_answer_chars`.
    fn answer(&self, answer: &Value) -> String {
        let text = match answer {
            Value::String(t) => t.clone(),
            v => v.to_string(),
        };
        let max = self.api.settings().max_answer_chars;
        let total = text.chars().count();
        if total <= max {
            return text;
        }
        let more = (total - max).to_string();
        cut_chars(&text, max) + &self.texts.message("cut", &[("more", &more)])
    }

    fn error(&self, route: &str, e: ApiError) -> String {
        let s = self.api.settings();
        let m = |key: &str, values: &[(&str, &str)]| self.texts.message(key, values);
        match e {
            ApiError::NoCredentials => m(
                "no_credentials",
                &[
                    ("id_env", &s.client_id_env),
                    ("secret_env", &s.client_secret_env),
                ],
            ),
            ApiError::Token { status, detail } => m(
                "token_failed",
                &[("status", &status.to_string()), ("detail", &detail)],
            ),
            ApiError::TokenUnreadable(detail) => m("token_unreadable", &[("detail", &detail)]),
            ApiError::TooLarge(max) => {
                m("too_large", &[("route", route), ("max", &max.to_string())])
            }
            ApiError::Http { status, detail } => m(
                "http_error",
                &[
                    ("status", &status.to_string()),
                    ("route", route),
                    ("detail", &detail),
                ],
            ),
            ApiError::RateLimited { retry_after } => {
                // RFC 9110, 10.2.3: Retry-After is a number of seconds or an HTTP date.
                let wait = match retry_after.as_deref().map(str::trim) {
                    Some(w) if !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()) => {
                        m("wait_seconds", &[("wait", w)])
                    }
                    Some(w) if !w.is_empty() => m("wait_until", &[("wait", w)]),
                    _ => m("wait_unknown", &[]),
                };
                m("rate_limited", &[("route", route), ("wait", &wait)])
            }
            ApiError::Network(detail) => m("network", &[("route", route), ("detail", &detail)]),
        }
    }
}

impl ServerHandler for Legifrance {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(self.texts.server.instructions.trim())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(self.tools()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools().into_iter().find(|t| t.name == name)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let args = request.arguments.unwrap_or_default();
        let (text, is_error) = self.run(&request.name, &args).await;
        let content = vec![ContentBlock::text(text)];
        Ok(if is_error {
            CallToolResult::error(content)
        } else {
            CallToolResult::success(content)
        }
        .into())
    }
}

fn text_arg<'a>(args: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

/// A whole number argument; models sometimes send it as text.
fn number_arg(args: &Map<String, Value>, key: &str) -> Result<Option<u64>, ()> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(Some).ok_or(()),
        Some(Value::String(t)) => t.trim().parse().map(Some).map_err(|_| ()),
        Some(_) => Err(()),
    }
}

/// Whether `d` has the form YYYY-MM-DD.
fn is_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Today's date in UTC, YYYY-MM-DD (civil calendar from days since 1970-01-01).
fn today_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date((secs / 86_400) as i64)
}

/// The date of day `days` after 1970-01-01 (algorithm of H. Hinnant, `civil_from_days`).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(11_016), "2000-02-29");
        assert_eq!(civil_date(20_798), "2026-12-11");
    }

    #[test]
    fn dates_are_checked() {
        assert!(is_date("2026-12-11"));
        assert!(!is_date("11/12/2026"));
        assert!(!is_date("2026-1-11"));
    }
}
