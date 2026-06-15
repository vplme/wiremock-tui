//! Serde structs for the WireMock admin API.
//!
//! WireMock mappings and request bodies are open-ended, so every item struct
//! here is a **best-effort partial projection**: enough typed fields to render a
//! list row, plus `raw: serde_json::Value` capturing the *entire* original
//! object so the detail view can pretty-print it losslessly.
//!
//! The typed fields are populated by `serde` while `raw` is populated
//! explicitly via [`from_value`](Mapping::from_value)-style constructors, since
//! `#[serde(flatten)]` would only capture *unconsumed* fields.

use serde::Deserialize;
use serde_json::Value;

/// Paginated list of stub mappings: `GET /__admin/mappings`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MappingsResponse {
    #[serde(default)]
    pub mappings: Vec<Mapping>,
    #[serde(default)]
    pub meta: Meta,
}

/// Pagination metadata.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub total: usize,
}

/// A single stub mapping. Only list-relevant fields are typed; `raw` holds all.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "Value")]
pub struct Mapping {
    pub id: Option<String>,
    pub uuid: Option<String>,
    pub name: Option<String>,
    pub method: Option<String>,
    pub url: Option<String>,
    pub status: Option<u16>,
    /// The complete original JSON object.
    pub raw: Value,
}

impl From<Value> for Mapping {
    fn from(v: Value) -> Self {
        let request = v.get("request");
        let method = request
            .and_then(|r| r.get("method"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = request.and_then(first_url).map(str::to_string);
        let status = v
            .get("response")
            .and_then(|r| r.get("status"))
            .and_then(Value::as_u64)
            .map(|n| n as u16);
        Mapping {
            id: str_field(&v, "id"),
            uuid: str_field(&v, "uuid"),
            name: str_field(&v, "name"),
            method,
            url,
            status,
            raw: v,
        }
    }
}

impl Mapping {
    /// The mapping's stable identifier, preferring `id` then `uuid`.
    pub fn ident(&self) -> Option<&str> {
        self.id.as_deref().or(self.uuid.as_deref())
    }

    /// HTTP method this stub matches, or `ANY`.
    pub fn method(&self) -> &str {
        self.method.as_deref().unwrap_or("ANY")
    }

    /// The url/urlPath/urlPattern this stub matches, best-effort.
    pub fn url(&self) -> &str {
        self.url.as_deref().unwrap_or("(any url)")
    }

    /// Display name, falling back to the url.
    pub fn display_name(&self) -> &str {
        match &self.name {
            Some(n) if !n.is_empty() => n,
            _ => self.url(),
        }
    }
}

/// Paginated list of logged requests: `GET /__admin/requests`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RequestsResponse {
    #[serde(default)]
    pub requests: Vec<JournalEntry>,
    #[serde(default, rename = "requestJournalDisabled")]
    pub request_journal_disabled: bool,
}

/// A single entry in the request journal.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "Value")]
pub struct JournalEntry {
    pub id: Option<String>,
    pub method: Option<String>,
    pub url: Option<String>,
    pub status: Option<u16>,
    pub was_matched: Option<bool>,
    pub logged_date: Option<String>,
    /// The complete original JSON object.
    pub raw: Value,
}

impl From<Value> for JournalEntry {
    fn from(v: Value) -> Self {
        let request = v.get("request");
        let method = request
            .and_then(|r| r.get("method"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = request
            .and_then(|r| r.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let logged_date = request
            .and_then(|r| r.get("loggedDateString").or_else(|| r.get("loggedDate")))
            .and_then(Value::as_str)
            .map(str::to_string);
        let status = v
            .get("response")
            .and_then(|r| r.get("status"))
            .and_then(Value::as_u64)
            .map(|n| n as u16);
        JournalEntry {
            id: str_field(&v, "id"),
            method,
            url,
            status,
            was_matched: v.get("wasMatched").and_then(Value::as_bool),
            logged_date,
            raw: v,
        }
    }
}

impl JournalEntry {
    pub fn method(&self) -> &str {
        self.method.as_deref().unwrap_or("?")
    }

    pub fn url(&self) -> &str {
        self.url.as_deref().unwrap_or("?")
    }

    pub fn matched(&self) -> bool {
        self.was_matched.unwrap_or(false)
    }

    /// `loggedDate` as a display string, if present.
    pub fn logged_at(&self) -> Option<&str> {
        self.logged_date.as_deref()
    }
}

/// `GET /__admin/requests/unmatched/near-misses` and `POST /near-misses/request`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NearMissesResponse {
    #[serde(default, rename = "nearMisses")]
    pub near_misses: Vec<Value>,
}

/// `GET /__admin/scenarios`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ScenariosResponse {
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

/// A single scenario and its current state.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "Value")]
pub struct Scenario {
    pub name: Option<String>,
    pub state: Option<String>,
    pub possible_states: Vec<String>,
    /// The complete original JSON object.
    pub raw: Value,
}

impl From<Value> for Scenario {
    fn from(v: Value) -> Self {
        let possible_states = v
            .get("possibleStates")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Scenario {
            name: str_field(&v, "name"),
            state: str_field(&v, "state"),
            possible_states,
            raw: v,
        }
    }
}

impl Scenario {
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or("(unnamed)")
    }

    pub fn display_state(&self) -> &str {
        self.state.as_deref().unwrap_or("Started")
    }
}

/// Extract a string field from a JSON object by key.
fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// First defined of the various url matcher fields on a request pattern.
fn first_url(request: &Value) -> Option<&str> {
    ["url", "urlPath", "urlPattern", "urlPathPattern"]
        .iter()
        .find_map(|k| request.get(*k).and_then(Value::as_str))
}
