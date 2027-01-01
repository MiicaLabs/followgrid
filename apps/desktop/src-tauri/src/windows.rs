use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent,
};

pub const POPOVER: &str = "popover";
pub const MAIN: &str = "main";

const POPOVER_GAP: f64 = 8.0;
/// The popover holds a few short lines; a taller request is a mistake.
const POPOVER_MAX_HEIGHT: f64 = 600.0;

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

/// Makes the popover `height` logical pixels tall without moving the edge beside the tray icon.
pub fn fit_popover(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    let height = (height.clamp(1.0, POPOVER_MAX_HEIGHT) * window.scale_factor()?).round();
    let size = window.outer_size()?;
    let at = window.outer_position()?.cast::<f64>();
    let y = window.current_monitor()?.map_or(at.y, |monitor| {
        let middle = f64::from(monitor.position().y) + f64::from(monitor.size().height) / 2.0;
        fitted_top(at.y, f64::from(size.height), height, middle)
    });
    window.set_size(PhysicalSize::new(f64::from(size.width), height))?;
    // AppKit resizes from the bottom left corner: the place is set again in the same turn of
    // the run loop, so the in-between frame is never drawn.
    window.set_position(PhysicalPosition::new(at.x, y))
}

/// A popover under a top menu bar keeps its top; one above a bottom taskbar keeps its bottom.
fn fitted_top(top: f64, height: f64, new_height: f64, screen_middle: f64) -> f64 {
    if top < screen_middle {
        top
    } else {
        top + height - new_height
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resized_popover_keeps_the_edge_beside_its_icon() {
        // Under the menu bar: the top stays.
        assert!((fitted_top(33.0, 200.0, 260.0, 500.0) - 33.0).abs() < f64::EPSILON);
        // Above a bottom taskbar: the bottom stays.
        assert!((fitted_top(760.0, 200.0, 260.0, 500.0) - 700.0).abs() < f64::EPSILON);
        assert!((fitted_top(700.0, 260.0, 200.0, 500.0) - 760.0).abs() < f64::EPSILON);
    }
}
