//! Checks for the identity management commands of the window.
//!
//! Every identifier must name an identity of a fresh daemon status. A new
//! identity needs a plain file name and a token in compact JWT form.

use crate::ipc::model::TunnelStatus;

/// Upper bound of an enrollment token; real tokens stay below 4 KiB.
const MAX_JWT_BYTES: usize = 16 * 1024;
const MAX_FILE_NAME: usize = 64;

/// Accept only an identifier that the daemon status lists.
pub fn check_known(status: &TunnelStatus, identifier: &str) -> Result<(), String> {
    if status.identities.iter().any(|i| i.identifier == identifier) {
        Ok(())
    } else {
        Err("unknown identity".into())
    }
}

/// Accept a file name of letters, digits, `.`, `_` and `-` that does not start with `.`.
/// The daemon appends `.json` and joins it to its identity directory.
pub fn check_file_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= MAX_FILE_NAME
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err("name: use 1 to 64 letters, digits, '.', '_' or '-', not starting with '.'".into())
    }
}

/// Trim the token and accept three non-empty base64url segments.
pub fn checked_jwt(raw: &str) -> Result<String, String> {
    let jwt = raw.trim();
    let parts: Vec<&str> = jwt.split('.').collect();
    let ok = jwt.len() <= MAX_JWT_BYTES
        && parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        });
    if ok {
        Ok(jwt.to_owned())
    } else {
        Err("the file holds no enrollment token".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> TunnelStatus {
        serde_json::from_str(r#"{"Active":true,"Identities":[{"Name":"a","Identifier":"/ids/a.json","Active":true,"Loaded":true,"Services":[]}]}"#)
            .unwrap()
    }

    #[test]
    fn known_identifier_passes_and_unknown_fails() {
        assert!(check_known(&status(), "/ids/a.json").is_ok());
        assert!(check_known(&status(), "/etc/passwd").is_err());
    }

    #[test]
    fn file_name_rejects_paths_and_hidden_names() {
        assert!(check_file_name("laptop-2_x.y").is_ok());
        for bad in ["", "../x", "a/b", ".hidden", "a b", &"x".repeat(65)] {
            assert!(check_file_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn jwt_needs_three_base64url_segments() {
        assert_eq!(
            checked_jwt(" aGk.eyJ4IjoxfQ.c2ln-_\n").unwrap(),
            "aGk.eyJ4IjoxfQ.c2ln-_"
        );
        for bad in ["", "a.b", "a..c", "a.b.c.d", "a.b.c d", "{\"json\":1}"] {
            assert!(checked_jwt(bad).is_err(), "{bad}");
        }
        assert!(checked_jwt(&format!("a.b.{}", "c".repeat(MAX_JWT_BYTES))).is_err());
    }
}
