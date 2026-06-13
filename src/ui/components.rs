//! Reusable rendering pieces: tab bar, status bar, filter box, detail pane,
//! help overlay, and the confirm modal.

use crate::app::{App, Focus, StatusKind, Tab};
use crate::ui::theme::Theme;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Tabs, Wrap};
use ratatui::Frame;

/// Top title line: program name · server url · online indicator.
pub fn render_title(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let (dot, dot_style, label) = if app.online {
        ("●", theme.online, "online")
    } else {
        ("●", theme.offline, "offline")
    };
    let spinner = if app.loading() { " ⟳" } else { "" };
    let line = Line::from(vec![
        Span::styled(" wiremock-tui ", theme.title),
        Span::styled(format!("— {} ", app.config.url), theme.status_dim),
        Span::styled(format!("[{dot} "), dot_style),
        Span::styled(label.to_string(), dot_style),
        Span::styled("]", dot_style),
        Span::styled(spinner.to_string(), theme.status_dim),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

/// Tab bar with the auto-poll indicator on the right.
pub fn render_tabs(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(0), Constraint::Length(20)])
        .split(area);

    let titles: Vec<Line> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, t)| Line::from(format!(" {}:{} ", i + 1, t.title())))
        .collect();
    let tabs = Tabs::new(titles)
        .select(app.tab.index())
        .style(theme.tab_inactive)
        .highlight_style(theme.tab_active)
        .divider("");
    frame.render_widget(tabs, chunks[0]);

    let poll = if app.auto_poll {
        Span::styled("auto-poll: on ", theme.status_ok)
    } else {
        Span::styled("auto-poll: off ", theme.status_dim)
    };
    frame.render_widget(
        Paragraph::new(Line::from(poll)).alignment(Alignment::Right),
        chunks[1],
    );
}

/// One-line status / error bar.
pub fn render_status(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let style = match app.status_kind {
        StatusKind::Ok => theme.status_ok,
        StatusKind::Error => theme.status_err,
        StatusKind::Info => theme.status_dim,
    };
    let hint = " · ?:help q:quit r:refresh /:filter d:del";
    let line = Line::from(vec![
        Span::styled(format!(" {} ", app.status), style),
        Span::styled(hint, theme.status_dim),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

/// The incremental filter input row (only shown while editing).
pub fn render_filter(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let line = Line::from(vec![
        Span::styled(" /", theme.help_key),
        Span::raw(app.filter_display().to_string()),
    ]);
    frame.render_widget(Paragraph::new(line).style(theme.title), area);
    // Place the cursor after the leading " /".
    frame.set_cursor_position((area.x + 2 + app.filter_cursor() as u16, area.y));
}

/// The shared detail pane (right side): scrollable pretty JSON.
pub fn render_detail(frame: &mut Frame, app: &App, area: Rect, theme: &Theme) {
    let focused = app.focus == Focus::Detail;
    let border = if focused {
        theme.border_focused
    } else {
        theme.border_unfocused
    };
    let pos = if app.detail.is_empty() {
        "detail".to_string()
    } else {
        format!("detail [{}/{}]", app.detail.scroll + 1, app.detail.len())
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(format!(" {pos} "), theme.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.detail.is_empty() {
        frame.render_widget(
            Paragraph::new("Nothing selected").style(theme.status_dim),
            inner,
        );
        return;
    }
    let lines = app.detail.visible_lines(theme, inner.height as usize);
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Centered modal confirming a destructive action.
pub fn render_confirm(frame: &mut Frame, app: &App, theme: &Theme) {
    let Some(confirm) = &app.confirm else {
        return;
    };
    let area = centered_rect(50, 30, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.status_err)
        .title(Span::styled(" Confirm ", theme.status_err));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    frame.render_widget(
        Paragraph::new(confirm.prompt.clone())
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Center),
        chunks[0],
    );

    let (yes_style, no_style) = if confirm.yes_selected {
        (theme.confirm_yes, Style::default())
    } else {
        (Style::default(), theme.confirm_no)
    };
    let buttons = Line::from(vec![
        Span::styled("  Yes  ", yes_style),
        Span::raw("    "),
        Span::styled("  No  ", no_style),
    ]);
    frame.render_widget(
        Paragraph::new(buttons).alignment(Alignment::Center),
        chunks[1],
    );
}

/// Full-screen-ish help overlay listing keybindings.
pub fn render_help(frame: &mut Frame, theme: &Theme) {
    let area = centered_rect(70, 80, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_focused)
        .title(Span::styled(" Help — keybindings ", theme.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows: &[(&str, &str)] = &[
        ("1 / 2 / 3", "switch to Mappings / Requests / Scenarios"),
        ("Tab / Shift+Tab", "cycle tabs"),
        ("j / k  ↓ / ↑", "move selection (or scroll detail)"),
        ("g / G", "jump to top / bottom"),
        ("Enter / l / →", "focus the detail pane"),
        ("h / ← / Esc", "back to the list"),
        ("/", "filter the list (Esc clears)"),
        ("r", "refresh the current tab"),
        ("R", "toggle auto-poll"),
        ("u", "Requests: show unmatched only"),
        ("n", "Requests: find near-misses for selection"),
        ("d", "delete selected (mapping / request)"),
        ("D", "delete-all mappings / clear journal"),
        ("x", "reset mappings / journal / scenarios"),
        ("X", "global reset (mappings + journal)"),
        ("?", "toggle this help"),
        ("q / Ctrl+C", "quit"),
    ];
    let lines: Vec<Line> = rows
        .iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(format!("  {k:<16}"), theme.help_key),
                Span::raw(format!(" {v}")),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

/// A rect centered within `r`, sized as a percentage of width/height.
pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
