//! Event socket loop: activity log, desktop notices and refresh signals to
//! the window.

use crate::activity;
use crate::ipc::client::{Client, DEFAULT_COMMAND_SOCKET};
use crate::ipc::events::NoticePrefs;
#[cfg(unix)]
use crate::ipc::events::{changes_view, notice_for, read_events, Throttle, DEFAULT_EVENT_SOCKET};
#[cfg(unix)]
use crate::ipc::model::Event;
use crate::login_clock::{unix_now, LOGIN_CLOCK};
#[cfg(unix)]
use std::time::{Duration, Instant};
use tauri::AppHandle;
#[cfg(unix)]
use tauri::Emitter;
#[cfg(unix)]
use tauri_plugin_notification::NotificationExt;

/// Tunnel events of this app session, filled by the event thread.
pub static EVENT_LOG: std::sync::LazyLock<activity::EventLog> =
    std::sync::LazyLock::new(Default::default);

/// Notice switches from the settings page.
pub static NOTICE_PREFS: NoticePrefs = NoticePrefs::new();

/// Shortest gap between two notices of the same kind for one identity.
#[cfg(unix)]
const NOTICE_GAP: Duration = Duration::from_secs(30);

/// Shortest gap between two refresh signals to the window. A dropped signal
/// is covered by the window's own polling.
#[cfg(unix)]
const REFRESH_GAP: Duration = Duration::from_secs(1);

/// Wait time before a new connection attempt after the daemon went away.
#[cfg(unix)]
const RECONNECT_GAP: Duration = Duration::from_secs(5);

/// Follow the event socket, show a notice for relevant events and tell the
/// window to refresh. Reconnects after the daemon restarts.
#[cfg(unix)]
pub fn follow_events(app: AppHandle) {
    let socket = std::path::Path::new(DEFAULT_EVENT_SOCKET);
    let trusted_uids = crate::ipc::client::daemon_uids();
    loop {
        let stream = crate::ipc::client::verify_socket_owner(socket, &trusted_uids)
            .and_then(|()| std::os::unix::net::UnixStream::connect(socket).map_err(Into::into))
            .and_then(|s| crate::ipc::client::verify_peer(&s, &trusted_uids).map(|()| s));
        if let Ok(stream) = stream {
            let mut notices = Throttle::new(NOTICE_GAP);
            let mut refreshes = Throttle::new(REFRESH_GAP);
            let _ = read_events(stream, |event| {
                handle_event(&app, &event, &mut notices, &mut refreshes)
            });
        }
        std::thread::sleep(RECONNECT_GAP);
    }
}

/// Log one event, show its notice when allowed and signal the window.
#[cfg(unix)]
fn handle_event(app: &AppHandle, event: &Event, notices: &mut Throttle, refreshes: &mut Throttle) {
    let now = Instant::now();
    if let Some(entry) = activity::entry_for(event, activity::now_ms()) {
        EVENT_LOG.push(entry);
        let _ = app.emit("activity", ());
    }
    if let Some(notice) = notice_for(event) {
        let key = format!(
            "{}|{}",
            notice.title,
            event.identifier.as_deref().unwrap_or_default()
        );
        if NOTICE_PREFS.allows(notice.kind) && notices.allow(&key, now) {
            let _ = app
                .notification()
                .builder()
                .title(&notice.title)
                .body(&notice.body)
                .show();
        }
    }
    if changes_view(event) && refreshes.allow("", now) {
        // Record logins and expiries while the window is closed too.
        if let Ok(status) = Client::new(DEFAULT_COMMAND_SOCKET).status() {
            LOGIN_CLOCK.observe(&status, unix_now());
        }
        let _ = app.emit("tunnel-event", ());
    }
}

#[cfg(not(unix))]
pub fn follow_events(_app: AppHandle) {}
