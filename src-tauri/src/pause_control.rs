//! Pause commands of the window and the tray: switch every active identity
//! off and back on, with the identifiers kept in a `PauseStore`.

use crate::blocking;
use crate::ipc::client::{Client, Request, DEFAULT_COMMAND_SOCKET};
use crate::pause;
use crate::tray;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn pause_store(app: &AppHandle) -> Result<pause::PauseStore, String> {
    app.path()
        .app_config_dir()
        .map(|dir| pause::PauseStore::new(&dir))
        .map_err(|e| e.to_string())
}

/// Switch every active identity off and remember them, or switch the
/// remembered ones back on. The store is written before the first identity
/// goes off, so a crash in between still allows a reconnect.
fn set_paused(app: &AppHandle, paused: bool) -> Result<(), String> {
    let store = pause_store(app)?;
    let client = Client::new(DEFAULT_COMMAND_SOCKET);
    let status = client.status().map_err(|e| e.to_string())?;
    if paused {
        if store.is_paused() {
            return Ok(());
        }
        let ids = pause::active_ids(&status);
        store.save(&ids).map_err(|e| e.to_string())?;
        switch_all(&client, ids, false)?;
    } else {
        let saved = store.load().map_err(|e| e.to_string())?.unwrap_or_default();
        switch_all(&client, pause::ids_to_restore(&saved, &status), true)?;
        store.clear().map_err(|e| e.to_string())?;
    }
    tray::show_paused(app, paused);
    let _ = app.emit("pause-changed", paused);
    Ok(())
}

/// Toggle the pause from the tray menu; errors go to a notification.
pub fn toggle_pause(app: &AppHandle) {
    let paused = pause_store(app).map(|s| s.is_paused()).unwrap_or(false);
    if let Err(e) = set_paused(app, !paused) {
        let _ = app
            .notification()
            .builder()
            .title("Ziti Desktop")
            .body(format!("Could not change the connection: {e}"))
            .show();
    }
}

/// Tell whether a pause is active.
#[tauri::command]
pub fn pause_state(app: AppHandle) -> Result<bool, String> {
    pause_store(&app).map(|s| s.is_paused())
}

/// Disconnect all active identities.
#[tauri::command]
pub async fn disconnect_all(app: AppHandle) -> Result<(), String> {
    blocking(move || set_paused(&app, true)).await
}

/// Reconnect the identities that the pause switched off.
#[tauri::command]
pub async fn reconnect_all(app: AppHandle) -> Result<(), String> {
    blocking(move || set_paused(&app, false)).await
}

/// Switch each listed identity on or off; stops at the first refusal.
fn switch_all(client: &Client, ids: Vec<String>, on: bool) -> Result<(), String> {
    for identifier in ids {
        client
            .send(&Request::IdentityOnOff { identifier, on })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
