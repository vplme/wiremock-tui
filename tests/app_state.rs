//! Unit tests for the pure application model: selection, tab switching, filter
//! application, and the confirm-modal flow — all without a terminal.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;
use std::time::Duration;
use wiremock_tui::action::{ApiCommand, Message};
use wiremock_tui::api::models::{Mapping, RequestsResponse};
use wiremock_tui::app::{App, Focus, Tab};
use wiremock_tui::config::Config;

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

fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn mapping(method: &str, url: &str) -> Mapping {
    Mapping::from(json!({
        "id": format!("{method}-{url}"),
        "request": { "method": method, "urlPath": url },
        "response": { "status": 200 }
    }))
}

fn app_with_mappings() -> App {
    let mut app = App::new(test_config());
    let _ = app.take_outbox(); // discard the initial refresh commands
    app.apply_message(Message::MappingsLoaded {
        mappings: vec![
            mapping("GET", "/a"),
            mapping("POST", "/b"),
            mapping("GET", "/c"),
        ],
        total: 3,
    });
    let _ = app.take_outbox();
    app
}

#[test]
fn selection_moves_and_clamps() {
    let mut app = app_with_mappings();
    assert_eq!(app.selection(), 0);

    app.on_key(key('j'));
    assert_eq!(app.selection(), 1);
    app.on_key(key('G'));
    assert_eq!(app.selection(), 2);
    // Cannot move past the end.
    app.on_key(key('j'));
    assert_eq!(app.selection(), 2);
    app.on_key(key('g'));
    assert_eq!(app.selection(), 0);
    // Cannot move before the start.
    app.on_key(key('k'));
    assert_eq!(app.selection(), 0);
}

#[test]
fn tab_switch_queues_refresh_and_resets_focus() {
    let mut app = app_with_mappings();
    app.focus = Focus::Detail;
    app.on_key(key('2'));
    assert_eq!(app.tab, Tab::Requests);
    assert_eq!(app.focus, Focus::List);
    let cmds = app.take_outbox();
    assert!(matches!(cmds.as_slice(), [ApiCommand::RefreshRequests]));
}

#[test]
fn filter_narrows_the_list() {
    let mut app = app_with_mappings();
    // Enter filter mode and type "POST".
    app.on_key(key('/'));
    for c in "POST".chars() {
        app.on_key(key(c));
    }
    assert_eq!(app.visible_len(), 1);
    // Esc clears the filter.
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.visible_len(), 3);
}

#[test]
fn delete_opens_confirm_and_cancel_clears_it() {
    let mut app = app_with_mappings();
    app.on_key(key('d'));
    assert!(app.confirm.is_some());
    // Default highlight is "No"; Enter cancels.
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.confirm.is_none());
    // No command should have been queued.
    assert!(app.take_outbox().is_empty());
}

#[test]
fn delete_confirm_yes_queues_command() {
    let mut app = app_with_mappings();
    app.on_key(key('d'));
    // Toggle selection to Yes, then confirm.
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.confirm.is_none());
    let cmds = app.take_outbox();
    assert!(
        cmds.iter()
            .any(|c| matches!(c, ApiCommand::DeleteMapping(_))),
        "expected a DeleteMapping command, got {cmds:?}"
    );
}

#[test]
fn confirm_y_key_confirms_directly() {
    let mut app = app_with_mappings();
    app.on_key(key('D')); // delete-all
    app.on_key(key('y'));
    let cmds = app.take_outbox();
    assert!(cmds
        .iter()
        .any(|c| matches!(c, ApiCommand::DeleteAllMappings)));
}

#[test]
fn unmatched_toggle_filters_requests() {
    let mut app = App::new(test_config());
    let _ = app.take_outbox();
    app.on_key(key('2')); // Requests tab
    let _ = app.take_outbox();
    app.apply_message(Message::RequestsLoaded(RequestsResponse {
        requests: vec![
            wiremock_tui::api::models::JournalEntry::from(json!({
                "id": "1", "request": {"method":"GET","url":"/ok"},
                "response": {"status":200}, "wasMatched": true
            })),
            wiremock_tui::api::models::JournalEntry::from(json!({
                "id": "2", "request": {"method":"GET","url":"/nope"},
                "response": {"status":404}, "wasMatched": false
            })),
        ],
        request_journal_disabled: false,
    }));
    assert_eq!(app.visible_len(), 2);
    app.on_key(key('u'));
    assert_eq!(app.visible_len(), 1); // only the unmatched one
}

#[test]
fn detail_focus_scrolls_instead_of_moving_selection() {
    let mut app = app_with_mappings();
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // focus detail
    assert_eq!(app.focus, Focus::Detail);
    let before = app.selection();
    app.on_key(key('j'));
    // Selection unchanged; the detail view scrolled instead.
    assert_eq!(app.selection(), before);
}

#[test]
fn help_overlay_toggles() {
    let mut app = app_with_mappings();
    app.on_key(key('?'));
    assert!(app.show_help);
    app.on_key(key('?'));
    assert!(!app.show_help);
}
