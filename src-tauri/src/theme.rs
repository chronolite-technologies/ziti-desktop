//! System colour scheme from the desktop portal
//! (`org.freedesktop.appearance` `color-scheme`). WebKitGTK does not report
//! the GNOME dark setting through `prefers-color-scheme`, so the window asks
//! the backend.

/// Map the portal value to dark mode: 1 means "prefer dark", 0 "no
/// preference" and 2 "prefer light".
#[cfg_attr(not(target_os = "linux"), allow(dead_code))] // the portal exists only on Linux
pub fn is_dark(color_scheme: u32) -> bool {
    color_scheme == 1
}

#[cfg(target_os = "linux")]
mod portal {
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::OwnedValue;

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    fn proxy(conn: &Connection) -> zbus::Result<Proxy<'_>> {
        Proxy::new(
            conn,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )
    }

    /// Read the colour scheme, or `None` without a portal.
    pub fn read() -> Option<u32> {
        let conn = Connection::session().ok()?;
        let value: OwnedValue = proxy(&conn).ok()?.call("ReadOne", &(NAMESPACE, KEY)).ok()?;
        u32::try_from(value).ok()
    }

    /// Call `on_change` for each change of the colour scheme until the
    /// session bus closes.
    pub fn watch(on_change: impl Fn(u32)) -> zbus::Result<()> {
        let conn = Connection::session()?;
        let proxy = proxy(&conn)?;
        for message in proxy.receive_signal("SettingChanged")? {
            let (namespace, key, value): (String, String, OwnedValue) =
                message.body().deserialize()?;
            if namespace == NAMESPACE && key == KEY {
                if let Ok(scheme) = u32::try_from(value) {
                    on_change(scheme);
                }
            }
        }
        Ok(())
    }
}

/// Return true for a dark system scheme, `None` when it is unknown.
pub fn system_dark() -> Option<bool> {
    #[cfg(target_os = "linux")]
    return portal::read().map(is_dark);
    #[cfg(not(target_os = "linux"))]
    None
}

/// Call `on_change` with the dark flag on each change of the system scheme.
pub fn watch_system_dark(on_change: impl Fn(bool)) {
    #[cfg(target_os = "linux")]
    let _ = portal::watch(|scheme| on_change(is_dark(scheme)));
    #[cfg(not(target_os = "linux"))]
    let _ = on_change;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_prefer_dark_is_dark() {
        assert!(is_dark(1));
        assert!(!is_dark(0));
        assert!(!is_dark(2));
    }
}
