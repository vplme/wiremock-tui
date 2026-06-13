//! A simple scrollable viewer for pretty-printed JSON.
//!
//! Holds the pretty-printed text split into lines plus a vertical scroll
//! offset. Light syntax styling is applied per line at render time.

use crate::ui::theme::Theme;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use serde_json::Value;

/// Scrollable JSON content. Cheap to rebuild whenever the selection changes.
#[derive(Debug, Default, Clone)]
pub struct JsonView {
    lines: Vec<String>,
    /// Index of the first visible line.
    pub scroll: usize,
}

impl JsonView {
    /// Build a viewer from a JSON value, pretty-printed.
    pub fn from_value(value: &Value) -> Self {
        let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
        Self::from_text(&text)
    }

    /// Build a viewer from arbitrary pre-formatted text.
    pub fn from_text(text: &str) -> Self {
        Self {
            lines: text.lines().map(str::to_string).collect(),
            scroll: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Reset scroll to the top (e.g. when the selection changes).
    pub fn reset_scroll(&mut self) {
        self.scroll = 0;
    }

    /// Scroll down by `n`, clamped so at least one line stays visible.
    pub fn scroll_down(&mut self, n: usize) {
        let max = self.lines.len().saturating_sub(1);
        self.scroll = (self.scroll + n).min(max);
    }

    pub fn scroll_up(&mut self, n: usize) {
        self.scroll = self.scroll.saturating_sub(n);
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll = 0;
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll = self.lines.len().saturating_sub(1);
    }

    /// Produce styled lines for the current scroll position and viewport height.
    pub fn visible_lines(&self, theme: &Theme, height: usize) -> Vec<Line<'static>> {
        self.lines
            .iter()
            .skip(self.scroll)
            .take(height)
            .map(|l| highlight_line(l, theme))
            .collect()
    }
}

/// Apply minimal JSON syntax styling to a single pretty-printed line.
///
/// Heuristic, not a full parser: colours the `"key":` portion distinctly from
/// the value, and tints bare scalar lines (numbers/booleans/null).
fn highlight_line(line: &str, theme: &Theme) -> Line<'static> {
    let trimmed = line.trim_start();
    let indent_len = line.len() - trimmed.len();
    let indent = &line[..indent_len];

    // Lines shaped like `"key": value` — split on the first `":` colon.
    if trimmed.starts_with('"') {
        if let Some(colon) = find_key_colon(trimmed) {
            let key = &trimmed[..colon]; // includes the closing quote
            let rest = &trimmed[colon..]; // starts at ':'
            return Line::from(vec![
                Span::raw(indent.to_string()),
                Span::styled(key.to_string(), theme.json_key),
                Span::styled(rest.to_string(), value_style(rest, theme)),
            ]);
        }
    }

    Line::from(vec![
        Span::raw(indent.to_string()),
        Span::styled(trimmed.to_string(), value_style(trimmed, theme)),
    ])
}

/// Find the index of the colon that separates a JSON key from its value,
/// i.e. the first `:` that follows the key's closing quote.
fn find_key_colon(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'"') {
        return None;
    }
    let mut i = 1;
    let mut escaped = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if !escaped => escaped = true,
            b'"' if !escaped => {
                // Closing quote found; next non-space should be ':'.
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b':' {
                    return Some(j);
                }
                return None;
            }
            _ => escaped = false,
        }
        i += 1;
    }
    None
}

/// Pick a style for a value fragment based on a cheap content sniff.
fn value_style(s: &str, theme: &Theme) -> Style {
    let v = s.trim_start_matches(':').trim().trim_end_matches(',');
    if v.starts_with('"') {
        theme.json_string
    } else if v == "true" || v == "false" {
        theme.json_bool
    } else if v == "null" {
        theme.json_null
    } else if !v.is_empty()
        && v.chars()
            .next()
            .map(|c| c.is_ascii_digit() || c == '-')
            .unwrap_or(false)
    {
        theme.json_number
    } else {
        theme.json_punct
    }
}
