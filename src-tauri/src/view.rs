//! View model of the tunnel status for the window.

use serde::Serialize;
use std::collections::HashMap;

use crate::daemon::{daemon_info, DaemonInfo};
use crate::ipc::health::{
    identity_health, intercept_overlaps, overlap_check_incomplete, Health, Overlap,
};
use crate::ipc::model::{IdentityInfo, TunnelStatus};
use crate::mfa::MfaView;
use crate::services::ServiceView;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IdentityView {
    pub name: String,
    pub identifier: String,
    pub active: bool,
    pub health: Health,
    pub services: Vec<ServiceView>,
    pub ext_auth_providers: Vec<String>,
    /// Login state from `ListIdentities`; `None` when the daemon does not report it.
    pub auth: Option<AuthView>,
    /// End of the external login, Unix seconds: the refresh token expiry from
    /// `ZitiDump` when known, otherwise the estimate of `login_clock`.
    pub login_ends_at: Option<u64>,
    /// `true` when `login_ends_at` comes from the daemon.
    pub login_end_exact: bool,
    pub mfa: MfaView,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AuthView {
    /// `partial`, `authenticated`, `disabled` or `failed`.
    pub state: String,
    /// What a partial login waits for: `totp_enroll`, `totp_code`, `ext_jwt` or `key_pin`.
    pub needs: Option<String>,
}

fn auth_view(identifier: &str, infos: &[IdentityInfo]) -> Option<AuthView> {
    let info = infos.iter().find(|i| i.config == identifier)?;
    Some(AuthView {
        state: info.auth_state.clone()?,
        needs: info.auth_needs.clone().filter(|n| n != "none"),
    })
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    pub identities: Vec<IdentityView>,
    pub overlaps: Vec<Overlap>,
    /// Identifiers with too many host names for a complete overlap check.
    pub overlap_check_incomplete: Vec<String>,
    pub daemon: DaemonInfo,
}

impl StatusView {
    pub fn build(
        status: &TunnelStatus,
        infos: &[IdentityInfo],
        login_ends: &HashMap<String, u64>,
        exact_ends: &HashMap<String, u64>,
    ) -> Self {
        StatusView {
            identities: status
                .identities
                .iter()
                .map(|i| {
                    let exact = exact_ends.get(&i.identifier).copied();
                    IdentityView {
                        name: i.name.clone(),
                        identifier: i.identifier.clone(),
                        active: i.active,
                        health: identity_health(i),
                        services: {
                            let mut list: Vec<ServiceView> =
                                i.services.iter().map(ServiceView::from).collect();
                            list.sort_by(|a, b| a.name.cmp(&b.name));
                            list
                        },
                        ext_auth_providers: i.ext_auth_providers.clone(),
                        auth: auth_view(&i.identifier, infos),
                        login_ends_at: exact.or_else(|| login_ends.get(&i.identifier).copied()),
                        login_end_exact: exact.is_some(),
                        mfa: MfaView::from(i),
                    }
                })
                .collect(),
            overlaps: intercept_overlaps(&status.identities),
            overlap_check_incomplete: overlap_check_incomplete(&status.identities),
            daemon: daemon_info(&status.service_version.version),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::Reply;

    #[test]
    fn builds_view_of_observed_failure() {
        let reply: Reply =
            serde_json::from_str(include_str!("../tests/fixtures/status-reply.json")).unwrap();
        let status: TunnelStatus = serde_json::from_value(reply.data.unwrap()).unwrap();
        let view = StatusView::build(&status, &[], &HashMap::new(), &HashMap::new());
        assert_eq!(view.identities[0].health, Health::ExtLoginExpired);
        assert!(view.identities[0].services.is_empty());
        assert_eq!(view.identities[1].health, Health::Ok);
        // The expired identity lists no services, so no overlap can be named yet.
        assert!(view.overlaps.is_empty());
        assert_eq!(view.daemon.version, "v1.22.1");
        assert!(view.daemon.supported);
        assert_eq!(view.identities[0].auth, None);
    }

    #[test]
    fn merges_auth_state_by_identity_file() {
        let status: TunnelStatus = serde_json::from_str(
            r#"{"Identities":[{"Identifier":"/ids/a.json"},{"Identifier":"/ids/b.json"}]}"#,
        )
        .unwrap();
        let list: crate::ipc::model::IdentityList = serde_json::from_str(
            r#"{"Identities":[
                {"Config":"/ids/a.json","AuthState":"partial","AuthNeeds":"ext_jwt"},
                {"Config":"/ids/b.json","AuthState":"authenticated","AuthNeeds":"none"}]}"#,
        )
        .unwrap();
        let view = StatusView::build(&status, &list.identities, &HashMap::new(), &HashMap::new());
        assert_eq!(
            view.identities[0].auth,
            Some(AuthView {
                state: "partial".into(),
                needs: Some("ext_jwt".into())
            })
        );
        assert_eq!(
            view.identities[1].auth,
            Some(AuthView {
                state: "authenticated".into(),
                needs: None
            })
        );
    }

    #[test]
    fn old_daemon_without_auth_state_gives_no_auth() {
        let status: TunnelStatus =
            serde_json::from_str(r#"{"Identities":[{"Identifier":"/ids/a.json"}]}"#).unwrap();
        let list: crate::ipc::model::IdentityList =
            serde_json::from_str(r#"{"Identities":[{"Config":"/ids/a.json","Name":"a"}]}"#)
                .unwrap();
        assert_eq!(
            StatusView::build(&status, &list.identities, &HashMap::new(), &HashMap::new())
                .identities[0]
                .auth,
            None
        );
    }

    fn ext_status() -> TunnelStatus {
        serde_json::from_str(r#"{"Identities":[{"Identifier":"/ids/a.json"}]}"#).unwrap()
    }

    #[test]
    fn exact_end_wins_over_the_estimate() {
        let estimate = HashMap::from([("/ids/a.json".to_string(), 9000)]);
        let exact = HashMap::from([("/ids/a.json".to_string(), 5000)]);
        let view = &StatusView::build(&ext_status(), &[], &estimate, &exact).identities[0];
        assert_eq!(view.login_ends_at, Some(5000));
        assert!(view.login_end_exact);
    }

    #[test]
    fn estimate_is_used_without_an_exact_end() {
        let estimate = HashMap::from([("/ids/a.json".to_string(), 9000)]);
        let view = &StatusView::build(&ext_status(), &[], &estimate, &HashMap::new()).identities[0];
        assert_eq!(view.login_ends_at, Some(9000));
        assert!(!view.login_end_exact);
    }
}
