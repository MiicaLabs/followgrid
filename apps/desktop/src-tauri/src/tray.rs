use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

use crate::windows;

const ID: &str = "followgrid";
const OPEN: &str = "open";
const TOGGLE_POPOVER: &str = "toggle_popover";
const QUIT: &str = "quit";

fn menu(app: &AppHandle, [open, panel, quit]: [&str; 3]) -> tauri::Result<Menu<Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, open, true, None::<&str>)?,
            &MenuItem::with_id(app, TOGGLE_POPOVER, panel, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, quit, true, None::<&str>)?,
        ],
    )
}

/// Rewrites the menu with the labels of the language the app shows.
pub fn relabel(app: &AppHandle, labels: [&str; 3]) -> tauri::Result<()> {
    match app.tray_by_id(ID) {
        Some(tray) => tray.set_menu(Some(menu(app, labels)?)),
        None => Ok(()),
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    // English until the popover, loaded at launch, sends the app's language.
    let menu = menu(app, ["Open Followgrid", "Show panel", "Quit Followgrid"])?;

    let mut builder = TrayIconBuilder::with_id(ID)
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
