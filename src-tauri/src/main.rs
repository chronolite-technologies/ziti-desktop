#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod atomic_file;
mod browser;
mod daemon;
mod event_loop;
mod identities;
mod ipc;
mod login;
mod login_clock;
mod login_gate;
mod mfa;
mod pause;
mod pause_control;
mod power;
mod services;
mod settings;
mod start_refresh;
mod theme;
mod tray;
mod view;

use event_loop::{EVENT_LOG, NOTICE_PREFS};
use ipc::client::{Client, Request, DEFAULT_COMMAND_SOCKET};
use ipc::expiry::EXPIRY_CACHE;
use ipc::model::{is_authenticated, IdentityInfo, TunnelStatus};
use settings::{Settings, SettingsStore};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use view::StatusView;

/// Run blocking work on the blocking thread pool and map a join error to text.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// Read a fresh daemon status with a new client.
fn fresh_status(client: &Client) -> Result<TunnelStatus, String> {
    client.status().map_err(|e| e.to_string())
}

/// Open a checked URL in the default browser.
fn open_url(app: &AppHandle, url: &url::Url) -> Result<(), String> {
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Login end per active identity without a pending login, from the refresh
/// token expiry in `ZitiDump` (the access token expiry when there is no
/// refresh token). Identities without a value are left out.
fn exact_login_ends(
    client: &Client,
    status: &TunnelStatus,
    infos: &[IdentityInfo],
    now: u64,
) -> HashMap<String, u64> {
    let logged_in: Vec<&str> = status
        .identities
        .iter()
        // the daemon clears ExtAuthProviders after a login, so every active
        // identity without a pending login is asked; cert-only identities
        // give an empty value, which the cache keeps as well
        .filter(|i| i.active && !i.needs_ext_auth && is_authenticated(infos, &i.identifier))
        .map(|i| i.identifier.as_str())
        .collect();
    EXPIRY_CACHE.retain(&logged_in);
    logged_in
        .into_iter()
        .filter_map(|id| {
            let value = EXPIRY_CACHE.get(id, Instant::now(), now, || {
                client.login_expiry(id).ok().map(Option::unwrap_or_default)
            })?;
            Some((id.to_owned(), value.refresh.or(value.access)?))
        })
        .collect()
}

/// Read the daemon status and return the view model for the window.
#[tauri::command]
async fn tunnel_status() -> Result<StatusView, String> {
    blocking(|| {
        let client = Client::new(DEFAULT_COMMAND_SOCKET);
        let status = fresh_status(&client)?;
        // Older daemons reject or lack ListIdentities; the view then shows no login state.
        let infos = client.list_identities().unwrap_or_default();
        let now = login_clock::unix_now();
        let ends = login_clock::LOGIN_CLOCK.observe(&status, now);
        let exact = exact_login_ends(&client, &status, &infos, now);
        Ok(StatusView::build(&status, &infos, &ends, &exact))
    })
    .await
}

/// Start the external login of one identity and open the provider page in
/// a new window of the default browser. The window arguments must match an active identity
/// with an expired or running external login in a fresh status; the URL
/// comes from the daemon and is checked first.
#[tauri::command]
async fn external_login(
    app: AppHandle,
    identifier: String,
    provider: Option<String>,
) -> Result<(), String> {
    let id = identifier.clone();
    let result = start_external_login(app, identifier, provider).await;
    if result.is_err() {
        // No browser page waits for this identity, so others may log in.
        login_gate::LOGIN_GATE.release(&id);
    }
    result
}

async fn start_external_login(
    app: AppHandle,
    identifier: String,
    provider: Option<String>,
) -> Result<(), String> {
    let raw = blocking(move || {
        let client = Client::new(DEFAULT_COMMAND_SOCKET);
        let infos = client.list_identities().unwrap_or_default();
        let refreshable = is_authenticated(&infos, &identifier)
            && matches!(client.login_expiry(&identifier), Ok(Some(_)));
        login::check_login_request(
            &fresh_status(&client)?,
            &identifier,
            provider.as_deref(),
            refreshable,
        )?;
        login_gate::LOGIN_GATE.start(&identifier, Instant::now(), |other| {
            !is_authenticated(&infos, other)
        })?;
        if refreshable {
            return client
                .external_auth(&identifier, provider.as_deref())
                .map_err(|e| e.to_string());
        }
        restart_login(&client, &identifier, provider.as_deref())
    })
    .await?;
    let url = login::checked_login_url(&raw)?;
    if browser::open_in_new_window(url.as_str()) {
        return Ok(());
    }
    open_url(&app, &url)
}

/// Longest wait for the daemon to answer after the app started.
const START_WAIT: Duration = Duration::from_secs(60);
/// Pause after the first daemon answer, so identities can finish loading.
const START_SETTLE: Duration = Duration::from_secs(5);
/// Poll interval while the app waits for the daemon or a login.
const START_POLL: Duration = Duration::from_secs(2);

/// Start the external login of every identity that has one, once after the
/// app started; each login waits for the previous one to finish or for
/// `OPEN_LOGIN_WINDOW` to pass.
fn refresh_on_start(app: &AppHandle) {
    let client = Client::new(DEFAULT_COMMAND_SOCKET);
    let deadline = Instant::now() + START_WAIT;
    while fresh_status(&client).is_err() {
        if Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(START_POLL);
    }
    std::thread::sleep(START_SETTLE);
    let Ok(status) = fresh_status(&client) else {
        return;
    };
    let infos = client.list_identities().unwrap_or_default();
    let logins = start_refresh::identities_to_refresh(&status, &infos, |id| {
        matches!(client.login_expiry(id), Ok(Some(_)))
    });
    for login in logins {
        let before = current_login(&client, &login.identifier);
        let started = tauri::async_runtime::block_on(external_login(
            app.clone(),
            login.identifier.clone(),
            login.provider,
        ));
        if started.is_ok() {
            wait_for_login(&client, &login.identifier, before);
        }
    }
}

/// Token expiry of an authenticated identity, None for any other identity.
fn current_login(client: &Client, identifier: &str) -> Option<ipc::expiry::LoginExpiry> {
    let infos = client.list_identities().unwrap_or_default();
    if !is_authenticated(&infos, identifier) {
        return None;
    }
    client.login_expiry(identifier).ok().flatten()
}

/// Wait until `identifier` is authenticated with tokens other than `before`,
/// at most `OPEN_LOGIN_WINDOW`.
fn wait_for_login(client: &Client, identifier: &str, before: Option<ipc::expiry::LoginExpiry>) {
    let deadline = Instant::now() + login_gate::OPEN_LOGIN_WINDOW;
    while Instant::now() < deadline {
        std::thread::sleep(START_POLL);
        let now = current_login(client, identifier);
        if now.is_some() && now != before {
            EXPIRY_CACHE.retain(&[]);
            return;
        }
    }
}

/// Longest wait for a restarted identity to offer its login again.
const RESTART_WAIT: Duration = Duration::from_secs(15);

/// Switch an identity off and on, then start its external login. The tunnel
/// opens the login at the controller when the identity starts, and the
/// controller drops that open login after a while. A browser login that ends
/// after this point fails with `Unauthorized`. The restart opens a new login
/// at the controller right before the browser opens.
fn restart_login(
    client: &Client,
    identifier: &str,
    provider: Option<&str>,
) -> Result<String, String> {
    restart_identity(client, identifier)?;
    login::retry_until(
        Instant::now() + RESTART_WAIT,
        Duration::from_millis(500),
        || {
            let status = fresh_status(client)?;
            let waiting = status
                .identities
                .iter()
                .any(|i| i.identifier == identifier && i.active && i.needs_ext_auth);
            if !waiting {
                return Ok(None);
            }
            client
                .external_auth(identifier, provider)
                .map(Some)
                .map_err(|e| e.to_string())
        },
    )
}

/// Longest time to retry switching a restarted identity back on.
const SWITCH_ON_WAIT: Duration = Duration::from_secs(3);

/// Switch an identity off and back on. The switch lock keeps a pause from
/// running between the two commands, so the `on` cannot undo a pause. A
/// refused `on` is retried, because a failed restart must not leave the
/// identity off.
fn restart_identity(client: &Client, identifier: &str) -> Result<(), String> {
    let switch = |on| {
        client
            .send(&Request::IdentityOnOff {
                identifier: identifier.into(),
                on,
            })
            .map_err(|e| e.to_string())
    };
    let _switching = pause_control::lock_switching();
    switch(false)?;
    login::retry_until(
        Instant::now() + SWITCH_ON_WAIT,
        Duration::from_millis(500),
        || switch(true).map(|_| Some(())),
    )
    .map_err(|e| format!("could not switch the identity back on: {e}"))
}

/// Start the TOTP enrollment of one identity. The reply carries the TOTP
/// seed as QR code and text; it goes to the window only and is never logged.
#[tauri::command]
async fn mfa_enroll(identifier: String) -> Result<mfa::EnrollmentView, String> {
    blocking(move || {
        let client = Client::new(DEFAULT_COMMAND_SOCKET);
        mfa::check_mfa_request(&fresh_status(&client)?, &identifier, mfa::MfaStep::Enroll)?;
        let data = client
            .send(&Request::EnableMfa { identifier })
            .map_err(|e| e.to_string())?;
        mfa::enrollment_view(&data)
    })
    .await
}

/// Confirm the TOTP enrollment (`MfaStep::Verify`) or send a code for a
/// login or a posture check (`MfaStep::Submit`).
#[tauri::command]
async fn mfa_code(identifier: String, code: String, verify: bool) -> Result<(), String> {
    blocking(move || {
        let code = mfa::checked_code(&code)?;
        let client = Client::new(DEFAULT_COMMAND_SOCKET);
        let step = if verify {
            mfa::MfaStep::Verify
        } else {
            mfa::MfaStep::Submit
        };
        mfa::check_mfa_request(&fresh_status(&client)?, &identifier, step)?;
        let request = if verify {
            Request::VerifyMfa { identifier, code }
        } else {
            Request::SubmitMfa { identifier, code }
        };
        client.send(&request).map(drop).map_err(|e| e.to_string())
    })
    .await
}

/// Open the web address of one service in the default browser. The URL is
/// built from a fresh status, never taken from the window.
#[tauri::command]
async fn open_service(
    app: AppHandle,
    identifier: String,
    service: String,
    address: String,
) -> Result<(), String> {
    let url = blocking(move || {
        let status = fresh_status(&Client::new(DEFAULT_COMMAND_SOCKET))?;
        services::link_in_status(&status, &identifier, &service, &address)
    })
    .await?;
    open_url(&app, &url)
}

/// Send one identity command on a blocking thread and map every error to text.
async fn run_identity_command(
    check: impl FnOnce(&Client) -> Result<Request, String> + Send + 'static,
) -> Result<(), String> {
    blocking(move || {
        let client = Client::new(DEFAULT_COMMAND_SOCKET);
        let request = check(&client)?;
        client.send(&request).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
}

/// Switch one identity on or off. The identifier must be in a fresh status.
#[tauri::command]
async fn set_identity_enabled(identifier: String, on: bool) -> Result<(), String> {
    run_identity_command(move |client| {
        identities::check_known(&fresh_status(client)?, &identifier)?;
        Ok(Request::IdentityOnOff { identifier, on })
    })
    .await
}

/// Remove one identity from the daemon. The identifier must be in a fresh status.
#[tauri::command]
async fn remove_identity(identifier: String) -> Result<(), String> {
    run_identity_command(move |client| {
        identities::check_known(&fresh_status(client)?, &identifier)?;
        Ok(Request::RemoveIdentity { identifier })
    })
    .await
}

/// Enroll a new identity from the content of a token file.
#[tauri::command]
async fn add_identity(name: String, jwt: String) -> Result<(), String> {
    identities::check_file_name(&name)?;
    let jwt = identities::checked_jwt(&jwt)?;
    run_identity_command(move |_| {
        Ok(Request::AddIdentity {
            file_name: name,
            jwt,
        })
    })
    .await
}

/// Return the tunnel events of this app session, newest first.
#[tauri::command]
fn activity_events() -> Vec<activity::EventEntry> {
    EVENT_LOG.newest_first()
}

/// Return the newest journal lines of the tunnel service up to `max_level`.
#[tauri::command]
async fn tunnel_journal(lines: u32, max_level: u8) -> Result<Vec<activity::JournalLine>, String> {
    blocking(move || activity::read_journal(lines, max_level)).await
}

/// Return true for a dark system colour scheme, `null` when unknown.
#[tauri::command]
async fn system_dark() -> Option<bool> {
    tauri::async_runtime::spawn_blocking(theme::system_dark)
        .await
        .ok()
        .flatten()
}

/// Open the settings file in the app config directory.
fn settings_store(app: &AppHandle) -> Result<SettingsStore, String> {
    app.path()
        .app_config_dir()
        .map(|dir| SettingsStore::new(&dir))
        .map_err(|e| e.to_string())
}

/// Apply the notice switches of `settings` to the event loop.
fn apply_notice_prefs(settings: &Settings) {
    NOTICE_PREFS.set(settings.notify_login, settings.notify_services);
}

/// Return the saved settings, or the defaults.
#[tauri::command]
fn load_settings(app: AppHandle) -> Result<Settings, String> {
    Ok(settings_store(&app)?.load())
}

/// Check, save and apply the settings of the settings page.
#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    settings.check()?;
    settings_store(&app)?
        .save(&settings)
        .map_err(|e| e.to_string())?;
    apply_notice_prefs(&settings);
    Ok(())
}

/// Start argument of the login item; the window stays hidden in the panel.
const HIDDEN_ARG: &str = "--hidden";

/// Return true when the app starts at login.
#[tauri::command]
fn autostart_state(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

/// Add or remove the login item of the app.
#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if on {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        // Must come first: a second start only shows the running window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(HIDDEN_ARG)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paused = pause_control::pause_store(app.handle())
                .map(|s| s.is_paused())
                .unwrap_or(false);
            let saved = settings_store(app.handle())
                .map(|s| s.load())
                .unwrap_or_default();
            apply_notice_prefs(&saved);
            if saved.refresh_on_start {
                let handle = app.handle().clone();
                std::thread::spawn(move || refresh_on_start(&handle));
            }
            if let Ok(dir) = app.path().app_config_dir() {
                login_clock::LOGIN_CLOCK.attach(&dir);
            }
            tray::install(app.handle(), paused)?;
            if !std::env::args().any(|a| a == HIDDEN_ARG) {
                tray::show_main(app.handle());
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || event_loop::follow_events(handle));
            power::watch(|request| {
                let _ = Client::new(DEFAULT_COMMAND_SOCKET).send(&request);
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                theme::watch_system_dark(|dark| {
                    let _ = handle.emit("system-dark", dark);
                })
            });
            Ok(())
        })
        // Closing the window hides it; the panel icon brings it back and
        // its Quit item ends the app.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            tunnel_status,
            external_login,
            mfa_enroll,
            mfa_code,
            load_settings,
            save_settings,
            open_service,
            system_dark,
            set_identity_enabled,
            remove_identity,
            add_identity,
            activity_events,
            tunnel_journal,
            pause_control::pause_state,
            pause_control::disconnect_all,
            pause_control::reconnect_all,
            autostart_state,
            set_autostart
        ])
        .build(tauri::generate_context!())
        .expect("failed to build application")
        .run(|_app, _event| {
            // macOS: a click on the Dock icon shows the hidden window again.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                tray::show_main(_app);
            }
        });
}
