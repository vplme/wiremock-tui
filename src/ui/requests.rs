//! Requests tab: the request journal list (left pane).

use crate::app::{App, Focus};
use crate::ui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

pub fn render_list(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let focused = app.focus == Focus::List;
    let border = if focused {
        theme.border_focused
    } else {
        theme.border_unfocused
    };

    if app.journal_disabled {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(" requests ", theme.title));
        frame.render_widget(
            Paragraph::new(
                "The request journal is disabled on this server.\n\nStart WireMock without --disable-request-journal to record requests.",
            )
            .style(theme.unmatched)
            .block(block),
            area,
        );
        return;
    }

    let indices = app.filtered_requests();
    let toggle = if app.unmatched_only {
        " requests [unmatched] "
    } else {
        " requests "
    };
    let title = format!("{toggle}({}) ", indices.len());

    let items: Vec<ListItem> = indices
        .iter()
        .map(|&i| {
            let r = &app.requests[i];
            let (marker, marker_style) = if r.matched() {
                ("✓", theme.matched)
            } else {
                ("✗", theme.unmatched)
            };
            let status = r
                .status
                .map(|s| s.to_string())
                .unwrap_or_else(|| "—".to_string());
            let time = r.logged_at().map(short_time).unwrap_or_default();
            ListItem::new(Line::from(vec![
                Span::styled(format!("{marker} "), marker_style),
                Span::styled(format!("{:<6}", r.method()), theme.method),
                Span::raw(format!(" {} ", r.url())),
                Span::styled(format!("[{status}]"), theme.status_dim),
                Span::styled(format!("  {time}"), theme.status_dim),
            ]))
        })
        .collect();

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(title, theme.title));

    if items.is_empty() {
        let empty = if app.requests.is_empty() {
            "No requests logged yet. Press r to refresh."
        } else {
            "No requests match the current filter."
        };
        frame.render_widget(
            Paragraph::new(empty).style(theme.status_dim).block(block),
            area,
        );
        return;
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(theme.selected)
        .highlight_symbol("▌");
    let mut state = ListState::default();
    state.select(Some(app.request_sel.min(indices.len().saturating_sub(1))));
    frame.render_stateful_widget(list, area, &mut state);
}

/// Trim an ISO timestamp down to `HH:MM:SS` if we can spot the time portion.
fn short_time(ts: &str) -> String {
    // Formats vary; grab the substring after 'T' up to a '.' or 'Z' if present.
    if let Some(rest) = ts.split_once('T').map(|(_, t)| t) {
        let t: String = rest.chars().take(8).collect();
        return t;
    }
    ts.chars().take(19).collect()
}
