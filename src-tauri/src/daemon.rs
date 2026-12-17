//! Version check of the connected `ziti-edge-tunnel` daemon.

use serde::Serialize;

/// Oldest daemon release the app is tested against (IPC fields, `ExternalAuth`).
pub const MIN_DAEMON_VERSION: (u32, u32, u32) = (1, 22, 1);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DaemonInfo {
    /// Version string as reported by the daemon, empty when missing.
    pub version: String,
    pub minimum: String,
    /// `false` when the version is older than the minimum or cannot be parsed.
    pub supported: bool,
}

/// Parse the leading `major.minor.patch` of `v1.22.1`, `1.22.1-1.extauth.2` and similar.
fn parse(version: &str) -> Option<(u32, u32, u32)> {
    let core = version.trim().trim_start_matches('v');
    let mut parts = core.splitn(3, '.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let rest = parts.next()?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((major, minor, digits.parse().ok()?))
}

pub fn daemon_info(version: &str) -> DaemonInfo {
    let (a, b, c) = MIN_DAEMON_VERSION;
    DaemonInfo {
        version: version.trim().to_string(),
        minimum: format!("{a}.{b}.{c}"),
        supported: parse(version).is_some_and(|v| v >= MIN_DAEMON_VERSION),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_minimum_and_newer() {
        assert!(daemon_info("v1.22.1").supported);
        assert!(daemon_info("1.22.1-1.extauth.2").supported);
        assert!(daemon_info("1.23.0").supported);
        assert!(daemon_info("2.0.0-alpha3").supported);
    }

    #[test]
    fn rejects_older_versions() {
        assert!(!daemon_info("v1.22.0").supported);
        assert!(!daemon_info("0.22.30").supported);
    }

    #[test]
    fn unknown_version_is_not_supported() {
        let info = daemon_info("");
        assert!(!info.supported);
        assert_eq!(info.minimum, "1.22.1");
        assert!(!daemon_info("main-snapshot").supported);
    }
}
