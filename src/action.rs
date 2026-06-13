//! The two message types that flow between the UI loop and the api worker.
//!
//! - [`ApiCommand`] — UI → worker: a unit of network work to perform.
//! - [`Message`] — worker → UI: the result of that work.

use crate::api::models::{Mapping, RequestsResponse, Scenario};
use serde_json::Value;

/// A network operation requested by the UI, performed by the async worker.
#[derive(Debug, Clone)]
pub enum ApiCommand {
    RefreshMappings,
    RefreshRequests,
    RefreshScenarios,
    RefreshHealth,

    DeleteMapping(String),
    DeleteAllMappings,
    ResetMappings,

    DeleteRequest(String),
    ClearJournal,
    /// Fetch near-misses for a specific logged request payload.
    NearMissesFor(Value),

    ResetScenarios,
    GlobalReset,
}

/// A result delivered from the worker back to the UI loop.
#[derive(Debug)]
pub enum Message {
    MappingsLoaded {
        mappings: Vec<Mapping>,
        total: usize,
    },
    RequestsLoaded(RequestsResponse),
    ScenariosLoaded(Vec<Scenario>),
    HealthLoaded {
        online: bool,
        detail: String,
    },
    /// Near-misses (raw JSON values) for the request the user inspected.
    NearMissesLoaded(Vec<Value>),
    /// A mutating action completed; carries a human-readable confirmation.
    ActionSucceeded(String),
    /// Any operation failed; carries a short, status-bar-ready message.
    ApiError(String),
}
