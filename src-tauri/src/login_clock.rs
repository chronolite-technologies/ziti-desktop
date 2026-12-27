//! Login times and learned login lifetimes per identity.
//!
//! The daemon does not report when an external (OIDC) login ends. The app
//! records the moment an identity leaves `NeedsExtAuth` (login) and the moment
//! it returns to it (expiry). The span between both is the learned lifetime;
//! the longest span seen is kept, because an early end (daemon restart, idle
//! timeout) can only shorten a span. A span counts only when this app run saw
//! the login start and the identity stayed active until the expiry: a login
//! that spans an app restart or a switched-off identity reports its expiry
//! late, so its span would be too long. The estimated end of
//! the current login is its start plus the learned lifetime. Both values are
//! stored in `login-times.json` next to the settings, so they survive an app
//! restart.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::atomic_file;
use crate::ipc::model::TunnelStatus;

/// Login clock shared by the window and the event loop.
pub static LOGIN_CLOCK: LazyLock<LoginClock> = LazyLock::new(LoginClock::default);

/// Spans shorter than this are not a lifetime (a quick re-login, a flapping status).
const MIN_LIFETIME_SECS: u64 = 300;

/// Current time in Unix seconds.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    /// Start of the current login, Unix seconds.
    logins: HashMap<String, u64>,
    /// Longest observed login span, seconds.
    lifetimes: HashMap<String, u64>,
}

#[derive(Default)]
struct State {
    stored: Stored,
    /// Identities seen waiting for a login since the app started.
    waiting: HashMap<String, bool>,
    /// Identities whose current login started in this app run and that
    /// stayed active since; only their span becomes a lifetime.
    watched: HashSet<String>,
}

#[derive(Default)]
pub struct LoginClock {
    state: Mutex<State>,
    file: OnceLock<PathBuf>,
}

impl LoginClock {
    /// Load stored values from `dir` and store later changes there.
    pub fn attach(&self, dir: &Path) {
        let path = dir.join("login-times.json");
        let stored: Stored = fs::read(&path)
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        self.lock().stored = stored;
        let _ = self.file.set(path);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Update from a fresh status and return the estimated end per identity (Unix seconds).
    pub fn observe(&self, status: &TunnelStatus, now: u64) -> HashMap<String, u64> {
        let mut state = self.lock();
        let before = state.stored.clone();
        let present = |id: &String| status.identities.iter().any(|i| &i.identifier == id);
        state.stored.logins.retain(|id, _| present(id));
        state.stored.lifetimes.retain(|id, _| present(id));
        state.waiting.retain(|id, _| present(id));
        state.watched.retain(|id| present(id));
        for identity in &status.identities {
            let id = &identity.identifier;
            if !identity.active {
                state.watched.remove(id);
            }
            if identity.needs_ext_auth {
                let watched = state.watched.remove(id);
                if let Some(start) = state.stored.logins.remove(id) {
                    let span = now.saturating_sub(start);
                    if watched && span >= MIN_LIFETIME_SECS {
                        let best = state.stored.lifetimes.entry(id.clone()).or_default();
                        *best = (*best).max(span);
                    }
                }
                state.waiting.insert(id.clone(), true);
            } else if state.waiting.remove(id).is_some() {
                state.stored.logins.insert(id.clone(), now);
                if identity.active {
                    state.watched.insert(id.clone());
                }
            }
        }
        let ends = state
            .stored
            .logins
            .iter()
            .filter_map(|(id, start)| Some((id.clone(), start + state.stored.lifetimes.get(id)?)))
            .collect();
        if state.stored != before {
            self.save(&state.stored);
        }
        ends
    }

    fn save(&self, stored: &Stored) {
        let Some(path) = self.file.get() else { return };
        let Ok(raw) = serde_json::to_vec(stored) else {
            return;
        };
        let _ = atomic_file::write(path, &raw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "/ids/a.json";
    const HOUR: u64 = 3600;

    fn status(needs: bool) -> TunnelStatus {
        status_with(needs, true)
    }

    fn status_with(needs: bool, active: bool) -> TunnelStatus {
        serde_json::from_value(serde_json::json!({
            "Identities": [{"Identifier": ID, "NeedsExtAuth": needs, "Active": active}]
        }))
        .unwrap()
    }

    /// Run one full login cycle: wait, log in at `start`, expire after `span`.
    fn cycle(clock: &LoginClock, start: u64, span: u64) {
        clock.observe(&status(true), start - 10);
        clock.observe(&status(false), start);
        clock.observe(&status(true), start + span);
    }

    #[test]
    fn first_login_has_no_estimate() {
        let clock = LoginClock::default();
        clock.observe(&status(true), 0);
        assert!(clock.observe(&status(false), 100).is_empty());
    }

    #[test]
    fn learned_lifetime_gives_the_end_of_the_next_login() {
        let clock = LoginClock::default();
        cycle(&clock, 100, 10 * HOUR);
        let ends = clock.observe(&status(false), 50 * HOUR);
        assert_eq!(ends[ID], 60 * HOUR);
    }

    #[test]
    fn longest_span_wins_and_short_spans_are_ignored() {
        let clock = LoginClock::default();
        cycle(&clock, 100, 10 * HOUR);
        cycle(&clock, 20 * HOUR, 4 * HOUR);
        cycle(&clock, 30 * HOUR, 60);
        assert_eq!(clock.observe(&status(false), 40 * HOUR)[ID], 50 * HOUR);
    }

    #[test]
    fn login_before_app_start_stays_unknown() {
        let clock = LoginClock::default();
        assert!(clock.observe(&status(false), 100).is_empty());
        clock.observe(&status(true), 10 * HOUR);
        assert!(clock.lock().stored.lifetimes.is_empty());
    }

    #[test]
    fn values_survive_an_app_restart() {
        let dir = std::env::temp_dir().join(format!("zd-login-clock-{}", std::process::id()));
        let first = LoginClock::default();
        first.attach(&dir);
        cycle(&first, 100, 8 * HOUR);
        first.observe(&status(false), 20 * HOUR);

        let second = LoginClock::default();
        second.attach(&dir);
        assert_eq!(second.observe(&status(false), 21 * HOUR)[ID], 28 * HOUR);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn login_across_an_app_restart_teaches_no_lifetime() {
        let dir = std::env::temp_dir().join(format!("zd-login-restart-{}", std::process::id()));
        let first = LoginClock::default();
        first.attach(&dir);
        first.observe(&status(true), 0);
        first.observe(&status(false), 100);

        let second = LoginClock::default();
        second.attach(&dir);
        second.observe(&status(true), 72 * HOUR);
        assert!(second.lock().stored.lifetimes.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn login_of_a_switched_off_identity_teaches_no_lifetime() {
        let clock = LoginClock::default();
        clock.observe(&status(true), 0);
        clock.observe(&status(false), 100);
        clock.observe(&status_with(false, false), HOUR);
        clock.observe(&status_with(false, true), 30 * HOUR);
        clock.observe(&status(true), 31 * HOUR);
        assert!(clock.lock().stored.lifetimes.is_empty());
    }

    #[test]
    fn removed_identity_is_forgotten() {
        let clock = LoginClock::default();
        cycle(&clock, 100, 8 * HOUR);
        clock.observe(&TunnelStatus::default(), 9 * HOUR);
        assert!(clock.lock().stored.lifetimes.is_empty());
    }
}
