# WireMock TUI — Implementation Plan

A terminal user interface for inspecting a **running** WireMock instance via its
admin REST API. Built in **Rust** with **ratatui**. Scope for v1 is
**inspect + delete** (no stub create/edit).

This document is self-contained: a future session should be able to implement the
whole tool from this file without further clarification.

---

## 1. Goals & Non-Goals

### Goals (v1)
- Connect to an existing WireMock server by base URL (e.g. `http://localhost:8080`).
- Browse all **stub mappings** in a scrollable, filterable list; view full JSON detail.
- Browse the **request journal** (logged requests); view full request/response detail.
- Show, for each request, whether it **matched** a stub or was **unmatched**, and
  surface **near-misses** for unmatched requests.
- **Delete** a single stub mapping; **delete all** stubs; **reset** the request journal.
- **Reset** scenarios and view scenario state.
- Live-ish refresh (manual `r` refresh + optional auto-poll toggle).
- Robust error handling: never panic on a bad/unreachable server; show a status bar error.

### Non-Goals (v1, explicitly deferred)
- Creating or editing stub mappings (open in `$EDITOR`) — planned for v2.
- Launching/managing a local WireMock process (jar/Docker).
- Recording/snapshot workflows (start/stop recording) — read status only, no start/stop UI in v1.
- Authentication beyond a static bearer token / basic auth passthrough.
- Persisting UI state between runs beyond a small config file.

---

## 2. Tech Stack & Dependencies

`Cargo.toml` dependencies (pin to latest compatible at implementation time; versions below are floors):

```toml
[package]
name = "wiremock-tui"
version = "0.1.0"
edition = "2021"
rust-version = "1.78"

[dependencies]
ratatui = "0.29"            # TUI widgets/layout
crossterm = "0.28"          # terminal backend + events (ratatui re-exports compatible ver.)
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time"] }
reqwest = { version = "0.12", features = ["json", "gzip"], default-features = false }
# Use rustls to avoid OpenSSL system dep:
# reqwest features = ["json", "gzip", "rustls-tls"], default-features = false
serde = { version = "1", features = ["derive"] }
serde_json = "1"
clap = { version = "4", features = ["derive", "env"] }
anyhow = "1"
thiserror = "1"
tui-input = "0.11"          # text input widget for the filter/search box
directories = "5"           # locate config dir cross-platform
tracing = "0.1"
tracing-appender = "0.2"    # optional: log to file (TUI can't log to stdout)

[dev-dependencies]
wiremock = "0.6"            # Rust wiremock crate to spin up a fake admin server in tests
tempfile = "3"
```

Notes:
- Prefer `reqwest` with **`rustls-tls`** (set `default-features = false`, add `rustls-tls`)
  so the binary has no OpenSSL system dependency — important for a distributable static-ish binary.
- TUI apps must not log to stdout/stderr while the alternate screen is active. Route `tracing`
  to a file via `tracing-appender` (e.g. `$XDG_STATE_HOME/wiremock-tui/log` or `--log-file`).

---

## 3. WireMock Admin API — Endpoints Used

Base path: `{base_url}/__admin`. All JSON. Confirmed against the official
WireMock admin OpenAPI spec.

### Stub mappings
| Method | Path | Use |
|---|---|---|
| GET | `/__admin/mappings?limit=&offset=` | List stub mappings (paginated). Response: `{ "mappings": [...], "meta": { "total": N } }` |
| GET | `/__admin/mappings/{id}` | Fetch one mapping by UUID (full detail) |
| DELETE | `/__admin/mappings/{id}` | Delete one mapping |
| DELETE | `/__admin/mappings` | Delete all mappings |
| POST | `/__admin/mappings/reset` | Reset to the default (file-backed) mappings |

### Request journal
| Method | Path | Use |
|---|---|---|
| GET | `/__admin/requests?limit=&since=` | List logged requests. Response: `{ "requests": [...], "meta": {...}, "requestJournalDisabled": bool }` |
| GET | `/__admin/requests/{id}` | Fetch one logged request entry |
| DELETE | `/__admin/requests/{id}` | Delete one journal entry |
| DELETE | `/__admin/requests` | Clear the journal |
| GET | `/__admin/requests/unmatched` | List requests that matched no stub |
| GET | `/__admin/requests/unmatched/near-misses` | Near-misses for unmatched requests |

### Near misses
| Method | Path | Use |
|---|---|---|
| POST | `/__admin/near-misses/request` | Closest stubs to a given request (used on a journal entry's "find near misses") |

### Scenarios
| Method | Path | Use |
|---|---|---|
| GET | `/__admin/scenarios` | List scenarios + current state. Response: `{ "scenarios": [...] }` |
| POST | `/__admin/scenarios/reset` | Reset all scenarios to `Started` |

### Recordings (read-only in v1)
| Method | Path | Use |
|---|---|---|
| GET | `/__admin/recordings/status` | Show recording status in the status/health view only |

### System
| Method | Path | Use |
|---|---|---|
| POST | `/__admin/reset` | Reset mappings **and** journal (the global "Reset all" action) |
| GET | `/__admin/health` *(if present)* | Health probe; fall back to `GET /__admin/mappings?limit=1` for connectivity check |

Each journal request entry of interest contains roughly:
`{ id, request: { method, url, absoluteUrl, headers, cookies, body, queryParams, clientIp, loggedDate }, responseDefinition, response, wasMatched, stubMapping }`.
A stub mapping contains roughly:
`{ id, uuid, name, request: { method, url/urlPath/urlPattern, headers, queryParameters, bodyPatterns }, response: { status, body/jsonBody, headers, fixedDelayMilliseconds }, priority, scenarioName, requiredScenarioState, newScenarioState, metadata, persistent }`.

The client must treat all of these as **best-effort partial structs** with
`#[serde(default)]` + a captured `serde_json::Value` for the raw payload, because
WireMock mappings are open-ended. The detail view renders the **raw pretty-printed JSON**,
not a typed projection, so unknown fields are never lost.

---

## 4. Architecture

Elm-ish / unidirectional with an async data layer. Single-threaded UI loop, async
network work on a tokio runtime, communicating over channels.

```
+----------------------+        Action          +----------------------+
|   Event loop (UI)    |  ───────────────────▶  |   Api worker (tokio) |
|  - crossterm events  |                        |  - reqwest client    |
|  - draw via ratatui  |  ◀───────────────────  |  - calls admin API   |
+----------------------+        Message         +----------------------+
         │  owns App state (model)
         ▼
   render(frame, &App)
```

- **App (model):** all UI state — current screen/tab, lists + selection, filter text,
  loaded data, in-flight flags, last error, status line, modal/confirm state.
- **Action:** user intent produced by key handling (e.g. `RefreshMappings`,
  `DeleteSelectedMapping`, `OpenDetail`, `SwitchTab(Requests)`, `ConfirmYes`).
- **Message:** results from the api worker (e.g. `MappingsLoaded(Vec<..>)`,
  `RequestsLoaded(..)`, `ActionSucceeded(text)`, `ApiError(String)`).
- The UI thread sends `Action`→ a command translator that issues async calls via an
  `mpsc` channel to the worker; worker replies via another `mpsc` channel which the UI
  loop drains each tick. Use `crossterm`'s `EventStream` or a small polling loop with a
  16–50 ms tick. Recommended: a `tokio::select!` over (terminal events, worker messages, tick timer).

Keep it simple: **one** async task owns the `ApiClient`; the UI loop never blocks on I/O.

---

## 5. Module / File Layout

```
src/
  main.rs            # CLI parse, config load, runtime + terminal setup, run loop, teardown
  cli.rs             # clap Args (base_url, token, basic auth, timeout, poll interval, log file)
  config.rs          # load/merge config file + env + CLI flags -> resolved Config
  app.rs             # App model, Screen/Tab enums, state transitions, update(action)->cmd
  action.rs          # Action enum (user intents) + Message enum (worker results)
  ui/
    mod.rs           # top-level render(frame, &App): layout (tab bar, body, status bar)
    mappings.rs      # mappings list + detail pane rendering
    requests.rs      # request journal list + detail pane rendering
    scenarios.rs     # scenarios list + state
    components.rs    # reusable: status bar, help overlay, confirm modal, filter input, json viewer
    theme.rs         # colors/styles, focus highlighting
  api/
    mod.rs           # ApiClient: reqwest wrapper, base url, auth, timeout, error mapping
    models.rs        # serde structs: Mapping, LoggedRequest, Scenario, paginated wrappers
    worker.rs        # async task: receives ApiCommand, calls client, sends Message back
  json_view.rs       # pretty-print + scrollable, optionally syntax-highlighted JSON widget
  error.rs           # AppError (thiserror), user-facing messages
tests/
  api_client.rs      # integration tests against the `wiremock` crate fake server
```

---

## 6. Screens & Interaction

Tabbed single-window layout:

```
┌ wiremock-tui ──── http://localhost:8080 ─────────────── [●online] ┐
│ [1]Mappings  [2]Requests  [3]Scenarios            (auto-poll: off) │  <- tab bar
├───────────────────────────────┬───────────────────────────────────┤
│ list (left, ~40%)             │ detail (right, ~60%)               │
│ > GET /api/users   200        │ pretty-printed JSON of selection   │
│   POST /api/login  201        │ (scrollable)                       │
│   ...                         │                                    │
├───────────────────────────────┴───────────────────────────────────┤
│ status / error line · key hints                                    │
└────────────────────────────────────────────────────────────────────┘
```

### Tabs
1. **Mappings** — list of stub mappings (method + url + status + name). Detail pane shows raw JSON.
2. **Requests** — request journal. List shows method + url + status + matched/unmatched marker + timestamp.
   Detail shows the full logged request and the matched stub (or near-misses if unmatched).
   Sub-filter toggle: All / Unmatched only.
3. **Scenarios** — list scenario name + current state + possible states.

### Global keybindings
| Key | Action |
|---|---|
| `1`/`2`/`3` or `Tab`/`Shift+Tab` | switch tab |
| `j`/`k` or `↓`/`↑` | move selection |
| `g`/`G` | top / bottom |
| `Enter` or `l`/`→` | focus detail pane / open detail |
| `h`/`←` or `Esc` | back to list / close overlay |
| `/` | filter list (incremental, fuzzy-ish substring) |
| `r` | refresh current tab |
| `R` | toggle auto-poll (interval from config, default 2s) |
| `d` | delete selected (mapping or request entry) — opens confirm modal |
| `D` | destructive bulk: delete-all (mappings tab) / clear-journal (requests tab) — confirm |
| `x` | reset journal (requests tab) / reset scenarios (scenarios tab) — confirm |
| `y` | copy selected detail JSON to clipboard (optional; via `arboard`, feature-gated) |
| `?` | toggle help overlay |
| `q` or `Ctrl+C` | quit |

### Modals
- **Confirm modal** for every destructive action (`d`, `D`, `x`, global reset). Default
  highlight on "No". `y`/`Enter`=confirm only when Yes is selected; `n`/`Esc`=cancel.
- **Help overlay** (`?`): full key list.
- **Error toast/status line:** transient errors shown in the status bar in red with the
  HTTP status + short message; full error retrievable in the log file.

---

## 7. CLI & Config

`clap` args (all overridable by config file and env):
```
wiremock-tui [OPTIONS]
  -u, --url <URL>          Base URL of the WireMock server [env: WIREMOCK_URL] [default: http://localhost:8080]
      --token <TOKEN>      Bearer token for admin API [env: WIREMOCK_TOKEN]
      --basic <user:pass>  Basic auth credentials [env: WIREMOCK_BASIC]
      --timeout <MS>       HTTP timeout in ms [default: 5000]
      --poll <MS>          Auto-poll interval when enabled [default: 2000]
      --insecure           Accept invalid TLS certs
      --log-file <PATH>    Write logs here (default: OS state dir)
      --config <PATH>      Explicit config file path
```

Config file: TOML at `directories::ProjectDirs("", "", "wiremock-tui")/config.toml`.
Stores last-used url, poll interval, theme, and optionally **named profiles**
(`[profiles.local]`, `[profiles.staging]`) so users can switch servers quickly
(`--profile staging`). Resolution order: CLI flag > env > selected profile > defaults.

---

## 8. API Client Details

- One `reqwest::Client` built once (connection reuse, gzip, configured timeout, optional
  `danger_accept_invalid_certs` for `--insecure`, optional default auth header).
- Methods return `Result<T, AppError>`; map non-2xx to `AppError::Http { status, body }`.
- `list_mappings(limit, offset)`, `get_mapping(id)`, `delete_mapping(id)`, `delete_all_mappings()`,
  `reset_mappings()`, `list_requests(limit)`, `get_request(id)`, `delete_request(id)`,
  `clear_journal()`, `list_unmatched()`, `near_misses_for(request)`, `list_scenarios()`,
  `reset_scenarios()`, `global_reset()`, `health()`.
- Pagination: mappings can be large — fetch with `limit` (default 100) and lazy-load more on
  scroll-to-bottom, or fetch `meta.total` first then page. v1: fetch up to a configurable cap
  (default 1000) and show a "showing N of M" note.
- Connectivity check on startup: call `health()`; on failure fall back to
  `list_mappings(1,0)`. Reflect online/offline in the tab-bar indicator.

---

## 9. Error Handling & Resilience

- Wrap terminal setup/teardown so a panic still restores the terminal (install a panic hook
  that disables raw mode + leaves alt screen, then prints the panic). Use a guard struct with `Drop`.
- All network errors are caught and surfaced in the status line; the app stays usable.
- Empty states ("No mappings", "Journal disabled", "Server unreachable — press r to retry").
- Detect `requestJournalDisabled: true` and show a clear banner on the Requests tab.

---

## 10. Testing Strategy

- **Unit:** serde round-trip tests for `models.rs` against real WireMock sample payloads
  (embed a few JSON fixtures in `tests/fixtures/`).
- **API integration:** use the Rust `wiremock` crate to stand up a fake server that responds
  on `/__admin/...` paths; assert `ApiClient` parses/handles them, including error statuses
  and a journal-disabled response.
- **State logic:** unit-test `App::update(action)` transitions (selection movement, tab switch,
  filter application, confirm-modal flow) with no terminal — model is pure.
- **Render smoke test:** ratatui `TestBackend` — render each screen with sample state into a
  fixed-size buffer and assert key cells/labels appear (catches layout panics).
- CI: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`.

---

## 11. Implementation Milestones (ordered, each independently committable)

1. **Scaffold:** `cargo init`, dependencies, `cli.rs`, `config.rs`, panic-safe terminal
   setup/teardown, empty ratatui loop that draws "Hello" + quits on `q`. Add `.gitignore`,
   GitHub Actions CI (fmt/clippy/test). Commit.
2. **API client + models:** `api/models.rs`, `api/mod.rs`, integration tests with the
   `wiremock` crate. No UI yet. Commit.
3. **Async worker wiring:** `action.rs`, `api/worker.rs`, channels, `App` model skeleton,
   tick loop with `tokio::select!`. Commit.
4. **Mappings tab:** list + detail (raw JSON viewer in `json_view.rs`), selection, `/` filter,
   `r` refresh. Commit.
5. **Requests tab:** journal list + detail, matched/unmatched marker, unmatched filter,
   near-misses view, journal-disabled banner. Commit.
6. **Scenarios tab:** list + state. Commit.
7. **Destructive actions:** confirm modal component + delete mapping / delete-all /
   clear journal / reset journal / reset scenarios / global reset. Commit.
8. **Polish:** auto-poll toggle, help overlay, status/error line, online indicator, theming,
   config profiles, empty/error states. Commit.
9. **Docs + release:** rewrite `README.md` (install, usage, screenshots/asciinema, keybindings
   table). Add `LICENSE` (**MIT**) and `license = "MIT"` in `Cargo.toml`. Add a tag-triggered
   **release workflow** that cross-compiles binaries for Linux (x86_64-gnu + musl static) and
   macOS (x86_64 + aarch64) and attaches them to the GitHub Release. Optional: clipboard copy. Commit.

Each milestone ends green (`cargo clippy` + `cargo test`) and is pushed to
`claude/wiremock-tui-plan-zlg6a5`.

---

## 12. Open Decisions Already Made
- Language: **Rust + ratatui** (cargo verified working in this environment).
- Scope: **inspect + delete** (no create/edit in v1).
- Connection: **client to a running instance** (no local process management).
- TLS: **rustls** (no OpenSSL dependency).
- Detail rendering: **raw pretty-printed JSON** (lossless), not typed projection.
- License: **MIT**.
- CI/distribution: **full release CI** — fmt/clippy/test on push/PR, plus a tag-triggered
  workflow that builds prebuilt binaries (Linux gnu+musl, macOS x86_64+aarch64) and publishes
  them to GitHub Releases.

## 13. Future (v2+) ideas
- Create/edit mappings via `$EDITOR` round-trip with client-side JSON validation.
- Start/stop recording + snapshot-to-mappings workflow.
- Diff view between a request and the stub it matched.
- Save/export selected mappings to disk; import from file.
- Mock-server lifecycle management (spawn standalone jar / Docker).
- Search across journal by body/header content (uses `POST /__admin/requests/find`).
