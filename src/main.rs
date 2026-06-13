//! wiremock-tui — a terminal UI for inspecting a running WireMock instance.

use anyhow::Context;
use clap::Parser;
use crossterm::event::{Event, EventStream, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::{self, Stdout};
use tokio::sync::mpsc;
use tracing_subscriber::EnvFilter;
use wiremock_tui::action::{ApiCommand, Message};
use wiremock_tui::api::{worker, ApiClient};
use wiremock_tui::app::{App, TICK};
use wiremock_tui::cli::Cli;
use wiremock_tui::config::{self, Config};
use wiremock_tui::ui;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let config = Config::resolve(&cli).context("resolving configuration")?;

    // Logging goes to a file — a TUI must never write to stdout/stderr.
    let _log_guard = init_logging(&config);
    tracing::info!(url = %config.url, "starting wiremock-tui");

    let client = ApiClient::new(&config).context("building HTTP client")?;

    // Channels between the UI loop and the async worker.
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<ApiCommand>();
    let (msg_tx, msg_rx) = mpsc::unbounded_channel::<Message>();
    tokio::spawn(worker::run(client, cmd_rx, msg_tx));

    // Terminal setup with a panic hook that restores the screen first.
    install_panic_hook();
    let mut terminal = setup_terminal().context("setting up terminal")?;

    let app = App::new(config);
    let result = run(&mut terminal, app, cmd_tx, msg_rx).await;

    restore_terminal();
    result
}

/// The main event loop: draw, dispatch queued commands, await input/messages.
async fn run(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    mut app: App,
    cmd_tx: mpsc::UnboundedSender<ApiCommand>,
    mut msg_rx: mpsc::UnboundedReceiver<Message>,
) -> anyhow::Result<()> {
    let theme = ui::theme::Theme::default();
    let mut events = EventStream::new();
    let mut tick = tokio::time::interval(TICK);

    loop {
        // Ship any commands the model has queued for the worker.
        for cmd in app.take_outbox() {
            // If the worker is gone the channel is closed; surface and bail.
            if cmd_tx.send(cmd).is_err() {
                anyhow::bail!("api worker stopped unexpectedly");
            }
        }

        if app.should_quit {
            break;
        }

        terminal.draw(|f| ui::render(f, &app, &theme))?;

        tokio::select! {
            maybe_event = events.next() => {
                match maybe_event {
                    Some(Ok(Event::Key(key))) => {
                        // Ignore key-release events (Windows/kitty send them).
                        if key.kind != KeyEventKind::Release {
                            app.on_key(key);
                        }
                    }
                    Some(Ok(_)) => {} // resize/mouse/paste — redraw on next loop
                    Some(Err(e)) => {
                        tracing::warn!(error = %e, "terminal event error");
                    }
                    None => break, // input stream ended
                }
            }
            msg = msg_rx.recv() => {
                match msg {
                    Some(msg) => app.apply_message(msg),
                    None => break, // worker channel closed
                }
            }
            _ = tick.tick() => {
                app.maybe_poll();
            }
        }
    }

    Ok(())
}

/// Initialise file-based logging; returns the appender guard to keep alive.
fn init_logging(config: &Config) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let path = config.log_file.clone().or_else(config::default_log_path)?;

    let dir = path.parent()?.to_path_buf();
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
    let file_name = path.file_name()?.to_owned();

    let appender = tracing_appender::rolling::never(&dir, file_name);
    let (non_blocking, guard) = tracing_appender::non_blocking(appender);

    let filter =
        EnvFilter::try_from_env("WIREMOCK_TUI_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();
    Some(guard)
}

/// Enter the alternate screen in raw mode.
fn setup_terminal() -> anyhow::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

/// Best-effort restoration of the terminal to a sane state.
fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
}

/// Ensure a panic leaves the terminal usable before printing the message.
fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default(info);
    }));
}
