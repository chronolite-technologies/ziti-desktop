//! Login page in a new window of the default browser.
//!
//! On Linux the app reads the `Exec` line of the default browser's desktop
//! entry and starts it with `--new-window`, so the login page does not land
//! as a tab among restored ones. Firefox and the Chromium family accept that
//! flag. Any other browser, any lookup failure and other systems use the
//! normal URL opener.

/// Browser families that accept `--new-window <url>`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const NEW_WINDOW_BROWSERS: [&str; 9] = [
    "firefox",
    "librewolf",
    "chrome",
    "chromium",
    "brave",
    "msedge",
    "microsoft-edge",
    "vivaldi",
    "opera",
];

/// Split a desktop entry `Exec` value into arguments: drop field codes
/// (`%u`, `%U`, ...) and the Flatpak file forwarding markers (`@@`, `@@u`),
/// keep double-quoted arguments whole.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn exec_args(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in exec.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args.retain(|a| !(a.len() == 2 && a.starts_with('%') || a == "@@" || a == "@@u"));
    args
}

/// Command that opens `url` in a new browser window, from the `Exec` value of
/// the default browser, or None for a browser outside `NEW_WINDOW_BROWSERS`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn new_window_command(exec: &str, url: &str) -> Option<Vec<String>> {
    let mut args = exec_args(exec);
    let known = args.iter().any(|a| {
        let name = a.rsplit('/').next().unwrap_or(a).to_lowercase();
        NEW_WINDOW_BROWSERS.iter().any(|b| name.contains(b))
    });
    if !known || args.is_empty() {
        return None;
    }
    args.push("--new-window".into());
    args.push(url.into());
    Some(args)
}

#[cfg(target_os = "linux")]
mod desktop {
    use std::path::PathBuf;
    use std::process::Command;

    /// Desktop entry id of the default browser, e.g. `firefox.desktop`.
    fn default_browser_id() -> Option<String> {
        let out = Command::new("xdg-settings")
            .args(["get", "default-web-browser"])
            .output()
            .ok()?;
        let id = String::from_utf8(out.stdout).ok()?.trim().to_owned();
        (out.status.success() && id.ends_with(".desktop") && !id.contains('/')).then_some(id)
    }

    /// Directories that hold desktop entries, in XDG lookup order.
    fn application_dirs() -> Vec<PathBuf> {
        let home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
        let system = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        home.into_iter()
            .chain(system.split(':').map(PathBuf::from))
            .map(|d| d.join("applications"))
            .collect()
    }

    /// `Exec` value of the main section of a desktop entry.
    fn exec_line(entry: &str) -> Option<String> {
        let mut main = false;
        for line in entry.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                main = line == "[Desktop Entry]";
            } else if main {
                if let Some(exec) = line.strip_prefix("Exec=") {
                    return Some(exec.to_owned());
                }
            }
        }
        None
    }

    /// `Exec` value of the default browser, if it can be found.
    pub fn default_browser_exec() -> Option<String> {
        let id = default_browser_id()?;
        application_dirs()
            .iter()
            .find_map(|dir| std::fs::read_to_string(dir.join(&id)).ok())
            .and_then(|entry| exec_line(&entry))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn exec_comes_from_the_main_section() {
            let entry = "[Desktop Entry]\nName=Firefox\nExec=firefox %u\n\n[Desktop Action new-private-window]\nExec=firefox --private-window %u\n";
            assert_eq!(exec_line(entry).as_deref(), Some("firefox %u"));
        }
    }
}

/// Open `url` in a new window of the default browser. Return false when the
/// caller must use the normal URL opener.
pub fn open_in_new_window(url: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Some(args) =
            desktop::default_browser_exec().and_then(|exec| new_window_command(&exec, url))
        else {
            return false;
        };
        std::process::Command::new(&args[0])
            .args(&args[1..])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = url;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://idp.example/auth?state=s";

    #[test]
    fn firefox_gets_a_new_window_and_loses_the_field_code() {
        assert_eq!(
            new_window_command("/usr/lib64/firefox/firefox %u", URL),
            Some(vec![
                "/usr/lib64/firefox/firefox".into(),
                "--new-window".into(),
                URL.into(),
            ])
        );
    }

    #[test]
    fn flatpak_browser_keeps_its_run_arguments() {
        let exec = "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=chromium --file-forwarding org.chromium.Chromium @@u %U @@";
        let args = new_window_command(exec, URL).unwrap();
        assert_eq!(args[0], "/usr/bin/flatpak");
        assert_eq!(
            &args[args.len() - 3..],
            ["org.chromium.Chromium", "--new-window", URL]
        );
    }

    #[test]
    fn quoted_program_path_stays_one_argument() {
        let args = new_window_command("\"/opt/brave browser/brave\" %U", URL).unwrap();
        assert_eq!(args[0], "/opt/brave browser/brave");
    }

    #[test]
    fn unknown_browser_uses_the_normal_opener() {
        assert_eq!(new_window_command("epiphany %u", URL), None);
        assert_eq!(new_window_command("", URL), None);
    }
}
