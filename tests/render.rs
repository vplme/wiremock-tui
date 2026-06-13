//! Render smoke tests: draw each screen into a fixed-size `TestBackend` buffer
//! and assert key labels appear. Catches layout panics and gross regressions.

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use serde_json::json;
use std::time::Duration;
use wiremock_tui::action::Message;
use wiremock_tui::api::models::{JournalEntry, Mapping, Scenario};
use wiremock_tui::app::App;
use wiremock_tui::config::Config;
use wiremock_tui::ui::{self, theme::Theme};

fn test_config() -> Config {
    Config {
        url: "http://localhost:8080".to_string(),
        token: None,
        basic: None,
        timeout: Duration::from_secs(5),
        poll_interval: Duration::from_secs(2),
        limit: 1000,
        insecure: false,
        log_file: None,
    }
}

/// Render `app` into an 80x24 buffer and return all cell contents joined.
fn render_to_string(app: &App) -> String {
    let theme = Theme::default();
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| ui::render(f, app, &theme)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    buffer
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect::<Vec<_>>()
        .join("")
}

#[test]
fn renders_mappings_tab() {
    let mut app = App::new(test_config());
    let _ = app.take_outbox();
    app.apply_message(Message::MappingsLoaded {
        mappings: vec![Mapping::from(json!({
            "id": "1",
            "request": { "method": "GET", "urlPath": "/api/users" },
            "response": { "status": 200 }
        }))],
        total: 1,
    });
    let out = render_to_string(&app);
    assert!(out.contains("Mappings"), "tab label present");
    assert!(out.contains("/api/users"), "mapping url rendered");
    assert!(out.contains("wiremock-tui"), "title present");
}

#[test]
fn renders_requests_tab_with_journal_disabled_banner() {
    let mut app = App::new(test_config());
    let _ = app.take_outbox();
    app.apply_message(Message::RequestsLoaded(
        wiremock_tui::api::models::RequestsResponse {
            requests: vec![JournalEntry::from(json!({
                "id": "1",
                "request": { "method": "GET", "url": "/x" },
                "response": { "status": 200 },
                "wasMatched": true
            }))],
            request_journal_disabled: true,
        },
    ));
    // Switch to the Requests tab (key '2'); discard queued refresh.
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
    let _ = app.take_outbox();
    let out = render_to_string(&app);
    assert!(out.contains("disabled"), "journal-disabled banner shown");
}

#[test]
fn renders_scenarios_tab() {
    let mut app = App::new(test_config());
    let _ = app.take_outbox();
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    app.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
    let _ = app.take_outbox();
    app.apply_message(Message::ScenariosLoaded(vec![Scenario::from(json!({
        "name": "checkout",
        "state": "Started",
        "possibleStates": ["Started", "Paid"]
    }))]));
    let out = render_to_string(&app);
    assert!(out.contains("checkout"), "scenario name rendered");
    assert!(out.contains("Started"), "scenario state rendered");
}

#[test]
fn renders_help_overlay() {
    let mut app = App::new(test_config());
    let _ = app.take_outbox();
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
    let out = render_to_string(&app);
    assert!(out.contains("keybindings"), "help overlay rendered");
}
