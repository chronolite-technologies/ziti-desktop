//! Validation of login URLs returned by the daemon before they reach the browser.

use url::Url;

use crate::ipc::health::{identity_health, Health};
use crate::ipc::model::TunnelStatus;

/// Accept only an absolute `https` URL with a host and without user info.
pub fn checked_login_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|e| format!("login url invalid: {e}"))?;
    if url.scheme() != "https" {
        return Err(format!("login url scheme `{}` not allowed", url.scheme()));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("login url has no host".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("login url must not carry user info".into());
    }
    Ok(url)
}

/// Force the identity provider to ask for the credentials again
/// (OpenID Connect `prompt=login`), so a renewal cannot end with a plain
/// consent click on an existing browser session. Any other `prompt` value
/// is replaced; all other parameters stay in their order.
pub fn with_fresh_login(mut url: Url) -> Url {
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .into_owned()
        .filter(|(k, _)| k != "prompt")
        .collect();
    url.query_pairs_mut()
        .clear()
        .extend_pairs(kept)
        .append_pair("prompt", "login");
    url
}

/// Accept a login request from the window only for a known, active identity
/// whose external login has expired or still runs (`refreshable`: the tunnel
/// diagnostics hold an external auth client for it). A named provider must be
/// one the daemon lists, if it lists any; without a name the daemon uses the
/// signer the controller asked for (secondary login).
pub fn check_login_request(
    status: &TunnelStatus,
    identifier: &str,
    provider: Option<&str>,
    refreshable: bool,
) -> Result<(), String> {
    let identity = status
        .identities
        .iter()
        .find(|i| i.identifier == identifier)
        .ok_or("unknown identity")?;
    if !identity.active {
        return Err("identity is switched off".into());
    }
    if identity_health(identity) != Health::ExtLoginExpired && !refreshable {
        return Err("identity has no external login".into());
    }
    if let Some(provider) = provider {
        let listed = &identity.ext_auth_providers;
        if !listed.is_empty() && !listed.iter().any(|p| p == provider) {
            return Err("unknown login provider".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_login_sets_prompt_login_and_keeps_other_parameters() {
        let url =
            Url::parse("https://idp.example/authorize?state=s&prompt=consent&code_challenge=c")
                .unwrap();
        let url = with_fresh_login(url);
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                ("state".into(), "s".into()),
                ("code_challenge".into(), "c".into()),
                ("prompt".into(), "login".into()),
            ]
        );
    }

    #[test]
    fn https_url_with_host_is_accepted() {
        let url = checked_login_url("https://login.infomaniak.com/authorize?state=x").unwrap();
        assert_eq!(url.host_str(), Some("login.infomaniak.com"));
    }

    #[test]
    fn other_schemes_are_rejected() {
        for raw in [
            "http://idp.example/a",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ziti://x",
        ] {
            assert!(checked_login_url(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn user_info_and_garbage_are_rejected() {
        assert!(checked_login_url("https://user:pw@idp.example/").is_err());
        assert!(checked_login_url("https://user@idp.example/").is_err());
        assert!(checked_login_url("not a url").is_err());
        assert!(checked_login_url("").is_err());
    }

    fn status_with(needs_ext_auth: bool) -> TunnelStatus {
        TunnelStatus {
            service_version: Default::default(),
            identities: vec![crate::ipc::model::Identity {
                identifier: "/ids/a.json".into(),
                active: true,
                needs_ext_auth,
                ext_auth_providers: vec!["idp".into()],
                ..Default::default()
            }],
        }
    }

    #[test]
    fn login_request_for_expired_identity_and_listed_provider_passes() {
        assert_eq!(
            check_login_request(&status_with(true), "/ids/a.json", Some("idp"), false),
            Ok(())
        );
    }

    #[test]
    fn secondary_login_without_provider_passes() {
        let mut status = status_with(true);
        status.identities[0].ext_auth_providers.clear();
        assert_eq!(
            check_login_request(&status, "/ids/a.json", None, false),
            Ok(())
        );
    }

    #[test]
    fn refresh_of_a_running_external_login_passes() {
        assert_eq!(
            check_login_request(&status_with(false), "/ids/a.json", None, true),
            Ok(())
        );
    }

    #[test]
    fn login_request_is_rejected_for_unknown_identity_provider_or_no_external_login() {
        assert!(
            check_login_request(&status_with(true), "/ids/b.json", Some("idp"), false).is_err()
        );
        assert!(
            check_login_request(&status_with(true), "/ids/a.json", Some("evil"), false).is_err()
        );
        assert!(
            check_login_request(&status_with(false), "/ids/a.json", Some("idp"), false).is_err()
        );
    }

    #[test]
    fn login_request_is_rejected_for_a_switched_off_identity() {
        let mut status = status_with(true);
        status.identities[0].active = false;
        assert!(check_login_request(&status, "/ids/a.json", None, true).is_err());
    }
}
