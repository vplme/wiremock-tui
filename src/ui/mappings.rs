//! Mappings tab: the stub mapping list (left pane).

use crate::app::{App, Focus};
use crate::ui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

pub fn render_list(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let indices = app.filtered_mappings();
    let total_note = if app.mappings_total > app.mappings.len() {
        format!(
            " mappings {}/{} (showing {}) ",
            indices.len(),
            app.mappings_total,
            app.mappings.len()
        )
    } else {
        format!(" mappings ({}) ", indices.len())
    };

    let items: Vec<ListItem> = indices
        .iter()
        .map(|&i| {
            let m = &app.mappings[i];
            let status = m
                .status
                .map(|s| s.to_string())
                .unwrap_or_else(|| "—".to_string());
            let name = m
                .name
                .as_deref()
                .filter(|n| !n.is_empty())
                .map(|n| format!("  ({n})"))
                .unwrap_or_default();
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<6}", m.method()), theme.method),
                Span::raw(format!(" {} ", m.url())),
                Span::styled(format!("[{status}]"), theme.status_dim),
                Span::styled(name, theme.status_dim),
            ]))
        })
        .collect();

    let focused = app.focus == Focus::List;
    let border = if focused {
        theme.border_focused
    } else {
        theme.border_unfocused
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(total_note, theme.title));

    if items.is_empty() {
        let empty = if app.mappings.is_empty() {
            "No mappings. Press r to refresh."
        } else {
            "No mappings match the filter."
        };
        frame.render_widget(
            ratatui::widgets::Paragraph::new(empty)
                .style(theme.status_dim)
                .block(block),
            area,
        );
        return;
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(theme.selected)
        .highlight_symbol("▌");
    let mut state = ListState::default();
    state.select(Some(app.mapping_sel.min(indices.len().saturating_sub(1))));
    frame.render_stateful_widget(list, area, &mut state);
}
