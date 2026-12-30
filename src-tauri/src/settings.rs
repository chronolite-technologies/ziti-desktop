//! App settings: theme, notice switches and the login refresh at start, stored as JSON in the app
//! config directory.
//!
//! The backend reads the file at start, so the notice switches apply before
//! the window has loaded. A missing or broken file and every invalid field
//! fall back to the defaults.

use crate::atomic_file;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const THEMES: [&str; 3] = ["system", "light", "dark"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub notify_login: bool,
    pub notify_services: bool,
    pub refresh_on_start: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            notify_login: true,
            notify_services: true,
            refresh_on_start: false,
        }
    }
}

impl Settings {
    /// Build settings from any JSON value; each invalid field takes its default.
    pub fn from_value(raw: &Value) -> Self {
        let d = Self::default();
        let flag =
            |key: &str, fallback: bool| raw.get(key).and_then(Value::as_bool).unwrap_or(fallback);
        Self {
            theme: raw
                .get("theme")
                .and_then(Value::as_str)
                .filter(|t| THEMES.contains(t))
                .map_or(d.theme, str::to_owned),
            notify_login: flag("notifyLogin", d.notify_login),
            notify_services: flag("notifyServices", d.notify_services),
            refresh_on_start: flag("refreshOnStart", d.refresh_on_start),
        }
    }

    /// Return an error for a theme outside the known list.
    pub fn check(&self) -> Result<(), String> {
        if THEMES.contains(&self.theme.as_str()) {
            Ok(())
        } else {
            Err(format!("unknown theme: {}", self.theme))
        }
    }
}

/// File that holds the settings.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("settings.json"),
        }
    }

    /// Read the settings; a missing or unreadable file gives the defaults.
    pub fn load(&self) -> Settings {
        fs::read(&self.path)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .map(|v| Settings::from_value(&v))
            .unwrap_or_default()
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        atomic_file::write(
            &self.path,
            &serde_json::to_vec_pretty(settings).map_err(io::Error::other)?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_store(name: &str) -> (PathBuf, SettingsStore) {
        let dir =
            std::env::temp_dir().join(format!("ziti-settings-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = SettingsStore::new(&dir);
        (dir, store)
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_dir, store) = temp_store("missing");
        assert_eq!(store.load(), Settings::default());
    }

    #[test]
    fn saved_settings_load_again() {
        let (dir, store) = temp_store("roundtrip");
        let s = Settings {
            theme: "dark".into(),
            notify_login: true,
            notify_services: false,
            refresh_on_start: true,
        };
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_file_gives_defaults() {
        let (dir, store) = temp_store("broken");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), b"not json").unwrap();
        assert_eq!(store.load(), Settings::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_fields_take_their_default_and_valid_ones_stay() {
        let s = Settings::from_value(
            &json!({ "theme": "pink", "notifyLogin": "no", "notifyServices": false }),
        );
        assert_eq!(
            s,
            Settings {
                notify_services: false,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn unknown_theme_is_rejected_on_save() {
        let s = Settings {
            theme: "pink".into(),
            ..Settings::default()
        };
        assert!(s.check().is_err());
        assert!(Settings::default().check().is_ok());
    }
}
