//! Command-line argument parsing via `clap`.

use clap::Parser;
use std::path::PathBuf;

/// A terminal UI for inspecting a running WireMock instance via its admin REST API.
#[derive(Parser, Debug, Clone)]
#[command(name = "wiremock-tui", version, about)]
pub struct Cli {
    /// Base URL of the WireMock server.
    #[arg(short, long, env = "WIREMOCK_URL")]
    pub url: Option<String>,

    /// Bearer token for the admin API.
    #[arg(long, env = "WIREMOCK_TOKEN")]
    pub token: Option<String>,

    /// Basic auth credentials in `user:pass` form.
    #[arg(long, env = "WIREMOCK_BASIC")]
    pub basic: Option<String>,

    /// HTTP timeout in milliseconds.
    #[arg(long)]
    pub timeout: Option<u64>,

    /// Auto-poll interval in milliseconds (used when auto-poll is enabled).
    #[arg(long)]
    pub poll: Option<u64>,

    /// Maximum number of mappings/requests to fetch.
    #[arg(long)]
    pub limit: Option<usize>,

    /// Accept invalid TLS certificates.
    #[arg(long)]
    pub insecure: bool,

    /// Write logs to this file (defaults to the OS state directory).
    #[arg(long)]
    pub log_file: Option<PathBuf>,

    /// Explicit config file path.
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Named profile to load from the config file.
    #[arg(long)]
    pub profile: Option<String>,
}
