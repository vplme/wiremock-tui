//! User-facing error type for the application.

use thiserror::Error;

/// Errors surfaced by the API client and worker. These are formatted into the
/// status bar, so their `Display` impl should be short and human-readable.
#[derive(Debug, Error)]
pub enum AppError {
    /// The request reached the server but it returned a non-2xx status.
    #[error("HTTP {status}: {message}")]
    Http { status: u16, message: String },

    /// The request never completed (connection refused, timeout, DNS, TLS...).
    #[error("request failed: {0}")]
    Transport(String),

    /// The response body could not be parsed as the expected JSON shape.
    #[error("failed to parse response: {0}")]
    Decode(String),
}

impl AppError {
    /// A compact one-line summary suitable for the status bar.
    pub fn short(&self) -> String {
        match self {
            AppError::Http { status, message } => {
                let trimmed = message.trim();
                if trimmed.is_empty() {
                    format!("HTTP {status}")
                } else {
                    // Keep status bar tidy: collapse whitespace, cap length.
                    let collapsed: String =
                        trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
                    let capped: String = collapsed.chars().take(160).collect();
                    format!("HTTP {status}: {capped}")
                }
            }
            AppError::Transport(m) => format!("connection error: {m}"),
            AppError::Decode(m) => format!("parse error: {m}"),
        }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_decode() {
            AppError::Decode(e.to_string())
        } else if let Some(status) = e.status() {
            AppError::Http {
                status: status.as_u16(),
                message: e.to_string(),
            }
        } else {
            AppError::Transport(e.to_string())
        }
    }
}
