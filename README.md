# wiremock-tui

A fast terminal UI for inspecting a **running** [WireMock](https://wiremock.org/)
instance through its admin REST API. Browse stub mappings and the request
journal, see what matched (and what didn't), inspect scenarios, and perform the
common cleanup actions — all without leaving your terminal.

Built in Rust with [ratatui](https://ratatui.rs/). v1 scope is **inspect +
delete** (no stub create/edit yet).

```
┌ wiremock-tui — http://localhost:8080 ───────────────── [● online] ┐
│ 1:Mappings  2:Requests  3:Scenarios                 auto-poll: off │
├───────────────────────────────┬───────────────────────────────────┤
│ ▌GET    /api/users   [200]     │ detail [1/24]                     │
│  POST   /api/login   [201]     │ {                                 │
│  ...                           │   "id": "…",                      │
│                                │   "request": { "method": "GET" }  │
├───────────────────────────────┴───────────────────────────────────┤
│ 12 mappings loaded  · ?:help q:quit r:refresh /:filter d:del       │
└────────────────────────────────────────────────────────────────────┘
```

## Features

- **Mappings** — browse all stub mappings; view the full, pretty-printed JSON.
- **Requests** — browse the request journal with a matched/unmatched marker;
  filter to unmatched only; find **near-misses** for a request.
- **Scenarios** — list scenarios with their current and possible states.
- **Cleanup** — delete a single mapping/request, delete-all mappings, clear the
  journal, reset mappings/scenarios, or a global reset — each behind a confirm.
- **Live-ish** — manual refresh plus an optional auto-poll toggle.
- **Resilient** — never panics on a bad/unreachable server; errors show in the
  status bar, the terminal is always restored on exit, and logs go to a file.

## Install

From source (requires a recent stable Rust toolchain):

```sh
git clone https://github.com/vplme/wiremock-tui
cd wiremock-tui
cargo install --path .
```

Prebuilt binaries for Linux (gnu + musl) and macOS (x86_64 + aarch64) are
attached to each [GitHub Release](https://github.com/vplme/wiremock-tui/releases).

## Usage

```sh
wiremock-tui --url http://localhost:8080
```

### Options

| Flag | Env | Default | Description |
|---|---|---|---|
| `-u, --url <URL>` | `WIREMOCK_URL` | `http://localhost:8080` | Base URL of the WireMock server |
| `--token <TOKEN>` | `WIREMOCK_TOKEN` | — | Bearer token for the admin API |
| `--basic <user:pass>` | `WIREMOCK_BASIC` | — | Basic auth credentials |
| `--timeout <MS>` | — | `5000` | HTTP timeout in milliseconds |
| `--poll <MS>` | — | `2000` | Auto-poll interval when enabled |
| `--limit <N>` | — | `1000` | Max mappings/requests to fetch |
| `--insecure` | — | `false` | Accept invalid TLS certificates |
| `--log-file <PATH>` | — | OS state dir | Where to write logs |
| `--config <PATH>` | — | OS config dir | Explicit config file path |
| `--profile <NAME>` | — | — | Named profile from the config file |

### Keybindings

| Key | Action |
|---|---|
| `1` / `2` / `3` | switch to Mappings / Requests / Scenarios |
| `Tab` / `Shift+Tab` | cycle tabs |
| `j` / `k`, `↓` / `↑` | move selection (or scroll the detail pane) |
| `g` / `G` | jump to top / bottom |
| `Enter` / `l` / `→` | focus the detail pane |
| `h` / `←` / `Esc` | back to the list |
| `/` | filter the list incrementally (`Esc` clears) |
| `r` | refresh the current tab |
| `R` | toggle auto-poll |
| `u` | Requests: show unmatched only |
| `n` | Requests: find near-misses for the selection |
| `d` | delete the selected mapping / request |
| `D` | delete-all mappings / clear journal |
| `x` | reset mappings / journal / scenarios |
| `X` | global reset (mappings + journal) |
| `?` | toggle help |
| `q` / `Ctrl+C` | quit |

Every destructive action opens a confirm dialog defaulting to **No**.

## Configuration

`wiremock-tui` reads an optional TOML config file (by default under your OS
config directory, e.g. `~/.config/wiremock-tui/config.toml`). CLI flags and
environment variables override it. See [`config.example.toml`](config.example.toml):

```toml
url = "http://localhost:8080"
poll = 2000

[profiles.staging]
url = "https://wiremock.staging.example.com"
token = "..."
```

Select a profile with `--profile staging`.

## Logging

The TUI cannot log to stdout while it owns the screen, so logs are written to a
file (override with `--log-file`). Control verbosity with the
`WIREMOCK_TUI_LOG` env var (e.g. `WIREMOCK_TUI_LOG=debug`).

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests use the [`wiremock`](https://crates.io/crates/wiremock) crate to stand up
a fake admin server, exercise the pure `App` model without a terminal, and
render each screen into a `TestBackend` buffer.

## License

[MIT](LICENSE)
