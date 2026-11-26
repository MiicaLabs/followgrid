//! Thin Tauri shell: windows, tray and forwarding to the resident daemon.

mod commands;
mod state;
mod tray;
mod windows;

#[cfg(test)]
mod config_tests;

use std::error::Error;
use std::sync::mpsc::Receiver;

use followgrid_daemon::{Daemon, DaemonConfig};
use followgrid_os::AppPaths;
use followgrid_protocol::Event;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

use crate::state::AppState;

/// Channel the webviews listen on. A plain string, not a URL scheme.
const EVENT_CHANNEL: &str = "followgrid-event";

pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::dispatch])
        .on_window_event(windows::on_window_event)
        .setup(setup)
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(on_run_event),
        Err(error) => {
            eprintln!("failed to start Followgrid: {error}");
            std::process::exit(1);
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start(DaemonConfig::new(AppPaths::from_env()?))?;
    forward_events(app.handle().clone(), daemon.handle().subscribe())?;
    app.manage(AppState::new(daemon));
    tray::create(app.handle())?;
    Ok(())
}

/// Relays daemon events to every window until the daemon drops its sender.
fn forward_events(app: AppHandle, events: Receiver<Event>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("followgrid-events".into())
        .spawn(move || {
            for event in events {
                if let Err(error) = app.emit(EVENT_CHANNEL, &event) {
                    eprintln!("event forwarding failed: {error}");
                }
            }
        })
        .map(drop)
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // `code` is `None` when the last window closed; only an explicit exit stops the daemon.
        RunEvent::ExitRequested { code, api, .. } if code.is_none() => api.prevent_exit(),
        RunEvent::Exit => shutdown_daemon(app),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => {
            if let Err(error) = windows::show_main(app) {
                eprintln!("cannot open the main window: {error}");
            }
        }
        _ => {}
    }
}

fn shutdown_daemon(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>()
        && let Err(error) = state.shutdown()
    {
        eprintln!("daemon shutdown failed: {error}");
    }
}
