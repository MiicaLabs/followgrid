//! Thin Tauri shell: windows, tray and forwarding to the resident daemon.

mod audio_scheme;
mod commands;
mod events;
mod export_folder;
mod general;
mod pending;
mod play_link;
mod shortcut;
mod state;
mod tray;
mod windows;

#[cfg(test)]
mod config_tests;

use std::error::Error;
use std::path::Path;

use followgrid_daemon::{Daemon, DaemonConfig};
use followgrid_os::{AppPaths, InstanceLock, LockError};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_deep_link::DeepLinkExt;

use crate::pending::Destination;
use crate::state::AppState;

pub fn run() {
    let paths = match AppPaths::from_env() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("failed to start Followgrid: {error}");
            std::process::exit(1);
        }
    };
    // A second instance must never open the same data directory as another writer.
    let lock = match acquire_instance(paths.root()) {
        Ok(lock) => lock,
        Err(LockError::AlreadyRunning) => {
            eprintln!(
                "Followgrid is already running; the existing instance keeps the data directory."
            );
            return;
        }
        Err(error) => {
            eprintln!("failed to start Followgrid: {error}");
            std::process::exit(1);
        }
    };
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(shortcut::plugin())
        .register_asynchronous_uri_scheme_protocol(audio_scheme::SCHEME, serve_audio)
        .invoke_handler(tauri::generate_handler![
            commands::dispatch,
            commands::take_play_link,
            commands::export_file,
            commands::export_preview,
            commands::export_destinations,
            commands::export_reveal,
            commands::popover_open,
            commands::popover_fit,
            commands::tray_menu,
            general::general_get,
            general::login_set,
            general::notify_ready_set,
            shortcut::shortcut_get,
            shortcut::shortcut_set
        ])
        .on_window_event(windows::on_window_event)
        .setup(move |app| setup(app, paths, lock))
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(on_run_event),
        Err(error) => {
            eprintln!("failed to start Followgrid: {error}");
            std::process::exit(1);
        }
    }
}

/// Takes the data directory's instance lock, creating the directory owner-only first
/// since it will hold recordings and transcripts.
fn acquire_instance(root: &Path) -> Result<InstanceLock, LockError> {
    followgrid_os::paths::create_private_dir(root)?;
    InstanceLock::acquire(root)
}

/// Serves the player's range requests on a thread of its own: reading a chunk must not block
/// the window thread.
fn serve_audio(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let window = context.webview_label().to_owned();
    let Some(handle) = context
        .app_handle()
        .try_state::<AppState>()
        .map(|state| state.handle())
    else {
        return responder.respond(
            tauri::http::Response::builder()
                .status(503)
                .body(Vec::new())
                .unwrap_or_default(),
        );
    };
    std::thread::spawn(move || {
        let response =
            audio_scheme::respond(&window, &request, |id| match handle.meeting_audio(id) {
                Ok(found) => Ok(found.map(|a| Box::new(a) as Box<dyn audio_scheme::Track>)),
                Err(followgrid_daemon::DaemonError::Domain(_)) => Err(audio_scheme::Lookup::BadId),
                Err(_) => Err(audio_scheme::Lookup::Failed),
            });
        responder.respond(response);
    });
}

fn setup(app: &mut tauri::App, paths: AppPaths, lock: InstanceLock) -> Result<(), Box<dyn Error>> {
    let mut config = DaemonConfig::new(paths);
    // `run` already holds the instance lock for the whole process; taking it twice would fail.
    config.instance_lock = false;
    app.manage(general::ReadyText::default());
    let daemon = Daemon::start(config)?;
    events::forward(app.handle().clone(), daemon.handle().subscribe())?;
    app.manage(AppState::new(daemon, lock));
    tray::create(app.handle())?;
    shortcut::register_saved(app.handle());
    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        let urls = event.urls();
        receive_links(&handle, urls.iter().map(|url| url.as_str()));
    });
    // A link that launched the app arrives before the listener above exists.
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        receive_links(app.handle(), urls.iter().map(|url| url.as_str()));
    }
    Ok(())
}

/// Event telling the main window that a destination is waiting to be taken.
pub const PLAY_EVENT: &str = "followgrid-play";

/// Opens the main window on the last valid play link among `urls`. Links that are not exactly
/// a play link are dropped without a trace of their content.
fn receive_links<'a>(app: &AppHandle, urls: impl Iterator<Item = &'a str>) {
    let Some(link) = urls.filter_map(play_link::parse).last() else {
        return;
    };
    if let Err(error) = open_main(app, Some(Destination::Play(link))) {
        eprintln!("cannot open a play link: {error}");
    }
}

/// Shows the main window, leaving `to` for it to take when one is given.
pub fn open_main(app: &AppHandle, to: Option<Destination>) -> tauri::Result<()> {
    let waiting = to.is_some();
    if let Some((state, to)) = app.try_state::<AppState>().zip(to) {
        state.pending.set(to);
    }
    let handle = app.clone();
    // Windows are created on the main thread.
    app.run_on_main_thread(move || {
        if let Err(error) = windows::show_main(&handle) {
            eprintln!("cannot open the main window: {error}");
        }
        if waiting && let Err(error) = handle.emit_to(windows::MAIN, PLAY_EVENT, ()) {
            eprintln!("cannot tell the main window where to go: {error}");
        }
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_on_the_same_directory_is_refused() {
        let root =
            std::env::temp_dir().join(format!("followgrid-desktop-lock-{}", std::process::id()));
        let first = acquire_instance(&root).unwrap();
        assert!(matches!(
            acquire_instance(&root),
            Err(LockError::AlreadyRunning)
        ));
        drop(first);
        assert!(acquire_instance(&root).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
