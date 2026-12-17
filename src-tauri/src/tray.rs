//! Panel icon that keeps the app running after its window closes.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, Wry};

const OPEN_ID: &str = "open";
const PAUSE_ID: &str = "pause";
const QUIT_ID: &str = "quit";

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Open,
    TogglePause,
    Quit,
}

/// Map a tray menu item id to its action.
fn action_for(id: &str) -> Option<Action> {
    match id {
        OPEN_ID => Some(Action::Open),
        PAUSE_ID => Some(Action::TogglePause),
        QUIT_ID => Some(Action::Quit),
        _ => None,
    }
}

/// Show, unminimize and focus the main window.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Menu item that disconnects or reconnects all identities.
struct PauseItem(MenuItem<Wry>);

fn pause_label(paused: bool) -> &'static str {
    if paused {
        "Start Tunnel"
    } else {
        "Stop Tunnel"
    }
}

/// Update the pause item after a pause starts or ends.
pub fn show_paused(app: &AppHandle, paused: bool) {
    if let Some(item) = app.try_state::<PauseItem>() {
        let _ = item.0.set_text(pause_label(paused));
    }
}

/// Add the panel icon with the items Open, Stop Tunnel and Quit.
pub fn install(app: &AppHandle, paused: bool) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN_ID, "Open Ziti Desktop", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, PAUSE_ID, pause_label(paused), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &quit])?;
    app.manage(PauseItem(pause));
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Ziti Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match action_for(event.id().as_ref()) {
            Some(Action::Open) => show_main(app),
            Some(Action::TogglePause) => {
                let app = app.clone();
                std::thread::spawn(move || crate::pause_control::toggle_pause(&app));
            }
            Some(Action::Quit) => app.exit(0),
            None => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(action_for("open"), Some(Action::Open));
        assert_eq!(action_for("pause"), Some(Action::TogglePause));
        assert_eq!(action_for("quit"), Some(Action::Quit));
        assert_eq!(action_for("other"), None);
    }
}
