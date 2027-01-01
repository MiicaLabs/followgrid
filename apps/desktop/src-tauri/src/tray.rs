use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::windows;

const OPEN: &str = "open";
const TOGGLE_POPOVER: &str = "toggle_popover";
const QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Open Followgrid", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, TOGGLE_POPOVER, "Toggle popover", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &quit])?;

    let mut builder = TrayIconBuilder::with_id("followgrid")
        .tooltip("Followgrid")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let result = match event.id.as_ref() {
                OPEN => windows::show_main(app),
                TOGGLE_POPOVER => windows::toggle_popover(app, None),
                QUIT => {
                    app.exit(0);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                eprintln!("tray action failed: {error}");
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
                && let Err(error) = windows::toggle_popover(tray.app_handle(), Some(position))
            {
                eprintln!("popover toggle failed: {error}");
            }
        });
    // The menu bar takes a monochrome template glyph that macOS tints for light and dark bars.
    if cfg!(target_os = "macos") {
        builder = builder
            .icon(tauri::include_image!("icons/tray.png"))
            .icon_as_template(true);
    } else if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
