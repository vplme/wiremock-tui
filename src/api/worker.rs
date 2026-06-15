//! The async worker task.
//!
//! Owns the single [`ApiClient`], receives [`ApiCommand`]s over an mpsc channel,
//! performs the network call, and sends a [`Message`] back to the UI loop. The
//! UI loop never blocks on I/O.

use crate::action::{ApiCommand, Message};
use crate::api::ApiClient;
use crate::error::AppError;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// Run the worker until the command channel closes.
pub async fn run(
    client: ApiClient,
    mut commands: UnboundedReceiver<ApiCommand>,
    tx: UnboundedSender<Message>,
) {
    while let Some(cmd) = commands.recv().await {
        // Each command spawns its own task so a slow request can't block the
        // queue; the client is cheap to clone (it's an `Arc` inside reqwest).
        let client = client.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let msg = handle(&client, cmd).await;
            // If the UI has gone away the send fails; nothing to do.
            let _ = tx.send(msg);
        });
    }
}

/// Execute one command and translate the result into a UI [`Message`].
async fn handle(client: &ApiClient, cmd: ApiCommand) -> Message {
    match cmd {
        ApiCommand::RefreshMappings => match client.list_mappings().await {
            Ok(resp) => Message::MappingsLoaded {
                mappings: resp.mappings,
                total: resp.meta.total,
            },
            Err(e) => err(e),
        },
        ApiCommand::RefreshRequests => match client.list_requests().await {
            Ok(resp) => Message::RequestsLoaded(resp),
            Err(e) => err(e),
        },
        ApiCommand::RefreshScenarios => match client.list_scenarios().await {
            Ok(resp) => Message::ScenariosLoaded(resp.scenarios),
            Err(e) => err(e),
        },
        ApiCommand::RefreshHealth => {
            let h = client.health().await;
            Message::HealthLoaded {
                online: h.online,
                detail: h.detail,
            }
        }
        ApiCommand::NearMissesFor(req) => match client.near_misses_for(&req).await {
            Ok(resp) => Message::NearMissesLoaded(resp.near_misses),
            Err(e) => err(e),
        },

        ApiCommand::DeleteMapping(id) => {
            action(client.delete_mapping(&id).await, "Mapping deleted")
        }
        ApiCommand::DeleteAllMappings => {
            action(client.delete_all_mappings().await, "All mappings deleted")
        }
        ApiCommand::ResetMappings => {
            action(client.reset_mappings().await, "Mappings reset to defaults")
        }
        ApiCommand::DeleteRequest(id) => {
            action(client.delete_request(&id).await, "Request deleted")
        }
        ApiCommand::ClearJournal => action(client.clear_journal().await, "Journal cleared"),
        ApiCommand::ResetScenarios => action(client.reset_scenarios().await, "Scenarios reset"),
        ApiCommand::GlobalReset => action(
            client.global_reset().await,
            "Reset all (mappings + journal)",
        ),
    }
}

/// Map a unit-returning action result into a success/error message.
fn action(result: Result<(), AppError>, success: &str) -> Message {
    match result {
        Ok(()) => Message::ActionSucceeded(success.to_string()),
        Err(e) => err(e),
    }
}

fn err(e: AppError) -> Message {
    Message::ApiError(e.short())
}
