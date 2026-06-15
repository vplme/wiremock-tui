//! Integration tests for `ApiClient` against a fake admin server stood up with
//! the `wiremock` crate.

use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};
use wiremock_tui::api::ApiClient;
use wiremock_tui::config::Config;
use wiremock_tui::error::AppError;

/// Build a `Config`/`ApiClient` pointed at the given mock server base url.
fn client_for(url: &str) -> ApiClient {
    let config = Config {
        url: url.trim_end_matches('/').to_string(),
        token: None,
        basic: None,
        timeout: Duration::from_secs(5),
        poll_interval: Duration::from_secs(2),
        limit: 1000,
        insecure: false,
        log_file: None,
    };
    ApiClient::new(&config).expect("client builds")
}

#[tokio::test]
async fn list_mappings_parses_and_preserves_raw() {
    let server = MockServer::start().await;
    let mapping = json!({
        "id": "abc-123",
        "name": "stub one",
        "request": { "method": "GET", "urlPath": "/hello" },
        "response": { "status": 201 },
        "metadata": { "custom": "kept" }
    });
    Mock::given(method("GET"))
        .and(path("/__admin/mappings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mappings": [mapping],
            "meta": { "total": 1 }
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let resp = client.list_mappings().await.expect("ok");

    assert_eq!(resp.meta.total, 1);
    assert_eq!(resp.mappings.len(), 1);
    let m = &resp.mappings[0];
    assert_eq!(m.ident(), Some("abc-123"));
    assert_eq!(m.method(), "GET");
    assert_eq!(m.url(), "/hello");
    assert_eq!(m.status, Some(201));
    // Unknown fields must survive in `raw` for the lossless detail view.
    assert_eq!(m.raw["metadata"]["custom"], "kept");
}

#[tokio::test]
async fn list_mappings_handles_fixture() {
    let server = MockServer::start().await;
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/mapping.json")).unwrap();
    Mock::given(method("GET"))
        .and(path("/__admin/mappings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mappings": [fixture],
            "meta": { "total": 1 }
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let resp = client.list_mappings().await.expect("ok");
    let m = &resp.mappings[0];
    assert_eq!(m.method(), "GET");
    assert_eq!(m.url(), "/api/users");
    assert_eq!(m.display_name(), "get users");
    assert_eq!(m.raw["metadata"]["team"], "platform");
}

#[tokio::test]
async fn list_requests_reports_journal_disabled() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/__admin/requests"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "requests": [],
            "meta": { "total": 0 },
            "requestJournalDisabled": true
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let resp = client.list_requests().await.expect("ok");
    assert!(resp.request_journal_disabled);
    assert!(resp.requests.is_empty());
}

#[tokio::test]
async fn list_requests_parses_matched_flag() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/__admin/requests"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "requests": [
                {
                    "id": "r1",
                    "request": { "method": "POST", "url": "/login", "loggedDateString": "2026-06-13T10:11:12Z" },
                    "response": { "status": 401 },
                    "wasMatched": false
                }
            ],
            "meta": { "total": 1 }
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let resp = client.list_requests().await.expect("ok");
    let r = &resp.requests[0];
    assert_eq!(r.method(), "POST");
    assert_eq!(r.url(), "/login");
    assert_eq!(r.status, Some(401));
    assert!(!r.matched());
    assert_eq!(r.logged_at(), Some("2026-06-13T10:11:12Z"));
}

#[tokio::test]
async fn list_scenarios_parses_state() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/__admin/scenarios"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "scenarios": [
                { "name": "checkout", "state": "Started", "possibleStates": ["Started", "Paid"] }
            ]
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let resp = client.list_scenarios().await.expect("ok");
    let s = &resp.scenarios[0];
    assert_eq!(s.display_name(), "checkout");
    assert_eq!(s.display_state(), "Started");
    assert_eq!(s.possible_states.len(), 2);
}

#[tokio::test]
async fn delete_mapping_succeeds_on_2xx() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/__admin/mappings/xyz"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    assert!(client.delete_mapping("xyz").await.is_ok());
}

#[tokio::test]
async fn non_2xx_maps_to_http_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/__admin/mappings"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let err = client.list_mappings().await.unwrap_err();
    match err {
        AppError::Http { status, message } => {
            assert_eq!(status, 500);
            assert!(message.contains("boom"));
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
}

#[tokio::test]
async fn health_falls_back_when_health_missing() {
    let server = MockServer::start().await;
    // No /health route -> 404; fallback hits /mappings?limit=1.
    Mock::given(method("GET"))
        .and(path("/__admin/health"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/__admin/mappings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mappings": [], "meta": { "total": 0 }
        })))
        .mount(&server)
        .await;

    let client = client_for(&server.uri());
    let health = client.health().await;
    assert!(health.online);
}

#[tokio::test]
async fn health_offline_when_unreachable() {
    // Point at a port that nothing is listening on.
    let client = client_for("http://127.0.0.1:1");
    let health = client.health().await;
    assert!(!health.online);
}
