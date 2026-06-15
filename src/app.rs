//! The application model: all UI state plus the pure-ish update logic.
//!
//! Key handling produces [`ApiCommand`]s (queued in `outbox`) and mutates local
//! state; worker [`Message`]s are applied in [`App::apply_message`]. Rendering
//! lives in [`crate::ui`] and only reads from `App`.

use crate::action::{ApiCommand, Message};
use crate::api::models::{JournalEntry, Mapping, RequestsResponse, Scenario};
use crate::config::Config;
use crate::json_view::JsonView;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;
use std::time::{Duration, Instant};
use tui_input::backend::crossterm::EventHandler;
use tui_input::Input;

/// The three top-level tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Mappings,
    Requests,
    Scenarios,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Mappings, Tab::Requests, Tab::Scenarios];

    pub fn index(self) -> usize {
        match self {
            Tab::Mappings => 0,
            Tab::Requests => 1,
            Tab::Scenarios => 2,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Tab::Mappings => "Mappings",
            Tab::Requests => "Requests",
            Tab::Scenarios => "Scenarios",
        }
    }

    fn next(self) -> Tab {
        Tab::ALL[(self.index() + 1) % Tab::ALL.len()]
    }

    fn prev(self) -> Tab {
        Tab::ALL[(self.index() + Tab::ALL.len() - 1) % Tab::ALL.len()]
    }
}

/// Which pane currently receives navigation keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Detail,
}

/// Severity of the status-bar message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Ok,
    Error,
}

/// A pending destructive action awaiting confirmation.
#[derive(Debug)]
pub struct Confirm {
    pub prompt: String,
    pub command: ApiCommand,
    pub yes_selected: bool,
}

/// The complete UI state.
pub struct App {
    pub config: Config,
    pub tab: Tab,
    pub focus: Focus,
    pub should_quit: bool,

    // Data per tab.
    pub mappings: Vec<Mapping>,
    pub mappings_total: usize,
    pub mapping_sel: usize,

    pub requests: Vec<JournalEntry>,
    pub journal_disabled: bool,
    pub request_sel: usize,
    pub unmatched_only: bool,
    pub near_misses: Option<Vec<Value>>,

    pub scenarios: Vec<Scenario>,
    pub scenario_sel: usize,

    // Shared detail pane content for the current selection.
    pub detail: JsonView,

    // Filtering.
    pub filter: String,
    pub filter_editing: bool,
    filter_input: Input,

    // Status & connectivity.
    pub status: String,
    pub status_kind: StatusKind,
    pub online: bool,
    pub online_detail: String,
    pub in_flight: usize,

    // Toggles & overlays.
    pub auto_poll: bool,
    pub show_help: bool,
    pub confirm: Option<Confirm>,

    last_poll: Instant,
    outbox: Vec<ApiCommand>,
}

impl App {
    pub fn new(config: Config) -> Self {
        let mut app = App {
            config,
            tab: Tab::Mappings,
            focus: Focus::List,
            should_quit: false,
            mappings: Vec::new(),
            mappings_total: 0,
            mapping_sel: 0,
            requests: Vec::new(),
            journal_disabled: false,
            request_sel: 0,
            unmatched_only: false,
            near_misses: None,
            scenarios: Vec::new(),
            scenario_sel: 0,
            detail: JsonView::default(),
            filter: String::new(),
            filter_editing: false,
            filter_input: Input::default(),
            status: "Loading…".to_string(),
            status_kind: StatusKind::Info,
            online: false,
            online_detail: String::new(),
            in_flight: 0,
            auto_poll: false,
            show_help: false,
            confirm: None,
            last_poll: Instant::now(),
            outbox: Vec::new(),
        };
        // Kick off the initial loads.
        app.queue(ApiCommand::RefreshHealth);
        app.refresh_current();
        app
    }

    // --- Outbox -------------------------------------------------------------

    fn queue(&mut self, cmd: ApiCommand) {
        self.in_flight += 1;
        self.outbox.push(cmd);
    }

    /// Drain queued commands for the main loop to dispatch to the worker.
    pub fn take_outbox(&mut self) -> Vec<ApiCommand> {
        std::mem::take(&mut self.outbox)
    }

    pub fn loading(&self) -> bool {
        self.in_flight > 0
    }

    // --- Refresh helpers ----------------------------------------------------

    /// Refresh the data backing the current tab.
    pub fn refresh_current(&mut self) {
        match self.tab {
            Tab::Mappings => self.queue(ApiCommand::RefreshMappings),
            Tab::Requests => self.queue(ApiCommand::RefreshRequests),
            Tab::Scenarios => self.queue(ApiCommand::RefreshScenarios),
        }
    }

    /// Whether enough time has elapsed to auto-poll, and do so if enabled.
    pub fn maybe_poll(&mut self) {
        if !self.auto_poll {
            return;
        }
        if self.last_poll.elapsed() >= self.config.poll_interval {
            self.last_poll = Instant::now();
            self.refresh_current();
            self.queue(ApiCommand::RefreshHealth);
        }
    }

    // --- Filtering ----------------------------------------------------------

    /// Indices into `self.mappings` that pass the current filter.
    pub fn filtered_mappings(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        self.mappings
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                f.is_empty()
                    || format!("{} {} {}", m.method(), m.url(), m.display_name())
                        .to_lowercase()
                        .contains(&f)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Indices into `self.requests` that pass the filter and unmatched toggle.
    pub fn filtered_requests(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        self.requests
            .iter()
            .enumerate()
            .filter(|(_, r)| !self.unmatched_only || !r.matched())
            .filter(|(_, r)| {
                f.is_empty()
                    || format!("{} {}", r.method(), r.url())
                        .to_lowercase()
                        .contains(&f)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn filtered_scenarios(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        self.scenarios
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                f.is_empty()
                    || format!("{} {}", s.display_name(), s.display_state())
                        .to_lowercase()
                        .contains(&f)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Number of items currently visible in the active tab's list.
    pub fn visible_len(&self) -> usize {
        match self.tab {
            Tab::Mappings => self.filtered_mappings().len(),
            Tab::Requests => self.filtered_requests().len(),
            Tab::Scenarios => self.filtered_scenarios().len(),
        }
    }

    /// Currently selected list index (into the *filtered* list) for the tab.
    pub fn selection(&self) -> usize {
        match self.tab {
            Tab::Mappings => self.mapping_sel,
            Tab::Requests => self.request_sel,
            Tab::Scenarios => self.scenario_sel,
        }
    }

    fn set_selection(&mut self, v: usize) {
        match self.tab {
            Tab::Mappings => self.mapping_sel = v,
            Tab::Requests => self.request_sel = v,
            Tab::Scenarios => self.scenario_sel = v,
        }
    }

    /// The raw JSON of the selected mapping, used for delete confirmation etc.
    fn selected_mapping(&self) -> Option<&Mapping> {
        let idx = *self.filtered_mappings().get(self.mapping_sel)?;
        self.mappings.get(idx)
    }

    fn selected_request(&self) -> Option<&JournalEntry> {
        let idx = *self.filtered_requests().get(self.request_sel)?;
        self.requests.get(idx)
    }

    // --- Detail rebuild -----------------------------------------------------

    /// Recompute the detail pane content for the current selection.
    pub fn rebuild_detail(&mut self) {
        let view = match self.tab {
            Tab::Mappings => self
                .selected_mapping()
                .map(|m| JsonView::from_value(&m.raw))
                .unwrap_or_default(),
            Tab::Requests => {
                if let Some(misses) = &self.near_misses {
                    let v = Value::Array(misses.clone());
                    let mut jv = JsonView::from_text(&format!(
                        "// near-misses for selected request\n{}",
                        serde_json::to_string_pretty(&v).unwrap_or_default()
                    ));
                    jv.reset_scroll();
                    jv
                } else {
                    self.selected_request()
                        .map(|r| JsonView::from_value(&r.raw))
                        .unwrap_or_default()
                }
            }
            Tab::Scenarios => {
                let idx = self.filtered_scenarios().get(self.scenario_sel).copied();
                idx.and_then(|i| self.scenarios.get(i))
                    .map(|s| JsonView::from_value(&s.raw))
                    .unwrap_or_default()
            }
        };
        self.detail = view;
    }

    // --- Key handling -------------------------------------------------------

    /// Handle a key event. Returns nothing; effects are queued in `outbox`.
    pub fn on_key(&mut self, key: KeyEvent) {
        // Global quit on Ctrl-C regardless of mode.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }

        // Modal: confirm dialog captures all input.
        if self.confirm.is_some() {
            self.handle_confirm_key(key);
            return;
        }

        // Help overlay: any key closes it.
        if self.show_help {
            if matches!(
                key.code,
                KeyCode::Char('?') | KeyCode::Esc | KeyCode::Char('q')
            ) {
                self.show_help = false;
            }
            return;
        }

        // Filter editing captures most keys.
        if self.filter_editing {
            self.handle_filter_key(key);
            return;
        }

        self.handle_normal_key(key);
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Left
            | KeyCode::Right
            | KeyCode::Char('h')
            | KeyCode::Char('l')
            | KeyCode::Tab => {
                if let Some(c) = &mut self.confirm {
                    c.yes_selected = !c.yes_selected;
                }
            }
            KeyCode::Char('y') => self.resolve_confirm(true),
            KeyCode::Char('n') | KeyCode::Esc => self.resolve_confirm(false),
            KeyCode::Enter => {
                let yes = self
                    .confirm
                    .as_ref()
                    .map(|c| c.yes_selected)
                    .unwrap_or(false);
                self.resolve_confirm(yes);
            }
            _ => {}
        }
    }

    fn resolve_confirm(&mut self, proceed: bool) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        if proceed {
            self.queue(confirm.command);
            self.set_status("Working…", StatusKind::Info);
        } else {
            self.set_status("Cancelled", StatusKind::Info);
        }
    }

    fn handle_filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter | KeyCode::Esc => {
                self.filter_editing = false;
                if key.code == KeyCode::Esc {
                    // Esc clears the filter entirely.
                    self.filter.clear();
                    self.filter_input.reset();
                }
                self.clamp_selection();
                self.rebuild_detail();
            }
            _ => {
                self.filter_input
                    .handle_event(&crossterm::event::Event::Key(key));
                self.filter = self.filter_input.value().to_string();
                self.clamp_selection();
                self.rebuild_detail();
            }
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.show_help = true,

            // Tab switching.
            KeyCode::Char('1') => self.switch_tab(Tab::Mappings),
            KeyCode::Char('2') => self.switch_tab(Tab::Requests),
            KeyCode::Char('3') => self.switch_tab(Tab::Scenarios),
            KeyCode::Tab => {
                let t = self.tab.next();
                self.switch_tab(t);
            }
            KeyCode::BackTab => {
                let t = self.tab.prev();
                self.switch_tab(t);
            }

            // Movement.
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            KeyCode::Char('g') => self.move_top(),
            KeyCode::Char('G') => self.move_bottom(),

            // Focus / detail.
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                self.focus = Focus::Detail;
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Esc => {
                self.focus = Focus::List;
            }

            // Filter.
            KeyCode::Char('/') => {
                self.filter_editing = true;
                self.filter_input = Input::new(self.filter.clone());
            }

            // Refresh / poll.
            KeyCode::Char('r') => {
                self.refresh_current();
                self.queue(ApiCommand::RefreshHealth);
                self.set_status("Refreshing…", StatusKind::Info);
            }
            KeyCode::Char('R') => {
                self.auto_poll = !self.auto_poll;
                self.last_poll = Instant::now();
                let msg = if self.auto_poll {
                    "Auto-poll ON"
                } else {
                    "Auto-poll OFF"
                };
                self.set_status(msg, StatusKind::Info);
            }

            // Requests: unmatched filter toggle and near-misses.
            KeyCode::Char('u') if self.tab == Tab::Requests => {
                self.unmatched_only = !self.unmatched_only;
                self.clamp_selection();
                self.near_misses = None;
                self.rebuild_detail();
            }
            KeyCode::Char('n') if self.tab == Tab::Requests => {
                self.request_near_misses();
            }

            // Destructive actions.
            KeyCode::Char('d') => self.delete_selected(),
            KeyCode::Char('D') => self.bulk_delete(),
            KeyCode::Char('x') => self.reset_action(),
            KeyCode::Char('X') => self.global_reset(),

            _ => {}
        }
    }

    fn switch_tab(&mut self, tab: Tab) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.focus = Focus::List;
        self.filter.clear();
        self.filter_editing = false;
        self.near_misses = None;
        self.clamp_selection();
        self.rebuild_detail();
        self.refresh_current();
    }

    // --- Movement -----------------------------------------------------------

    fn move_down(&mut self) {
        if self.focus == Focus::Detail {
            self.detail.scroll_down(1);
            return;
        }
        let len = self.visible_len();
        if len == 0 {
            return;
        }
        let sel = (self.selection() + 1).min(len - 1);
        self.set_selection(sel);
        self.on_selection_changed();
    }

    fn move_up(&mut self) {
        if self.focus == Focus::Detail {
            self.detail.scroll_up(1);
            return;
        }
        let sel = self.selection().saturating_sub(1);
        self.set_selection(sel);
        self.on_selection_changed();
    }

    fn move_top(&mut self) {
        if self.focus == Focus::Detail {
            self.detail.scroll_to_top();
            return;
        }
        self.set_selection(0);
        self.on_selection_changed();
    }

    fn move_bottom(&mut self) {
        if self.focus == Focus::Detail {
            self.detail.scroll_to_bottom();
            return;
        }
        let len = self.visible_len();
        if len > 0 {
            self.set_selection(len - 1);
        }
        self.on_selection_changed();
    }

    fn on_selection_changed(&mut self) {
        self.near_misses = None;
        self.rebuild_detail();
    }

    /// Keep the active selection within the bounds of the filtered list.
    fn clamp_selection(&mut self) {
        let len = self.visible_len();
        let max = len.saturating_sub(1);
        let sel = self.selection().min(max);
        self.set_selection(sel);
    }

    // --- Destructive actions ------------------------------------------------

    fn delete_selected(&mut self) {
        match self.tab {
            Tab::Mappings => {
                if let Some(m) = self.selected_mapping() {
                    if let Some(id) = m.ident() {
                        let id = id.to_string();
                        let label = format!("{} {}", m.method(), m.url());
                        self.confirm = Some(Confirm {
                            prompt: format!("Delete mapping?\n{label}"),
                            command: ApiCommand::DeleteMapping(id),
                            yes_selected: false,
                        });
                    } else {
                        self.set_status("Mapping has no id; cannot delete", StatusKind::Error);
                    }
                }
            }
            Tab::Requests => {
                if let Some(r) = self.selected_request() {
                    if let Some(id) = r.id.clone() {
                        let label = format!("{} {}", r.method(), r.url());
                        self.confirm = Some(Confirm {
                            prompt: format!("Delete journal entry?\n{label}"),
                            command: ApiCommand::DeleteRequest(id),
                            yes_selected: false,
                        });
                    } else {
                        self.set_status("Entry has no id; cannot delete", StatusKind::Error);
                    }
                }
            }
            Tab::Scenarios => {
                self.set_status(
                    "Scenarios cannot be deleted (use x to reset)",
                    StatusKind::Info,
                );
            }
        }
    }

    fn bulk_delete(&mut self) {
        match self.tab {
            Tab::Mappings => {
                self.confirm = Some(Confirm {
                    prompt: "Delete ALL mappings?".to_string(),
                    command: ApiCommand::DeleteAllMappings,
                    yes_selected: false,
                });
            }
            Tab::Requests => {
                self.confirm = Some(Confirm {
                    prompt: "Clear the entire request journal?".to_string(),
                    command: ApiCommand::ClearJournal,
                    yes_selected: false,
                });
            }
            Tab::Scenarios => {}
        }
    }

    fn reset_action(&mut self) {
        match self.tab {
            Tab::Mappings => {
                self.confirm = Some(Confirm {
                    prompt: "Reset mappings to file-backed defaults?".to_string(),
                    command: ApiCommand::ResetMappings,
                    yes_selected: false,
                });
            }
            Tab::Requests => {
                self.confirm = Some(Confirm {
                    prompt: "Clear the request journal?".to_string(),
                    command: ApiCommand::ClearJournal,
                    yes_selected: false,
                });
            }
            Tab::Scenarios => {
                self.confirm = Some(Confirm {
                    prompt: "Reset all scenarios to their start state?".to_string(),
                    command: ApiCommand::ResetScenarios,
                    yes_selected: false,
                });
            }
        }
    }

    fn global_reset(&mut self) {
        self.confirm = Some(Confirm {
            prompt: "Reset EVERYTHING? (mappings + request journal)".to_string(),
            command: ApiCommand::GlobalReset,
            yes_selected: false,
        });
    }

    fn request_near_misses(&mut self) {
        if self.near_misses.is_some() {
            // Toggle back to the raw view.
            self.near_misses = None;
            self.rebuild_detail();
            return;
        }
        let Some(entry) = self.selected_request() else {
            return;
        };
        // The near-misses endpoint takes a logged-request shape; send its
        // `request` sub-object if present, else the whole entry.
        let req = entry
            .raw
            .get("request")
            .cloned()
            .unwrap_or_else(|| entry.raw.clone());
        self.queue(ApiCommand::NearMissesFor(req));
        self.set_status("Finding near-misses…", StatusKind::Info);
    }

    // --- Message application ------------------------------------------------

    /// Apply a worker result to the model.
    pub fn apply_message(&mut self, msg: Message) {
        self.in_flight = self.in_flight.saturating_sub(1);
        match msg {
            Message::MappingsLoaded { mappings, total } => {
                self.mappings = mappings;
                self.mappings_total = total;
                self.clamp_selection();
                self.rebuild_detail();
                self.set_status(
                    format!("{} mappings loaded", self.mappings.len()),
                    StatusKind::Ok,
                );
            }
            Message::RequestsLoaded(resp) => {
                self.apply_requests(resp);
            }
            Message::ScenariosLoaded(scenarios) => {
                self.scenarios = scenarios;
                self.clamp_selection();
                self.rebuild_detail();
                self.set_status(
                    format!("{} scenarios loaded", self.scenarios.len()),
                    StatusKind::Ok,
                );
            }
            Message::HealthLoaded { online, detail } => {
                self.online = online;
                self.online_detail = detail;
            }
            Message::NearMissesLoaded(misses) => {
                let n = misses.len();
                self.near_misses = Some(misses);
                self.rebuild_detail();
                self.focus = Focus::Detail;
                self.set_status(format!("{n} near-miss(es)"), StatusKind::Ok);
            }
            Message::ActionSucceeded(text) => {
                self.set_status(text, StatusKind::Ok);
                // Reflect the change immediately.
                self.refresh_current();
                self.queue(ApiCommand::RefreshHealth);
            }
            Message::ApiError(text) => {
                self.online = false;
                self.set_status(text, StatusKind::Error);
            }
        }
    }

    fn apply_requests(&mut self, resp: RequestsResponse) {
        self.journal_disabled = resp.request_journal_disabled;
        self.requests = resp.requests;
        self.clamp_selection();
        self.near_misses = None;
        self.rebuild_detail();
        if self.journal_disabled {
            self.set_status("Request journal is disabled", StatusKind::Info);
        } else {
            self.set_status(
                format!("{} requests loaded", self.requests.len()),
                StatusKind::Ok,
            );
        }
    }

    // --- Status -------------------------------------------------------------

    pub fn set_status(&mut self, text: impl Into<String>, kind: StatusKind) {
        self.status = text.into();
        self.status_kind = kind;
    }

    /// Current filter input string for rendering the filter box.
    pub fn filter_display(&self) -> &str {
        self.filter_input.value()
    }

    /// Cursor position within the filter input, for rendering.
    pub fn filter_cursor(&self) -> usize {
        self.filter_input.visual_cursor()
    }
}

/// A small helper exposed for the tick loop's polling cadence.
pub const TICK: Duration = Duration::from_millis(100);
