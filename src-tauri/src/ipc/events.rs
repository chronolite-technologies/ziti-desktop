//! Reader of the `ziti-edge-tunnel` event socket and mapping of events to
//! desktop notices.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::model::Event;

/// Default event socket on Linux and macOS (`ziti-edge-tunnel.c:162-170`).
#[cfg(unix)]
pub const DEFAULT_EVENT_SOCKET: &str = "/tmp/.ziti/ziti-edge-tunnel-event.sock";
/// Default event pipe on Windows (`ziti-edge-tunnel.c:162-170`).
#[cfg(windows)]
pub const DEFAULT_EVENT_SOCKET: &str = r"\\.\pipe\ziti-edge-tunnel-event.sock";

/// Upper bound of one event line; longer lines are skipped.
const MAX_EVENT_BYTES: usize = 1024 * 1024;

/// Longest service or identity name shown in a notice, in characters.
const MAX_NAME_CHARS: usize = 64;

/// Most service changes listed in one notice; the rest is counted.
const MAX_LISTED_CHANGES: usize = 5;

/// Kind of a desktop notification; the user can switch off each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    LoginExpired,
    ServicesChanged,
}

/// Switches for each notice kind, shared between the event thread and the
/// window commands. Both kinds start switched on.
pub struct NoticePrefs {
    login: AtomicBool,
    services: AtomicBool,
}

impl NoticePrefs {
    pub const fn new() -> Self {
        Self {
            login: AtomicBool::new(true),
            services: AtomicBool::new(true),
        }
    }

    pub fn set(&self, login: bool, services: bool) {
        self.login.store(login, Ordering::Relaxed);
        self.services.store(services, Ordering::Relaxed);
    }

    /// Return true when notices of `kind` are switched on.
    pub fn allows(&self, kind: NoticeKind) -> bool {
        match kind {
            NoticeKind::LoginExpired => self.login.load(Ordering::Relaxed),
            NoticeKind::ServicesChanged => self.services.load(Ordering::Relaxed),
        }
    }
}

/// Text of one desktop notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: String,
    pub body: String,
}

/// Map an event to a notice, or `None` for events the user need not see.
pub fn notice_for(event: &Event) -> Option<Notice> {
    let identity = identity_name(event.identifier.as_deref());
    if event.needs_ext_login() {
        return Some(Notice {
            kind: NoticeKind::LoginExpired,
            title: "Login expired".into(),
            body: format!(
                "{identity}: external login expired, services are paused until the next login."
            ),
        });
    }
    if event.op == "bulkservice" {
        let total = event.added_services.len() + event.removed_services.len();
        let mut changes: Vec<String> = event
            .added_services
            .iter()
            .map(|s| format!("+{}", clean(&s.name)))
            .chain(
                event
                    .removed_services
                    .iter()
                    .map(|s| format!("-{}", clean(&s.name))),
            )
            .take(MAX_LISTED_CHANGES)
            .collect();
        if total > MAX_LISTED_CHANGES {
            changes.push(format!("+{} more", total - MAX_LISTED_CHANGES));
        }
        if !changes.is_empty() {
            return Some(Notice {
                kind: NoticeKind::ServicesChanged,
                title: "Services changed".into(),
                body: format!("{identity}: {}", changes.join(", ")),
            });
        }
    }
    None
}

/// Return the file stem of an identity path, the name the daemon shows.
fn identity_name(identifier: Option<&str>) -> String {
    let path = std::path::Path::new(identifier.unwrap_or("unknown identity"));
    clean(
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown identity"),
    )
}

/// Make a daemon-supplied name safe for a notification body: drop control
/// characters, cap the length and escape the markup characters that some
/// notification servers interpret (`&`, `<`, `>`).
fn clean(name: &str) -> String {
    let mut chars = name.chars().filter(|c| !c.is_control());
    let mut out = String::new();
    for c in chars.by_ref().take(MAX_NAME_CHARS) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    if chars.next().is_some() {
        out.push_str("...");
    }
    out
}

/// Return true for events that can change what the window shows. Metrics
/// events arrive often and change nothing there.
pub fn changes_view(event: &Event) -> bool {
    event.op != "metrics"
}

/// Rate limit per key: `allow` passes a key at most once per `gap`.
pub struct Throttle {
    gap: Duration,
    last: HashMap<String, Instant>,
}

impl Throttle {
    pub fn new(gap: Duration) -> Self {
        Self {
            gap,
            last: HashMap::new(),
        }
    }

    /// Record `key` at `now` and return true when its last pass is at least
    /// `gap` ago.
    pub fn allow(&mut self, key: &str, now: Instant) -> bool {
        match self.last.get(key) {
            Some(t) if now.duration_since(*t) < self.gap => false,
            _ => {
                self.last.insert(key.to_owned(), now);
                true
            }
        }
    }
}

/// Read newline-terminated events until end of stream and pass each parsed
/// event to `on_event`. Lines that do not parse or exceed the limit are skipped.
pub fn read_events(reader: impl Read, mut on_event: impl FnMut(Event)) -> std::io::Result<()> {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = (&mut reader)
            .take(MAX_EVENT_BYTES as u64 + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if !line.ends_with(b"\n") {
            if n > MAX_EVENT_BYTES {
                // Drop the rest of the oversized line.
                reader.skip_until(b'\n')?;
                continue;
            }
            // Last line without newline: still an event.
        }
        if let Ok(event) = serde_json::from_slice::<Event>(&line) {
            on_event(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Event {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn expired_login_gives_notice_with_identity_name() {
        let ev = parse(
            r#"{"Op":"identity","Action":"needs_ext_login","Identifier":"/ids/ops-user.json"}"#,
        );
        let notice = notice_for(&ev).unwrap();
        assert_eq!(notice.title, "Login expired");
        assert!(notice.body.contains("ops-user"), "{}", notice.body);
    }

    #[test]
    fn service_changes_list_added_and_removed_names() {
        let ev = parse(
            r#"{"Op":"bulkservice","Action":"updated","Identifier":"/ids/a.json",
                "AddedServices":[{"Name":"gitea"}],"RemovedServices":[{"Name":"old-wiki"}]}"#,
        );
        let notice = notice_for(&ev).unwrap();
        assert_eq!(notice.title, "Services changed");
        assert!(
            notice.body.contains("+gitea") && notice.body.contains("-old-wiki"),
            "{}",
            notice.body
        );
    }

    #[test]
    fn empty_service_update_and_other_events_give_no_notice() {
        assert!(notice_for(&parse(r#"{"Op":"bulkservice","Action":"updated"}"#)).is_none());
        assert!(notice_for(&parse(r#"{"Op":"metrics"}"#)).is_none());
    }

    #[test]
    fn reader_skips_garbage_and_oversized_lines() {
        let big = format!("{{\"Op\":\"{}\"}}\n", "x".repeat(MAX_EVENT_BYTES));
        let input = format!("not json\n{big}{{\"Op\":\"identity\",\"Action\":\"needs_ext_login\"}}\n{{\"Op\":\"metrics\"}}\n");
        let mut ops = Vec::new();
        read_events(input.as_bytes(), |e| ops.push(e.op)).unwrap();
        assert_eq!(ops, vec!["identity", "metrics"]);
    }

    #[test]
    fn notice_escapes_markup_and_drops_control_characters() {
        let ev = parse(
            r#"{"Op":"bulkservice","Action":"updated","Identifier":"/ids/a.json",
                "AddedServices":[{"Name":"<a href=\"x\">login</a>\u0007&"}]}"#,
        );
        let body = notice_for(&ev).unwrap().body;
        assert_eq!(body, "a: +&lt;a href=\"x\"&gt;login&lt;/a&gt;&amp;");
    }

    #[test]
    fn long_names_are_cut() {
        let name = "n".repeat(500);
        assert_eq!(clean(&name), format!("{}...", "n".repeat(MAX_NAME_CHARS)));
    }

    #[test]
    fn notice_lists_at_most_five_changes() {
        let added: Vec<String> = (0..8).map(|n| format!(r#"{{"Name":"s{n}"}}"#)).collect();
        let line = format!(
            r#"{{"Op":"bulkservice","Identifier":"/ids/a.json","AddedServices":[{}]}}"#,
            added.join(",")
        );
        let body = notice_for(&parse(&line)).unwrap().body;
        assert_eq!(body, "a: +s0, +s1, +s2, +s3, +s4, +3 more");
    }

    #[test]
    fn metrics_events_do_not_change_the_view() {
        assert!(!changes_view(&parse(r#"{"Op":"metrics"}"#)));
        assert!(changes_view(&parse(r#"{"Op":"bulkservice"}"#)));
    }

    #[test]
    fn throttle_passes_each_key_once_per_gap() {
        let mut throttle = Throttle::new(Duration::from_secs(1));
        let t0 = Instant::now();
        assert!(throttle.allow("a", t0));
        assert!(!throttle.allow("a", t0 + Duration::from_millis(500)));
        assert!(throttle.allow("b", t0 + Duration::from_millis(500)));
        assert!(throttle.allow("a", t0 + Duration::from_secs(1)));
    }

    #[test]
    fn notice_prefs_switch_each_kind() {
        let prefs = NoticePrefs::new();
        assert!(
            prefs.allows(NoticeKind::LoginExpired) && prefs.allows(NoticeKind::ServicesChanged)
        );
        prefs.set(true, false);
        assert!(prefs.allows(NoticeKind::LoginExpired));
        assert!(!prefs.allows(NoticeKind::ServicesChanged));
    }
}
