//! Top-level rendering: lay out the tab bar, body (list + detail) and status
//! bar, then dispatch to the per-tab renderers and any active overlay.

pub mod components;
pub mod mappings;
pub mod requests;
pub mod scenarios;
pub mod theme;

use crate::app::{App, Tab};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Frame;
use theme::Theme;

/// Render the whole UI for the current frame.
pub fn render(frame: &mut Frame, app: &App, theme: &Theme) {
    // Reserve a filter row only while the user is editing the filter.
    let mut rows = vec![
        Constraint::Length(1), // title
        Constraint::Length(1), // tabs
        Constraint::Min(0),    // body
    ];
    if app.filter_editing {
        rows.push(Constraint::Length(1)); // filter input
    }
    rows.push(Constraint::Length(1)); // status

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(rows)
        .split(frame.area());

    components::render_title(frame, app, chunks[0], theme);
    components::render_tabs(frame, app, chunks[1], theme);

    // Body: list (left ~40%) + detail (right ~60%).
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(chunks[2]);

    match app.tab {
        Tab::Mappings => mappings::render_list(frame, app, body[0], theme),
        Tab::Requests => requests::render_list(frame, app, body[0], theme),
        Tab::Scenarios => scenarios::render_list(frame, app, body[0], theme),
    }
    components::render_detail(frame, app, body[1], theme);

    // The status row is always last; the filter row (if present) precedes it.
    let status_idx = chunks.len() - 1;
    if app.filter_editing {
        components::render_filter(frame, app, chunks[status_idx - 1], theme);
    }
    components::render_status(frame, app, chunks[status_idx], theme);

    // Overlays on top.
    if app.confirm.is_some() {
        components::render_confirm(frame, app, theme);
    }
    if app.show_help {
        components::render_help(frame, theme);
    }
}
