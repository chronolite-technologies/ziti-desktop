//! Expiry of the external login, read from the `ZitiDump` diagnostic text.
//!
//! The daemon has no structured field for the expiry. `ziti_dump` prints it
//! per external auth client (`ztx_dump_external_auth`, ziti-sdk-c
//! `library/external_auth.c`):
//!
//! ```text
//! ext auth client[primary]: name[keycloak]
//!     access_token: issuer[...] expiration[1765400000]
//!     refresh_token_issuer[...] expiration[1765430000]
//! ```
//!
//! Only these two lines are parsed. The rest of the dump is dropped without
//! being stored or logged. The text is not a stable format: when a daemon
//! version changes it, the parser finds nothing and the app falls back to
//! the learned estimate of `login_clock`.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Expiry of the external tokens of one identity, Unix seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LoginExpiry {
    pub access: Option<u64>,
    pub refresh: Option<u64>,
}

/// Value of `expiration[...]` on a line that starts with `prefix`.
fn expiration(line: &str, prefix: &str) -> Option<u64> {
    let rest = line.trim_start().strip_prefix(prefix)?;
    let start = rest.rfind("expiration[")? + "expiration[".len();
    let end = start + rest[start..].find(']')?;
    rest[start..end].parse::<u64>().ok().filter(|t| *t > 0)
}

/// Parse the expiry lines of all external auth clients in a dump. With two
/// clients the earlier value wins, because the login ends with the first
/// expired client.
pub fn parse(dump: &str) -> LoginExpiry {
    let mut out = LoginExpiry::default();
    // the session dump of the controller login prints an `access_token:` line
    // too; only the indented lines of an `ext auth client[...]` block count
    let mut in_ext_block = false;
    for line in dump.lines() {
        if !line.starts_with(char::is_whitespace) {
            in_ext_block = line.starts_with("ext auth client[");
            continue;
        }
        if !in_ext_block {
            continue;
        }
        if let Some(t) = expiration(line, "access_token:") {
            out.access = Some(out.access.map_or(t, |o| o.min(t)));
        }
        if let Some(t) = expiration(line, "refresh_token_issuer[") {
            out.refresh = Some(out.refresh.map_or(t, |o| o.min(t)));
        }
    }
    out
}

/// Every `ZitiDump` call writes an INFO line into the daemon log, so a value
/// is reused for this long before the next call.
const MAX_AGE: Duration = Duration::from_secs(300);

/// A failed call is cached too, but retried sooner.
const FAILED_MAX_AGE: Duration = Duration::from_secs(60);

/// Last result per identity; `None` records a failed call.
pub struct ExpiryCache {
    entries: Mutex<HashMap<String, (Instant, Option<LoginExpiry>)>>,
}

pub static EXPIRY_CACHE: LazyLock<ExpiryCache> = LazyLock::new(|| ExpiryCache {
    entries: Mutex::new(HashMap::new()),
});

impl ExpiryCache {
    /// Return the cached result of `identifier`, or call `fetch` when there is
    /// none, it is older than [`MAX_AGE`] ([`FAILED_MAX_AGE`] for a failed
    /// call), or its access token has expired (the daemon has refreshed it
    /// since).
    pub fn get(
        &self,
        identifier: &str,
        now: Instant,
        unix_now: u64,
        fetch: impl FnOnce() -> Option<LoginExpiry>,
    ) -> Option<LoginExpiry> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, value)) = entries.get(identifier) {
            let stale_token = value.is_some_and(|v| v.access.is_some_and(|t| t <= unix_now));
            let max_age = if value.is_some() {
                MAX_AGE
            } else {
                FAILED_MAX_AGE
            };
            if now.duration_since(*at) < max_age && !stale_token {
                return *value;
            }
        }
        let value = fetch();
        entries.insert(identifier.to_owned(), (now, value));
        value
    }

    /// Drop every identity that is not in `keep`.
    pub fn retain(&self, keep: &[&str]) {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.retain(|id, _| keep.contains(&id.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = "=================\nSession Info:\n\tauth_state[fully authenticated]\n\
ext auth client[primary]: name[keycloak]\n\tclient_id[ziti]\n\tprovider[https://idp/realms/x]\n\
\taccess_token: issuer[https://idp/realms/x] expiration[1765400000]\n\
\trefresh_token_issuer[https://idp/realms/x] expiration[1765430000]\n\
\trefresh_failures[0]\n\trefresh in 120s\n\tSessionToken: {\"sub\":\"a\"}\n";

    #[test]
    fn controller_session_token_is_not_a_login_end() {
        let dump = "Session Info:\n\tauth_state[fully authenticated]\n\taccess_token: issuer[https://ctrl/oidc] expiration[1765400000]\n";
        assert_eq!(parse(dump), LoginExpiry::default());
    }

    #[test]
    fn reads_both_expiry_lines() {
        assert_eq!(
            parse(DUMP),
            LoginExpiry {
                access: Some(1765400000),
                refresh: Some(1765430000)
            }
        );
    }

    #[test]
    fn earlier_client_wins_with_two_signers() {
        let dump = format!(
            "{DUMP}ext auth client[secondary]: name[b]\n\
\taccess_token: issuer[b] expiration[1765300000]\n\
\trefresh_token_issuer[b] expiration[1765500000]\n"
        );
        assert_eq!(
            parse(&dump),
            LoginExpiry {
                access: Some(1765300000),
                refresh: Some(1765430000)
            }
        );
    }

    #[test]
    fn unknown_format_gives_nothing() {
        assert_eq!(parse("No Session found\n"), LoginExpiry::default());
        assert_eq!(
            parse("ext auth client[primary]: name[a]\n\taccess_token: issuer[x] expiration[soon]\n\trefresh_token_issuer[x] expiration[0]\n"),
            LoginExpiry::default()
        );
    }

    #[test]
    fn issuer_with_brackets_does_not_confuse_the_parser() {
        let line = "ext auth client[primary]: name[a]\n\trefresh_token_issuer[https://idp/[x]] expiration[42]\n";
        assert_eq!(parse(line).refresh, Some(42));
    }

    #[test]
    fn cache_reuses_a_fresh_value() {
        let cache = ExpiryCache {
            entries: Mutex::new(HashMap::new()),
        };
        let t0 = Instant::now();
        let v = LoginExpiry {
            access: Some(2000),
            refresh: Some(9000),
        };
        assert_eq!(cache.get("a", t0, 1000, || Some(v)), Some(v));
        let again = cache.get("a", t0 + Duration::from_secs(10), 1010, || {
            panic!("no fetch")
        });
        assert_eq!(again, Some(v));
    }

    #[test]
    fn cache_fetches_again_after_max_age_or_token_expiry() {
        let cache = ExpiryCache {
            entries: Mutex::new(HashMap::new()),
        };
        let t0 = Instant::now();
        let old = LoginExpiry {
            access: Some(2000),
            refresh: Some(9000),
        };
        let new = LoginExpiry {
            access: Some(5000),
            refresh: Some(9500),
        };
        cache.get("a", t0, 1000, || Some(old));
        assert_eq!(cache.get("a", t0 + MAX_AGE, 1000, || Some(new)), Some(new));
        cache.get("b", t0, 1000, || Some(old));
        assert_eq!(cache.get("b", t0, 2000, || Some(new)), Some(new));
    }

    #[test]
    fn cache_retries_a_failed_call_only_after_its_max_age() {
        let cache = ExpiryCache {
            entries: Mutex::new(HashMap::new()),
        };
        let t0 = Instant::now();
        assert_eq!(cache.get("a", t0, 0, || None), None);
        let soon = cache.get("a", t0 + Duration::from_secs(10), 0, || panic!("no fetch"));
        assert_eq!(soon, None);
        let v = LoginExpiry::default();
        assert_eq!(cache.get("a", t0 + FAILED_MAX_AGE, 0, || Some(v)), Some(v));
    }

    #[test]
    fn retain_forgets_removed_identities() {
        let cache = ExpiryCache {
            entries: Mutex::new(HashMap::new()),
        };
        let t0 = Instant::now();
        cache.get("a", t0, 0, || Some(LoginExpiry::default()));
        cache.retain(&[]);
        let mut fetched = false;
        cache.get("a", t0, 0, || {
            fetched = true;
            None
        });
        assert!(fetched);
    }
}
