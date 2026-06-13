//! Scenarios tab: scenario name + current state (left pane).

use crate::app::{App, Focus};
use crate::ui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

pub fn render_list(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let indices = app.filtered_scenarios();
    let title = format!(" scenarios ({}) ", indices.len());

    let items: Vec<ListItem> = indices
        .iter()
        .map(|&i| {
            let s = &app.scenarios[i];
            let extra = if s.possible_states.len() > 1 {
                format!("  ({} states)", s.possible_states.len())
            } else {
                String::new()
            };
            ListItem::new(Line::from(vec![
                Span::raw(format!("{} ", s.display_name())),
                Span::styled("→ ", theme.status_dim),
                Span::styled(s.display_state().to_string(), theme.matched),
                Span::styled(extra, theme.status_dim),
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
        .title(Span::styled(title, theme.title));

    if items.is_empty() {
        let empty = if app.scenarios.is_empty() {
            "No scenarios defined. Press r to refresh."
        } else {
            "No scenarios match the filter."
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
    state.select(Some(app.scenario_sel.min(indices.len().saturating_sub(1))));
    frame.render_stateful_widget(list, area, &mut state);
}
