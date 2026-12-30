//! Login refresh at app start (setting `refreshOnStart`).
//!
//! The app starts one browser login per identity with an external login, one
//! after the other: the daemon keeps only one pending browser callback per
//! identity provider (see `login_gate`).

use crate::ipc::health::{identity_health, Health};
use crate::ipc::model::{is_authenticated, IdentityInfo, TunnelStatus};

/// One login to start: identity and the provider to ask, if the daemon lists one.
#[derive(Debug, PartialEq, Eq)]
pub struct StartLogin {
    pub identifier: String,
    pub provider: Option<String>,
}

/// Return the active identities whose external login has expired or can be
/// renewed, in status order. `has_login` reports whether an authenticated
/// identity holds external tokens; it is called only for authenticated
/// identities, because older daemons crash on a dump of any other identity.
pub fn identities_to_refresh(
    status: &TunnelStatus,
    infos: &[IdentityInfo],
    has_login: impl Fn(&str) -> bool,
) -> Vec<StartLogin> {
    status
        .identities
        .iter()
        .filter(|i| i.active)
        .filter(|i| {
            identity_health(i) == Health::ExtLoginExpired
                || (is_authenticated(infos, &i.identifier) && has_login(&i.identifier))
        })
        .map(|i| StartLogin {
            identifier: i.identifier.clone(),
            provider: i.ext_auth_providers.first().cloned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::Identity;
    use std::cell::RefCell;

    fn identity(name: &str, active: bool, needs_ext_auth: bool, providers: &[&str]) -> Identity {
        Identity {
            name: name.into(),
            identifier: format!("/ids/{name}.json"),
            active,
            needs_ext_auth,
            ext_auth_providers: providers.iter().map(|p| (*p).into()).collect(),
            ..Default::default()
        }
    }

    fn info(name: &str, state: &str) -> IdentityInfo {
        IdentityInfo {
            config: format!("/ids/{name}.json"),
            auth_state: Some(state.into()),
            ..Default::default()
        }
    }

    #[test]
    fn expired_and_renewable_logins_are_picked_in_status_order() {
        let status = TunnelStatus {
            identities: vec![
                identity("expired", true, true, &["keycloak"]),
                identity("renewable", true, false, &[]),
                identity("cert-only", true, false, &[]),
                identity("off", false, true, &["keycloak"]),
            ],
            ..Default::default()
        };
        let infos = [
            info("renewable", "authenticated"),
            info("cert-only", "authenticated"),
        ];
        let picked = identities_to_refresh(&status, &infos, |id| id.contains("renewable"));
        assert_eq!(
            picked,
            vec![
                StartLogin {
                    identifier: "/ids/expired.json".into(),
                    provider: Some("keycloak".into()),
                },
                StartLogin {
                    identifier: "/ids/renewable.json".into(),
                    provider: None,
                },
            ]
        );
    }

    #[test]
    fn tokens_are_read_only_for_authenticated_identities() {
        let status = TunnelStatus {
            identities: vec![identity("pending", true, false, &[])],
            ..Default::default()
        };
        let asked = RefCell::new(Vec::new());
        let picked = identities_to_refresh(&status, &[info("pending", "pending")], |id| {
            asked.borrow_mut().push(id.to_owned());
            true
        });
        assert!(picked.is_empty());
        assert!(asked.borrow().is_empty());
    }
}
