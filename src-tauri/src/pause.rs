//! Disconnect all identities at once and reconnect exactly those later.
//!
//! The daemon has no command that stops the tunnel, so a pause switches every
//! active identity off and stores their identifiers in a file. The file
//! exists only while the pause lasts.

use crate::atomic_file;
use crate::ipc::model::TunnelStatus;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Return the identifiers of the active identities.
pub fn active_ids(status: &TunnelStatus) -> Vec<String> {
    status
        .identities
        .iter()
        .filter(|i| i.active)
        .map(|i| i.identifier.clone())
        .collect()
}

/// Keep the saved identifiers that the daemon still knows.
pub fn ids_to_restore(saved: &[String], status: &TunnelStatus) -> Vec<String> {
    saved
        .iter()
        .filter(|id| status.identities.iter().any(|i| &i.identifier == *id))
        .cloned()
        .collect()
}

/// Switch each listed identity with `switch` and return the identifiers it
/// refused, each with its error. One refusal does not stop the others.
pub fn switch_each(
    ids: Vec<String>,
    mut switch: impl FnMut(&str) -> Result<(), String>,
) -> Vec<(String, String)> {
    ids.into_iter()
        .filter_map(|id| switch(&id).err().map(|e| (id, e)))
        .collect()
}

/// File that lists the identities a pause switched off.
pub struct PauseStore {
    path: PathBuf,
}

impl PauseStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("paused-identities.json"),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.path.is_file()
    }

    /// Read the saved identifiers; a missing file gives `None`. A file that
    /// does not parse gives an empty list, so a reconnect still ends the
    /// pause instead of failing on every attempt.
    pub fn load(&self) -> io::Result<Option<Vec<String>>> {
        match fs::read(&self.path) {
            Ok(raw) => Ok(Some(serde_json::from_slice(&raw).unwrap_or_default())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, ids: &[String]) -> io::Result<()> {
        atomic_file::write(
            &self.path,
            &serde_json::to_vec(ids).map_err(io::Error::other)?,
        )
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::Identity;

    fn status(ids: &[(&str, bool)]) -> TunnelStatus {
        TunnelStatus {
            service_version: Default::default(),
            identities: ids
                .iter()
                .map(|(id, active)| Identity {
                    identifier: (*id).into(),
                    active: *active,
                    ..Default::default()
                })
                .collect(),
        }
    }

    #[test]
    fn only_active_identities_are_paused() {
        assert_eq!(
            active_ids(&status(&[("a", true), ("b", false), ("c", true)])),
            ["a", "c"]
        );
    }

    #[test]
    fn removed_identities_are_not_restored() {
        let saved = vec!["a".to_string(), "gone".to_string()];
        assert_eq!(
            ids_to_restore(&saved, &status(&[("a", false), ("b", false)])),
            ["a"]
        );
    }

    #[test]
    fn store_keeps_ids_until_cleared() {
        let dir = std::env::temp_dir().join(format!("ziti-pause-test-{}", std::process::id()));
        let store = PauseStore::new(&dir);
        assert!(!store.is_paused());
        assert_eq!(store.load().unwrap(), None);
        store.save(&["a".into(), "b".into()]).unwrap();
        assert!(store.is_paused());
        assert_eq!(
            store.load().unwrap(),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        store.clear().unwrap();
        assert!(!store.is_paused());
        store.clear().unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_store_still_allows_a_reconnect() {
        let dir = std::env::temp_dir().join(format!("ziti-pause-broken-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("paused-identities.json"), b"[\"a\", \"b").unwrap();
        let store = PauseStore::new(&dir);
        assert!(store.is_paused());
        assert_eq!(store.load().unwrap(), Some(vec![]));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn switch_each_tries_every_identity_and_returns_the_refused_ones() {
        let mut tried = vec![];
        let failed = switch_each(vec!["a".into(), "b".into(), "c".into()], |id| {
            tried.push(id.to_string());
            if id == "a" {
                Err("refused".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(tried, ["a", "b", "c"]);
        assert_eq!(failed, [("a".to_string(), "refused".to_string())]);
    }
}
