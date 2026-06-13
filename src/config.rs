//! Configuration resolution: merge config file + env + CLI flags.
//!
//! Resolution order (highest precedence first): CLI flag > env > selected
//! profile > top-level config file value > built-in default.

use crate::cli::Cli;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_URL: &str = "http://localhost:8080";
const DEFAULT_TIMEOUT_MS: u64 = 5000;
const DEFAULT_POLL_MS: u64 = 2000;
const DEFAULT_LIMIT: usize = 1000;

/// Fully resolved configuration the rest of the app runs against.
#[derive(Debug, Clone)]
pub struct Config {
    pub url: String,
    pub token: Option<String>,
    pub basic: Option<String>,
    pub timeout: Duration,
    pub poll_interval: Duration,
    pub limit: usize,
    pub insecure: bool,
    pub log_file: Option<PathBuf>,
}

/// Raw config-file shape. Every field is optional so partial files are valid.
#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    url: Option<String>,
    token: Option<String>,
    basic: Option<String>,
    timeout: Option<u64>,
    poll: Option<u64>,
    limit: Option<usize>,
    insecure: Option<bool>,
    log_file: Option<PathBuf>,
    #[serde(default)]
    profiles: HashMap<String, Profile>,
}

#[derive(Debug, Default, Deserialize)]
struct Profile {
    url: Option<String>,
    token: Option<String>,
    basic: Option<String>,
    timeout: Option<u64>,
    poll: Option<u64>,
    limit: Option<usize>,
    insecure: Option<bool>,
}

impl Config {
    /// Resolve configuration from CLI args, environment, and config file.
    pub fn resolve(cli: &Cli) -> anyhow::Result<Self> {
        let file = load_file(cli)?;

        // Select an active profile if requested.
        let profile = cli
            .profile
            .as_ref()
            .and_then(|name| file.profiles.get(name));

        // Helper closures pick the first present value in precedence order.
        let url = cli
            .url
            .clone()
            .or_else(|| profile.and_then(|p| p.url.clone()))
            .or_else(|| file.url.clone())
            .unwrap_or_else(|| DEFAULT_URL.to_string());

        let token = cli
            .token
            .clone()
            .or_else(|| profile.and_then(|p| p.token.clone()))
            .or_else(|| file.token.clone());

        let basic = cli
            .basic
            .clone()
            .or_else(|| profile.and_then(|p| p.basic.clone()))
            .or_else(|| file.basic.clone());

        let timeout_ms = cli
            .timeout
            .or_else(|| profile.and_then(|p| p.timeout))
            .or(file.timeout)
            .unwrap_or(DEFAULT_TIMEOUT_MS);

        let poll_ms = cli
            .poll
            .or_else(|| profile.and_then(|p| p.poll))
            .or(file.poll)
            .unwrap_or(DEFAULT_POLL_MS);

        let limit = cli
            .limit
            .or_else(|| profile.and_then(|p| p.limit))
            .or(file.limit)
            .unwrap_or(DEFAULT_LIMIT);

        let insecure = cli.insecure
            || profile.and_then(|p| p.insecure).unwrap_or(false)
            || file.insecure.unwrap_or(false);

        let log_file = cli.log_file.clone().or(file.log_file);

        // Normalise: strip a trailing slash so we can join `/__admin` cleanly.
        let url = url.trim_end_matches('/').to_string();

        Ok(Config {
            url,
            token,
            basic,
            timeout: Duration::from_millis(timeout_ms),
            poll_interval: Duration::from_millis(poll_ms),
            limit,
            insecure,
            log_file,
        })
    }
}

/// Locate and parse the config file, if any. A missing file is not an error.
fn load_file(cli: &Cli) -> anyhow::Result<FileConfig> {
    let path = match &cli.config {
        Some(p) => Some(p.clone()),
        None => default_config_path(),
    };

    let Some(path) = path else {
        return Ok(FileConfig::default());
    };

    if !path.exists() {
        return Ok(FileConfig::default());
    }

    let text = std::fs::read_to_string(&path)
        .map_err(|e| anyhow::anyhow!("reading config {}: {e}", path.display()))?;
    let parsed: FileConfig = toml::from_str(&text)
        .map_err(|e| anyhow::anyhow!("parsing config {}: {e}", path.display()))?;
    Ok(parsed)
}

/// The default config file location under the OS config directory.
pub fn default_config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "wiremock-tui")
        .map(|dirs| dirs.config_dir().join("config.toml"))
}

/// The default log file location under the OS state/data directory.
pub fn default_log_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "wiremock-tui").map(|dirs| {
        let base = dirs.state_dir().unwrap_or_else(|| dirs.data_dir());
        base.join("wiremock-tui.log")
    })
}
