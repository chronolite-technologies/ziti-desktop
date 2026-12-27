//! One browser login at a time.
//!
//! The daemon keeps one pending browser callback per identity provider. A
//! second login started while the first one waits in the browser makes the
//! daemon close the first callback ("previous browser callback still pending;
//! closing it"), and that browser page then fails after 60 seconds. The gate
//! refuses a new login while another identity still waits for its browser
//! login.

use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How long a started login blocks others when its identity never reports a
/// successful login. A browser login with a second factor usually ends well
/// within this time.
pub const OPEN_LOGIN_WINDOW: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct LoginGate {
    open: Mutex<Option<(String, Instant)>>,
}

impl LoginGate {
    /// Record a login start for `identifier`, or refuse it while another
    /// identity started its login less than `OPEN_LOGIN_WINDOW` ago and
    /// `still_open` says that identity has not logged in yet. A repeated
    /// start for the same identity always passes.
    pub fn start(
        &self,
        identifier: &str,
        now: Instant,
        still_open: impl Fn(&str) -> bool,
    ) -> Result<(), String> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((other, started)) = open.as_ref() {
            if other != identifier
                && now.saturating_duration_since(*started) < OPEN_LOGIN_WINDOW
                && still_open(other)
            {
                return Err("another login is still open in the browser; finish it first".into());
            }
        }
        *open = Some((identifier.to_owned(), now));
        Ok(())
    }

    /// Drop the open login of `identifier`, after its start failed before the
    /// browser opened. A login of another identity stays recorded.
    pub fn release(&self, identifier: &str) {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if open.as_ref().is_some_and(|(id, _)| id == identifier) {
            *open = None;
        }
    }
}

pub static LOGIN_GATE: LazyLock<LoginGate> = LazyLock::new(LoginGate::default);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_identity_is_refused_while_the_first_login_is_open() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        assert!(gate
            .start("b", t0 + Duration::from_secs(5), |_| true)
            .is_err());
    }

    #[test]
    fn second_identity_passes_once_the_first_has_logged_in() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        gate.start("b", t0 + Duration::from_secs(5), |_| false)
            .unwrap();
    }

    #[test]
    fn second_identity_passes_after_the_window() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        gate.start("b", t0 + OPEN_LOGIN_WINDOW, |_| true).unwrap();
    }

    #[test]
    fn released_login_no_longer_blocks_others() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        gate.release("a");
        gate.start("b", t0 + Duration::from_secs(5), |_| true)
            .unwrap();
    }

    #[test]
    fn release_of_another_identity_keeps_the_open_login() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        gate.release("b");
        assert!(gate
            .start("b", t0 + Duration::from_secs(5), |_| true)
            .is_err());
    }

    #[test]
    fn same_identity_may_start_again() {
        let gate = LoginGate::default();
        let t0 = Instant::now();
        gate.start("a", t0, |_| true).unwrap();
        gate.start("a", t0 + Duration::from_secs(5), |_| true)
            .unwrap();
    }
}
