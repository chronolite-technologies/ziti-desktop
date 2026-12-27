//! Data model of the `ziti-edge-tunnel` IPC protocol.
//!
//! Field names follow `programs/ziti-edge-tunnel/include/model/dtos.h` and
//! `events.h` of `ziti-tunnel-sdk-c`. Only the fields the app reads are mapped.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Reply envelope of the command socket: `{Success, Error, Data, Code}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Reply {
    pub success: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub code: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct TunnelStatus {
    pub identities: Vec<Identity>,
    pub service_version: ServiceVersion,
}

impl TunnelStatus {
    /// Return the identity `identifier` if it is switched on; every command
    /// for one identity checks this first.
    pub fn active_identity(&self, identifier: &str) -> Result<&Identity, String> {
        let identity = self
            .identities
            .iter()
            .find(|i| i.identifier == identifier)
            .ok_or("unknown identity")?;
        if !identity.active {
            return Err("identity is switched off".into());
        }
        Ok(identity)
    }
}

/// Reply data of `ListIdentities`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct IdentityList {
    pub identities: Vec<IdentityInfo>,
}

/// One entry of `ListIdentities`. `Config` is the identity file, the same value
/// as `Identifier` in the status. `AuthState` and `AuthNeeds` are `null` or
/// missing until the daemon has seen an authentication event.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct IdentityInfo {
    pub config: String,
    pub auth_state: Option<String>,
    pub auth_needs: Option<String>,
}

/// `ServiceVersion` of the status reply: build info of the daemon.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ServiceVersion {
    pub version: String,
    pub revision: String,
    pub build_date: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Identity {
    pub name: String,
    pub identifier: String,
    pub active: bool,
    pub loaded: bool,
    pub needs_ext_auth: bool,
    pub ext_auth_providers: Vec<String>,
    pub mfa_enabled: bool,
    pub mfa_needed: bool,
    /// Seconds until the first service with an MFA posture check needs a new
    /// code; `-1` or missing when no service has an MFA timeout.
    pub mfa_min_timeout_rem: Option<i64>,
    pub services: Vec<Service>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Service {
    pub name: String,
    pub protocols: Vec<String>,
    pub addresses: Vec<Address>,
    pub ports: Vec<PortRange>,
    pub is_accessible: Option<bool>,
    pub posture_checks: Vec<PostureCheck>,
}

/// Posture query of a service (`TUNNEL_POSTURE_CHECK` in `dtos.h`).
/// `QueryType` is the controller name of the check: `MFA`, `OS`, `MAC`,
/// `DOMAIN`, `PROCESS` or `PROCESS_MULTI`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PostureCheck {
    pub query_type: String,
    pub is_passing: Option<bool>,
}

/// Port range of a service intercept (`TUNNEL_PORT_RANGE` in `dtos.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PortRange {
    pub low: u16,
    pub high: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Address {
    #[serde(rename = "HostName")]
    pub host_name: Option<String>,
    #[serde(rename = "IP")]
    pub ip: Option<String>,
}

/// Event of the event socket, reduced to the fields the app acts on.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Event {
    pub op: String,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub identifier: Option<String>,
    #[serde(default)]
    pub fingerprint: Option<String>,
    /// Set on `bulkservice` events.
    #[serde(default)]
    pub added_services: Vec<Service>,
    #[serde(default)]
    pub removed_services: Vec<Service>,
}

/// Return true when `ListIdentities` reports `identifier` as authenticated.
/// `ZitiDump` is sent only then: daemons before the NULL check of commit
/// `fb375e4` crash on a dump of an identity that has not authenticated yet.
pub fn is_authenticated(infos: &[IdentityInfo], identifier: &str) -> bool {
    infos
        .iter()
        .any(|i| i.config == identifier && i.auth_state.as_deref() == Some("authenticated"))
}

impl Event {
    /// Return true when the event reports an expired external login.
    pub fn needs_ext_login(&self) -> bool {
        self.action.as_deref() == Some("needs_ext_login")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = include_str!("../../tests/fixtures/status-reply.json");

    #[test]
    fn parses_status_reply() {
        let reply: Reply = serde_json::from_str(STATUS).unwrap();
        assert!(reply.success);
        let status: TunnelStatus = serde_json::from_value(reply.data.unwrap()).unwrap();
        assert_eq!(status.identities.len(), 2);
        let ops = &status.identities[0];
        assert_eq!(ops.name, "ops-user");
        assert!(ops.needs_ext_auth);
        assert_eq!(ops.ext_auth_providers, vec!["infomaniak"]);
        assert!(ops.services.is_empty());
        let old = &status.identities[1];
        assert_eq!(
            old.services[0].addresses[0].host_name.as_deref(),
            Some("*.corp.example")
        );
    }

    #[test]
    fn parses_failed_reply() {
        let reply: Reply =
            serde_json::from_str(r#"{"Success":false,"Error":"identity not found","Code":500}"#)
                .unwrap();
        assert!(!reply.success);
        assert_eq!(reply.error.as_deref(), Some("identity not found"));
        assert_eq!(reply.code, Some(500));
    }

    #[test]
    fn detects_needs_ext_login_event() {
        let event: Event = serde_json::from_str(
            r#"{"Op":"identity","Action":"needs_ext_login","Fingerprint":"abc","Id":{}}"#,
        )
        .unwrap();
        assert!(event.needs_ext_login());
        let other: Event = serde_json::from_str(r#"{"Op":"status","Action":"normal"}"#).unwrap();
        assert!(!other.needs_ext_login());
    }

    #[test]
    fn authenticated_only_for_auth_state_authenticated() {
        let info = |config: &str, state: Option<&str>| IdentityInfo {
            config: config.into(),
            auth_state: state.map(Into::into),
            auth_needs: None,
        };
        let infos = [
            info("a.json", Some("authenticated")),
            info("b.json", Some("partial")),
            info("c.json", None),
        ];
        assert!(is_authenticated(&infos, "a.json"));
        assert!(!is_authenticated(&infos, "b.json"));
        assert!(!is_authenticated(&infos, "c.json"));
        assert!(!is_authenticated(&infos, "missing.json"));
    }
}
