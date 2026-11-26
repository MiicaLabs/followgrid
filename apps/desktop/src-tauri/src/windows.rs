use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};

pub const POPOVER: &str = "popover";
pub const MAIN: &str = "main";

const POPOVER_GAP: f64 = 8.0;

/// Shows the main window, creating it from `tauri.conf.json` when it was closed.
/// It is destroyed on close so an idle app does not keep a second webview alive.
pub fn show_main(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    WebviewWindowBuilder::from_config(app, config)?
        .visible(true)
        .build()?;
    Ok(())
}

/// Hides the popover when visible, otherwise shows it, next to `anchor` if given.
pub fn toggle_popover(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(POPOVER) else {
        return Ok(());
    };
    if window.is_visible()? {
        return window.hide();
    }
    if let Some(anchor) = anchor {
        place_near(&window, anchor)?;
    }
    window.show()?;
    window.set_focus()
}

fn place_near(window: &WebviewWindow, anchor: PhysicalPosition<f64>) -> tauri::Result<()> {
    let size = window.outer_size()?;
    let (width, height) = (f64::from(size.width), f64::from(size.height));
    let mut x = anchor.x - width / 2.0;
    let mut below = true;
    if let Some(monitor) = window.monitor_from_point(anchor.x, anchor.y)? {
        let left = f64::from(monitor.position().x);
        let top = f64::from(monitor.position().y);
        let (screen_w, screen_h) = (
            f64::from(monitor.size().width),
            f64::from(monitor.size().height),
        );
        x = x.clamp(left, (left + screen_w - width).max(left));
        below = anchor.y < top + screen_h / 2.0;
    }
    let y = if below {
        anchor.y + POPOVER_GAP
    } else {
        anchor.y - height - POPOVER_GAP
    };
    window.set_position(PhysicalPosition::new(x, y))
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != POPOVER {
        return;
    }
    match event {
        // The popover stays resident; closing only hides it.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = window.hide();
        }
        WindowEvent::Focused(false) => {
            let _ = window.hide();
        }
        _ => {}
    }
}
