//! Pause commands of the window and the tray: switch every active identity
//! off and back on, with the identifiers kept in a `PauseStore`.

use crate::blocking;
use crate::ipc::client::{Client, Request, DEFAULT_COMMAND_SOCKET};
use crate::pause;
use crate::tray;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn pause_store(app: &AppHandle) -> Result<pause::PauseStore, String> {
    app.path()
        .app_config_dir()
        .map(|dir| pause::PauseStore::new(&dir))
        .map_err(|e| e.to_string())
}

/// Serializes identity switches of a pause and of a login restart.
static SWITCHING: Mutex<()> = Mutex::new(());

/// Hold this while sending a group of `IdentityOnOff` commands.
pub fn lock_switching() -> MutexGuard<'static, ()> {
    SWITCHING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Switch every active identity off and remember them, or switch the
/// remembered ones back on. The store is written before the first identity
/// goes off, so a crash in between still allows a reconnect. Every identity
/// is tried; after a refused reconnect the store keeps only the refused
/// identities, so the next reconnect retries them. Tray and window always
/// get the real state, also after an error.
fn set_paused(app: &AppHandle, paused: bool) -> Result<(), String> {
    let _switching = lock_switching();
    let store = pause_store(app)?;
    let client = Client::new(DEFAULT_COMMAND_SOCKET);
    let status = client.status().map_err(|e| e.to_string())?;
    let switch = |on: bool| {
        move |identifier: &str| {
            client
                .send(&Request::IdentityOnOff {
                    identifier: identifier.into(),
                    on,
                })
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    };
    let failed = if paused {
        if store.is_paused() {
            return Ok(());
        }
        let ids = pause::active_ids(&status);
        store.save(&ids).map_err(|e| e.to_string())?;
        pause::switch_each(ids, switch(false))
    } else {
        let saved = store.load().map_err(|e| e.to_string())?.unwrap_or_default();
        let failed = pause::switch_each(pause::ids_to_restore(&saved, &status), switch(true));
        let left: Vec<String> = failed.iter().map(|(id, _)| id.clone()).collect();
        if left.is_empty() {
            store.clear()
        } else {
            store.save(&left)
        }
        .map_err(|e| e.to_string())?;
        failed
    };
    let now_paused = store.is_paused();
    tray::show_paused(app, now_paused);
    let _ = app.emit("pause-changed", now_paused);
    match failed.as_slice() {
        [] => Ok(()),
        [(id, e), ..] => Err(format!(
            "{} of the identities did not switch, first {id}: {e}",
            failed.len()
        )),
    }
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
