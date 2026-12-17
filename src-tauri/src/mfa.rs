//! Checks and view model for the TOTP (MFA) commands of the daemon.
//!
//! The daemon and the controller hold the TOTP secret and verify every code.
//! This module only validates what the window sends and turns the enrollment
//! reply of `EnableMFA` into a QR code for an authenticator app.

use qrcode::render::svg;
use qrcode::QrCode;
use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::ipc::model::{Identity, TunnelStatus};

/// MFA step the window asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfaStep {
    /// `EnableMFA`: start the enrollment.
    Enroll,
    /// `VerifyMFA`: confirm the enrollment with the first code.
    Verify,
    /// `SubmitMFA`: send a code for a login or a posture check.
    Submit,
}

/// Accept an MFA request only for a known, active identity. Enrollment and
/// verification need an identity without MFA, a code submission one with MFA
/// or one the daemon reports as waiting for a code.
pub fn check_mfa_request(
    status: &TunnelStatus,
    identifier: &str,
    step: MfaStep,
) -> Result<(), String> {
    let identity = status
        .identities
        .iter()
        .find(|i| i.identifier == identifier)
        .ok_or("unknown identity")?;
    if !identity.active {
        return Err("identity is switched off".into());
    }
    match step {
        MfaStep::Enroll | MfaStep::Verify if identity.mfa_enabled => {
            Err("identity already has MFA".into())
        }
        MfaStep::Submit if !identity.mfa_enabled && !identity.mfa_needed => {
            Err("identity has no MFA".into())
        }
        _ => Ok(()),
    }
}

/// Accept a six digit TOTP code or a recovery code (letters and digits,
/// at most 16 characters). Surrounding white space is removed.
pub fn checked_code(raw: &str) -> Result<String, String> {
    let code = raw.trim();
    let valid = (6..=16).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric());
    if valid {
        Ok(code.to_owned())
    } else {
        Err("code must be 6 to 16 letters or digits".into())
    }
}

/// Enrollment data for the window. The QR code and the secret carry the
/// TOTP seed: the window shows them once and keeps no copy.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentView {
    /// QR code of the `otpauth://` URL as an SVG document.
    pub qr_svg: String,
    /// Base32 secret for manual entry in an authenticator app.
    pub secret: String,
    pub recovery_codes: Vec<String>,
}

/// Build the enrollment view from the `EnableMFA` reply data
/// (`tunnel_mfa_enrol_res`: `ProvisioningUrl`, `RecoveryCodes`). Error texts
/// never contain the URL, because it holds the secret.
pub fn enrollment_view(data: &Value) -> Result<EnrollmentView, String> {
    let raw = data
        .get("ProvisioningUrl")
        .and_then(Value::as_str)
        .ok_or("enrollment reply holds no provisioning url")?;
    let url = Url::parse(raw).map_err(|_| "provisioning url invalid")?;
    if url.scheme() != "otpauth" || url.host_str() != Some("totp") {
        return Err("provisioning url is not an otpauth totp url".into());
    }
    let secret = url
        .query_pairs()
        .find(|(k, _)| k == "secret")
        .map(|(_, v)| v.into_owned())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '='))
        .ok_or("provisioning url holds no valid secret")?;
    let qr_svg = QrCode::new(raw.as_bytes())
        .map_err(|_| "provisioning url too long for a qr code")?
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .build();
    let recovery_codes = data
        .get("RecoveryCodes")
        .and_then(Value::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Ok(EnrollmentView {
        qr_svg,
        secret,
        recovery_codes,
    })
}

/// `QueryType` of an MFA posture check in the status.
const MFA_QUERY: &str = "MFA";

/// MFA state of one identity for the window.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MfaView {
    pub enabled: bool,
    /// The daemon waits for a TOTP code or, without MFA, for an enrollment.
    pub needed: bool,
    /// A service of the identity has an MFA posture check.
    pub posture_required: bool,
    /// An MFA posture check of a service fails, for example after a wake or
    /// unlock re-prompt that the daemon does not show in `needed`.
    pub posture_failing: bool,
    /// Seconds until the first service needs a new code
    /// (`MfaMinTimeoutRem`); `0` when the code has run out, `None` when no
    /// MFA posture check has a timeout.
    pub code_due_in: Option<u64>,
}

impl From<&Identity> for MfaView {
    fn from(identity: &Identity) -> Self {
        let mfa_checks = || {
            identity
                .services
                .iter()
                .flat_map(|s| &s.posture_checks)
                .filter(|c| c.query_type == MFA_QUERY)
        };
        MfaView {
            enabled: identity.mfa_enabled,
            needed: identity.mfa_needed,
            posture_required: mfa_checks().next().is_some(),
            posture_failing: mfa_checks().any(|c| c.is_passing == Some(false)),
            code_due_in: identity
                .mfa_min_timeout_rem
                .and_then(|s| u64::try_from(s).ok()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::{PostureCheck, Service};
    use serde_json::json;

    fn status(mfa_enabled: bool, mfa_needed: bool, active: bool) -> TunnelStatus {
        TunnelStatus {
            identities: vec![Identity {
                identifier: "/id.json".into(),
                active,
                mfa_enabled,
                mfa_needed,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn enroll_needs_identity_without_mfa() {
        assert!(
            check_mfa_request(&status(false, false, true), "/id.json", MfaStep::Enroll).is_ok()
        );
        assert!(
            check_mfa_request(&status(true, false, true), "/id.json", MfaStep::Enroll).is_err()
        );
        assert!(
            check_mfa_request(&status(true, false, true), "/id.json", MfaStep::Verify).is_err()
        );
    }

    #[test]
    fn submit_needs_mfa_or_a_waiting_daemon() {
        assert!(check_mfa_request(&status(true, false, true), "/id.json", MfaStep::Submit).is_ok());
        assert!(check_mfa_request(&status(false, true, true), "/id.json", MfaStep::Submit).is_ok());
        assert!(
            check_mfa_request(&status(false, false, true), "/id.json", MfaStep::Submit).is_err()
        );
    }

    #[test]
    fn unknown_or_inactive_identity_is_rejected() {
        assert!(
            check_mfa_request(&status(false, false, true), "/other.json", MfaStep::Enroll).is_err()
        );
        assert!(
            check_mfa_request(&status(true, true, false), "/id.json", MfaStep::Submit).is_err()
        );
    }

    #[test]
    fn code_accepts_totp_and_recovery_codes() {
        assert_eq!(checked_code(" 123456 \n").unwrap(), "123456");
        assert_eq!(checked_code("AB12CD34").unwrap(), "AB12CD34");
        assert!(checked_code("12345").is_err());
        assert!(checked_code("12345\"}").is_err());
        assert!(checked_code(&"1".repeat(17)).is_err());
    }

    const URL: &str = "otpauth://totp/ziti:ops?issuer=ziti&secret=JBSWY3DPEHPK3PXP";

    #[test]
    fn enrollment_view_has_qr_secret_and_codes() {
        let view = enrollment_view(&json!({
            "Identifier": "/id.json",
            "IsVerified": false,
            "ProvisioningUrl": URL,
            "RecoveryCodes": ["AAAAAA", "BBBBBB"],
        }))
        .unwrap();
        assert_eq!(view.secret, "JBSWY3DPEHPK3PXP");
        assert_eq!(view.recovery_codes, vec!["AAAAAA", "BBBBBB"]);
        assert!(view.qr_svg.contains("<svg"));
        assert!(!view.qr_svg.contains("JBSWY3DPEHPK3PXP"));
    }

    #[test]
    fn enrollment_view_rejects_other_urls_without_echo() {
        for url in [
            "https://evil.example/?secret=JBSWY3DPEHPK3PXP",
            "otpauth://hotp/x?secret=JBSWY3DP",
            "otpauth://totp/x",
        ] {
            let err = enrollment_view(&json!({"ProvisioningUrl": url})).unwrap_err();
            assert!(!err.contains("JBSWY3DP"), "{err}");
        }
        assert!(enrollment_view(&json!({})).is_err());
    }

    #[test]
    fn mfa_view_maps_negative_timeout_to_none() {
        let mut id = Identity {
            mfa_enabled: true,
            mfa_min_timeout_rem: Some(-1),
            ..Default::default()
        };
        assert_eq!(MfaView::from(&id).code_due_in, None);
        id.mfa_min_timeout_rem = Some(600);
        assert_eq!(MfaView::from(&id).code_due_in, Some(600));
    }

    fn with_checks(checks: &[(&str, Option<bool>)]) -> Identity {
        Identity {
            services: vec![Service {
                posture_checks: checks
                    .iter()
                    .map(|&(query_type, is_passing)| PostureCheck {
                        query_type: query_type.into(),
                        is_passing,
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn mfa_view_requires_mfa_only_with_an_mfa_posture_check() {
        assert!(!MfaView::from(&with_checks(&[])).posture_required);
        assert!(!MfaView::from(&with_checks(&[("OS", Some(false))])).posture_required);
        assert!(MfaView::from(&with_checks(&[("MFA", Some(true))])).posture_required);
    }

    #[test]
    fn mfa_view_flags_a_failing_mfa_check_only() {
        assert!(
            !MfaView::from(&with_checks(&[("OS", Some(false)), ("MFA", Some(true))]))
                .posture_failing
        );
        assert!(MfaView::from(&with_checks(&[("MFA", Some(false))])).posture_failing);
        assert!(!MfaView::from(&with_checks(&[("MFA", None)])).posture_failing);
    }

    #[test]
    fn mfa_view_reads_posture_checks_from_the_status_json() {
        let identity: Identity = serde_json::from_value(json!({
            "MfaEnabled": true,
            "MfaMinTimeoutRem": 0,
            "Services": [{"PostureChecks": [{"QueryType": "MFA", "IsPassing": false, "Id": "x", "Timeout": 3600, "TimeoutRemaining": 0}]}],
        }))
        .unwrap();
        let view = MfaView::from(&identity);
        assert!(view.posture_required && view.posture_failing);
        assert_eq!(view.code_due_in, Some(0));
    }
}
