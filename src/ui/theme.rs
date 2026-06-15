//! Colours and styles in one place so the look is consistent and tweakable.

use ratatui::style::{Color, Modifier, Style};

/// A bundle of styles used across the UI.
#[derive(Debug, Clone)]
pub struct Theme {
    pub title: Style,
    pub tab_active: Style,
    pub tab_inactive: Style,
    pub border_focused: Style,
    pub border_unfocused: Style,
    pub selected: Style,
    pub status_ok: Style,
    pub status_err: Style,
    pub status_dim: Style,
    pub online: Style,
    pub offline: Style,
    pub method: Style,
    pub matched: Style,
    pub unmatched: Style,

    pub json_key: Style,
    pub json_string: Style,
    pub json_number: Style,
    pub json_bool: Style,
    pub json_null: Style,
    pub json_punct: Style,

    pub confirm_yes: Style,
    pub confirm_no: Style,
    pub help_key: Style,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            title: Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
            tab_active: Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
            tab_inactive: Style::default().fg(Color::Gray),
            border_focused: Style::default().fg(Color::Cyan),
            border_unfocused: Style::default().fg(Color::DarkGray),
            selected: Style::default()
                .bg(Color::Indexed(238))
                .add_modifier(Modifier::BOLD),
            status_ok: Style::default().fg(Color::Green),
            status_err: Style::default()
                .fg(Color::White)
                .bg(Color::Red)
                .add_modifier(Modifier::BOLD),
            status_dim: Style::default().fg(Color::DarkGray),
            online: Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
            offline: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            method: Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
            matched: Style::default().fg(Color::Green),
            unmatched: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),

            json_key: Style::default().fg(Color::Cyan),
            json_string: Style::default().fg(Color::Green),
            json_number: Style::default().fg(Color::Magenta),
            json_bool: Style::default().fg(Color::Yellow),
            json_null: Style::default().fg(Color::DarkGray),
            json_punct: Style::default().fg(Color::Gray),

            confirm_yes: Style::default()
                .fg(Color::White)
                .bg(Color::Red)
                .add_modifier(Modifier::BOLD),
            confirm_no: Style::default()
                .fg(Color::Black)
                .bg(Color::Gray)
                .add_modifier(Modifier::BOLD),
            help_key: Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        }
    }
}
