//! Client of the `ziti-edge-tunnel` command socket.
//!
//! The client sends only the commands of [`Request`]; there is no generic
//! passthrough. Each request opens one connection, writes one JSON object and
//! reads one newline-terminated JSON reply.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use super::expiry::{self, LoginExpiry};
use super::model::{IdentityInfo, IdentityList, Reply, TunnelStatus};

/// Default command socket on Linux and macOS (`ziti-edge-tunnel.c:162-170`).
#[cfg(unix)]
pub const DEFAULT_COMMAND_SOCKET: &str = "/tmp/.ziti/ziti-edge-tunnel.sock";
/// Default command pipe on Windows (`ziti-edge-tunnel.c:162-170`).
#[cfg(windows)]
pub const DEFAULT_COMMAND_SOCKET: &str = r"\\.\pipe\ziti-edge-tunnel.sock";

const TIMEOUT: Duration = Duration::from_secs(10);
/// Upper bound of one reply line; a status with many identities stays far below it.
const MAX_REPLY_BYTES: u64 = 4 * 1024 * 1024;

/// Fixed set of daemon commands the app may send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Status,
    ListIdentities,
    ExternalAuth {
        identifier: String,
        provider: Option<String>,
    },
    IdentityOnOff {
        identifier: String,
        on: bool,
    },
    RemoveIdentity {
        identifier: String,
    },
    /// Diagnostic dump of one identity; only its expiry lines are used.
    ZitiDump {
        identifier: String,
    },
    /// Enroll a one-time token; the daemon writes `<file_name>.json` into its identity directory.
    AddIdentity {
        file_name: String,
        jwt: String,
    },
    /// Start a TOTP enrollment; the reply holds the provisioning URL.
    EnableMfa {
        identifier: String,
    },
    /// Confirm a TOTP enrollment with the first code.
    VerifyMfa {
        identifier: String,
        code: String,
    },
    /// Send a TOTP or recovery code for a login or a posture check.
    SubmitMfa {
        identifier: String,
        code: String,
    },
    /// Report a wake from sleep or a screen unlock, so MFA posture checks
    /// with `--wake` or `--unlock` ask for a new code.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))] // only the logind watcher sends it
    StatusChange {
        woke: bool,
        unlocked: bool,
    },
}

impl Request {
    /// Build the JSON envelope `{"Command": ..., "Data": ...}`.
    pub fn to_json(&self) -> Value {
        match self {
            Request::Status => json!({"Command": "Status"}),
            Request::ListIdentities => json!({"Command": "ListIdentities"}),
            Request::ExternalAuth {
                identifier,
                provider,
            } => {
                let mut data = json!({"Identifier": identifier});
                if let Some(provider) = provider {
                    data["Provider"] = json!(provider);
                }
                json!({"Command": "ExternalAuth", "Data": data})
            }
            Request::IdentityOnOff { identifier, on } => json!({
                "Command": "IdentityOnOff",
                "Data": {"Identifier": identifier, "OnOff": on},
            }),
            Request::RemoveIdentity { identifier } => json!({
                "Command": "RemoveIdentity",
                "Data": {"Identifier": identifier},
            }),
            Request::ZitiDump { identifier } => json!({
                "Command": "ZitiDump",
                "Data": {"Identifier": identifier},
            }),
            Request::AddIdentity { file_name, jwt } => json!({
                "Command": "AddIdentity",
                "Data": {"IdentityFilename": file_name, "JwtContent": jwt},
            }),
            Request::EnableMfa { identifier } => json!({
                "Command": "EnableMFA",
                "Data": {"Identifier": identifier},
            }),
            Request::VerifyMfa { identifier, code } => json!({
                "Command": "VerifyMFA",
                "Data": {"Identifier": identifier, "Code": code},
            }),
            Request::SubmitMfa { identifier, code } => json!({
                "Command": "SubmitMFA",
                "Data": {"Identifier": identifier, "Code": code},
            }),
            Request::StatusChange { woke, unlocked } => json!({
                "Command": "StatusChange",
                "Data": {"Woke": woke, "Unlocked": unlocked},
            }),
        }
    }
}

#[derive(Debug)]
pub enum IpcError {
    Io(std::io::Error),
    Protocol(String),
    Daemon(String),
    Untrusted(String),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::Io(e) => write!(f, "tunnel socket not reachable: {e}"),
            IpcError::Protocol(e) => write!(f, "unexpected reply from tunnel: {e}"),
            IpcError::Daemon(e) => write!(f, "tunnel rejected the command: {e}"),
            IpcError::Untrusted(e) => write!(f, "tunnel socket not trusted: {e}"),
        }
    }
}

impl From<std::io::Error> for IpcError {
    fn from(e: std::io::Error) -> Self {
        IpcError::Io(e)
    }
}

/// Service account of the packaged daemon (`User=ziti` in `ziti-edge-tunnel.service`).
const DAEMON_USER: &str = "ziti";

pub struct Client {
    socket: PathBuf,
    /// Owners the socket and its directory may have, see [`daemon_uids`].
    #[cfg_attr(windows, allow(dead_code))]
    trusted_uids: Vec<u32>,
}

impl Client {
    pub fn new(socket: impl AsRef<Path>) -> Self {
        Self {
            socket: socket.as_ref().to_path_buf(),
            trusted_uids: daemon_uids(),
        }
    }

    #[cfg(test)]
    #[cfg_attr(not(unix), allow(dead_code))] // the Windows pipe checks no uid
    pub(crate) fn with_trusted_uids(mut self, uids: Vec<u32>) -> Self {
        self.trusted_uids = uids;
        self
    }

    /// Send one request and return the `Data` field of a successful reply.
    #[cfg(unix)]
    pub fn send(&self, request: &Request) -> Result<Value, IpcError> {
        verify_socket_owner(&self.socket, &self.trusted_uids)?;
        let mut stream = std::os::unix::net::UnixStream::connect(&self.socket)?;
        verify_peer(&stream, &self.trusted_uids)?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let mut payload = request.to_json().to_string();
        payload.push('\n');
        stream.write_all(payload.as_bytes())?;
        let reader = Deadline {
            stream,
            until: std::time::Instant::now() + TIMEOUT,
        };
        read_reply(std::io::Read::take(reader, MAX_REPLY_BYTES))
    }

    /// Send one request over the named pipe and return the `Data` field of a
    /// successful reply.
    ///
    /// Pipe reads have no timeout, so the exchange runs on a worker thread.
    /// After `TIMEOUT` the call fails; the worker ends when the daemon closes
    /// the pipe.
    #[cfg(windows)]
    pub fn send(&self, request: &Request) -> Result<Value, IpcError> {
        use std::io::Read;
        let mut pipe = super::pipe::connect(&self.socket, std::time::Instant::now() + TIMEOUT)?;
        let mut payload = request.to_json().to_string();
        payload.push('\n');
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let reply = pipe
                .write_all(payload.as_bytes())
                .map_err(IpcError::from)
                .and_then(|()| read_reply((&pipe).take(MAX_REPLY_BYTES)));
            let _ = done.send(reply);
        });
        result
            .recv_timeout(TIMEOUT)
            .unwrap_or_else(|_| Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into()))
    }

    pub fn status(&self) -> Result<TunnelStatus, IpcError> {
        let data = self.send(&Request::Status)?;
        serde_json::from_value(data).map_err(|e| IpcError::Protocol(e.to_string()))
    }

    /// Authentication state per identity. Daemons before the `AuthState` field
    /// (upstream after v1.22.1) return entries without it.
    pub fn list_identities(&self) -> Result<Vec<IdentityInfo>, IpcError> {
        let data = self.send(&Request::ListIdentities)?;
        serde_json::from_value::<IdentityList>(data)
            .map(|l| l.identities)
            .map_err(|e| IpcError::Protocol(e.to_string()))
    }

    /// Expiry of the external login of one identity, parsed from `ZitiDump`.
    /// `None` when the daemon has no dump for it or the text has no expiry
    /// lines. The dump text is dropped after parsing.
    pub fn login_expiry(&self, identifier: &str) -> Result<Option<LoginExpiry>, IpcError> {
        let data = self.send(&Request::ZitiDump {
            identifier: identifier.into(),
        })?;
        let parsed = data
            .get("Dumps")
            .and_then(|d| d.get(identifier))
            .and_then(Value::as_str)
            .map(expiry::parse)
            .filter(|e| e.access.is_some() || e.refresh.is_some());
        Ok(parsed)
    }

    /// Start an external login and return the login URL of the identity provider.
    /// Without a provider the daemon uses the signer the controller asked for.
    pub fn external_auth(
        &self,
        identifier: &str,
        provider: Option<&str>,
    ) -> Result<String, IpcError> {
        let data = self.send(&Request::ExternalAuth {
            identifier: identifier.into(),
            provider: provider.map(str::to_owned),
        })?;
        data.get("url")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| IpcError::Protocol("reply holds no login url".into()))
    }
}

/// Connect to the event socket of the daemon after the same owner checks as
/// [`Client::send`].
#[cfg(unix)]
pub fn connect_events(socket: &Path) -> Result<impl std::io::Read, IpcError> {
    let trusted_uids = daemon_uids();
    verify_socket_owner(socket, &trusted_uids)?;
    let stream = std::os::unix::net::UnixStream::connect(socket)?;
    verify_peer(&stream, &trusted_uids)?;
    Ok(stream)
}

/// Connect to the event pipe of the daemon after the owner check of
/// [`Client::send`].
#[cfg(windows)]
pub fn connect_events(socket: &Path) -> Result<impl std::io::Read, IpcError> {
    super::pipe::connect(socket, std::time::Instant::now() + TIMEOUT)
}

/// Return the uids a daemon socket may belong to: root, and the daemon
/// service account when `/etc/passwd` lists it.
pub fn daemon_uids() -> Vec<u32> {
    let mut uids = vec![0];
    if let Some(uid) = std::fs::read_to_string("/etc/passwd")
        .ok()
        .and_then(|p| uid_of(&p, DAEMON_USER))
    {
        uids.push(uid);
    }
    uids
}

/// Return the uid of `user` from passwd-format text.
fn uid_of(passwd: &str, user: &str) -> Option<u32> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        (fields.next()? == user).then_some(())?;
        fields.nth(1)?.parse().ok()
    })
}

/// Reject a socket that another user than the trusted uids could have placed.
///
/// `/tmp/.ziti` lies in a world-writable directory, so any local user could
/// create it before the daemon starts. The socket and its directory must
/// belong to one of `trusted_uids` and must not be writable by other users.
#[cfg(unix)]
pub(crate) fn verify_socket_owner(socket: &Path, trusted_uids: &[u32]) -> Result<(), IpcError> {
    use std::os::unix::fs::MetadataExt;
    let dir = socket
        .parent()
        .ok_or_else(|| IpcError::Untrusted("socket path has no directory".into()))?;
    for path in [dir, socket] {
        let meta = std::fs::symlink_metadata(path)?;
        if !trusted_uids.contains(&meta.uid()) {
            return Err(IpcError::Untrusted(format!(
                "{} is owned by uid {}, expected one of {trusted_uids:?}",
                path.display(),
                meta.uid()
            )));
        }
        if path == dir && meta.mode() & 0o022 != 0 {
            return Err(IpcError::Untrusted(format!(
                "{} is writable by group or other users",
                path.display()
            )));
        }
    }
    Ok(())
}

/// Check the uid of the process on the other end of a connected socket
/// (`SO_PEERCRED`). This closes the gap between the path check in
/// `verify_socket_owner` and the connect. Other Unix systems rely on the path
/// check alone.
#[cfg(target_os = "linux")]
pub(crate) fn verify_peer(
    stream: &std::os::unix::net::UnixStream,
    trusted_uids: &[u32],
) -> Result<(), IpcError> {
    let uid = rustix::net::sockopt::socket_peercred(stream)
        .map_err(std::io::Error::from)?
        .uid
        .as_raw();
    if trusted_uids.contains(&uid) {
        Ok(())
    } else {
        Err(IpcError::Untrusted(format!(
            "socket peer runs as uid {uid}, expected one of {trusted_uids:?}"
        )))
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn verify_peer(
    _stream: &std::os::unix::net::UnixStream,
    _trusted_uids: &[u32],
) -> Result<(), IpcError> {
    Ok(())
}

/// Reader with one deadline for the whole reply, so a peer that sends single
/// bytes slowly cannot hold the thread longer than the deadline.
#[cfg(unix)]
struct Deadline {
    stream: std::os::unix::net::UnixStream,
    until: std::time::Instant,
}

#[cfg(unix)]
impl std::io::Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self
            .until
            .saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

/// Read one newline-terminated reply from a size-limited reader.
fn read_reply(reader: impl std::io::Read) -> Result<Value, IpcError> {
    let mut line = String::new();
    BufReader::new(reader).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(IpcError::Protocol(
            "reply incomplete or larger than the limit".into(),
        ));
    }
    parse_reply(&line)
}

/// Parse one reply line into its `Data` field.
fn parse_reply(line: &str) -> Result<Value, IpcError> {
    let reply: Reply =
        serde_json::from_str(line.trim()).map_err(|e| IpcError::Protocol(e.to_string()))?;
    if reply.success {
        Ok(reply.data.unwrap_or(Value::Null))
    } else {
        Err(IpcError::Daemon(reply.error.unwrap_or_else(|| {
            format!("code {}", reply.code.unwrap_or(-1))
        })))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;

    fn own_uid(dir: &tempdir::Dir) -> u32 {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(dir.path()).unwrap().uid()
    }

    fn client(dir: &tempdir::Dir) -> Client {
        Client::new(dir.path().join("cmd.sock")).with_trusted_uids(vec![own_uid(dir)])
    }

    fn fake_daemon(reply: &'static str) -> (tempdir::Dir, thread::JoinHandle<String>) {
        let dir = tempdir::Dir::new();
        let path = dir.path().join("cmd.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut writer = stream;
            writer.write_all(reply.as_bytes()).unwrap();
            writer.write_all(b"\n").unwrap();
            request
        });
        (dir, handle)
    }

    #[test]
    fn status_request_envelope() {
        assert_eq!(Request::Status.to_json(), json!({"Command": "Status"}));
    }

    #[test]
    fn external_auth_request_envelope() {
        let req = Request::ExternalAuth {
            identifier: "/ids/a.json".into(),
            provider: Some("idp".into()),
        };
        assert_eq!(
            req.to_json(),
            json!({"Command": "ExternalAuth", "Data": {"Identifier": "/ids/a.json", "Provider": "idp"}})
        );
    }

    #[test]
    fn external_auth_request_without_provider_omits_the_field() {
        let req = Request::ExternalAuth {
            identifier: "/ids/a.json".into(),
            provider: None,
        };
        assert_eq!(
            req.to_json(),
            json!({"Command": "ExternalAuth", "Data": {"Identifier": "/ids/a.json"}})
        );
    }

    /// Field names from `TUNNEL_STATUS_CHANGE` in `ziti_tunnel_cbs.h`.
    #[test]
    fn status_change_envelope() {
        assert_eq!(
            Request::StatusChange {
                woke: true,
                unlocked: false
            }
            .to_json(),
            json!({"Command": "StatusChange", "Data": {"Woke": true, "Unlocked": false}})
        );
    }

    /// Field names from `tunnel_identity_id`, `tunnel_verify_mfa` and
    /// `tunnel_submit_mfa` in `ziti_tunnel_cbs.h`.
    #[test]
    fn mfa_envelopes() {
        assert_eq!(
            Request::EnableMfa {
                identifier: "/a.json".into()
            }
            .to_json(),
            json!({"Command": "EnableMFA", "Data": {"Identifier": "/a.json"}})
        );
        assert_eq!(
            Request::VerifyMfa {
                identifier: "/a.json".into(),
                code: "123456".into()
            }
            .to_json(),
            json!({"Command": "VerifyMFA", "Data": {"Identifier": "/a.json", "Code": "123456"}})
        );
        assert_eq!(
            Request::SubmitMfa {
                identifier: "/a.json".into(),
                code: "123456".into()
            }
            .to_json(),
            json!({"Command": "SubmitMFA", "Data": {"Identifier": "/a.json", "Code": "123456"}})
        );
    }

    #[test]
    fn identity_management_envelopes() {
        assert_eq!(
            Request::IdentityOnOff {
                identifier: "/ids/a.json".into(),
                on: false
            }
            .to_json(),
            json!({"Command": "IdentityOnOff", "Data": {"Identifier": "/ids/a.json", "OnOff": false}})
        );
        assert_eq!(
            Request::RemoveIdentity {
                identifier: "/ids/a.json".into()
            }
            .to_json(),
            json!({"Command": "RemoveIdentity", "Data": {"Identifier": "/ids/a.json"}})
        );
        assert_eq!(
            Request::ZitiDump {
                identifier: "/ids/a.json".into()
            }
            .to_json(),
            json!({"Command": "ZitiDump", "Data": {"Identifier": "/ids/a.json"}})
        );
        assert_eq!(
            Request::AddIdentity {
                file_name: "laptop".into(),
                jwt: "a.b.c".into()
            }
            .to_json(),
            json!({"Command": "AddIdentity", "Data": {"IdentityFilename": "laptop", "JwtContent": "a.b.c"}})
        );
    }

    #[test]
    fn status_round_trip_over_socket() {
        let (dir, daemon) =
            fake_daemon(r#"{"Success":true,"Code":0,"Data":{"Active":true,"Identities":[]}}"#);
        let status = client(&dir).status().unwrap();
        assert!(status.identities.is_empty());
        let sent: Value = serde_json::from_str(&daemon.join().unwrap()).unwrap();
        assert_eq!(sent["Command"], "Status");
    }

    #[test]
    fn external_auth_returns_url() {
        let (dir, _daemon) = fake_daemon(
            r#"{"Success":true,"Code":0,"Data":{"identifier":"/ids/a.json","url":"https://idp.example/auth?x=1"}}"#,
        );
        let url = client(&dir)
            .external_auth("/ids/a.json", Some("idp"))
            .unwrap();
        assert_eq!(url, "https://idp.example/auth?x=1");
    }

    #[test]
    fn daemon_error_is_reported() {
        let (dir, _daemon) =
            fake_daemon(r#"{"Success":false,"Error":"no such identity","Code":500}"#);
        let err = client(&dir).status().unwrap_err();
        assert!(matches!(err, IpcError::Daemon(ref m) if m == "no such identity"));
    }

    #[test]
    fn missing_socket_is_io_error() {
        let dir = tempdir::Dir::new();
        let err = Client::new(dir.path().join("absent.sock"))
            .with_trusted_uids(vec![own_uid(&dir)])
            .status()
            .unwrap_err();
        assert!(matches!(err, IpcError::Io(_)));
    }

    #[test]
    fn socket_of_other_owner_is_rejected() {
        let (dir, _daemon) = fake_daemon(r#"{"Success":true,"Data":{}}"#);
        let other = own_uid(&dir).wrapping_add(1);
        let err = Client::new(dir.path().join("cmd.sock"))
            .with_trusted_uids(vec![other])
            .status()
            .unwrap_err();
        assert!(matches!(err, IpcError::Untrusted(_)));
    }

    #[test]
    fn world_writable_directory_is_rejected() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, _daemon) = fake_daemon(r#"{"Success":true,"Data":{}}"#);
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
        let err = client(&dir).status().unwrap_err();
        assert!(matches!(err, IpcError::Untrusted(_)));
    }

    #[test]
    fn oversized_reply_is_rejected() {
        let big = [b'x'; 64];
        let err = read_reply(std::io::Read::take(&big[..], 32)).unwrap_err();
        assert!(matches!(err, IpcError::Protocol(_)));
    }

    #[test]
    fn uid_of_reads_passwd_entry() {
        let passwd = "root:x:0:0::/root:/bin/bash\nzitiuser:x:5:5::/:/sbin/nologin\nziti:x:969:970::/var/lib/ziti:/sbin/nologin\n";
        assert_eq!(uid_of(passwd, "ziti"), Some(969));
        assert_eq!(uid_of(passwd, "absent"), None);
        assert_eq!(uid_of("ziti:x:notanumber:1::/:/bin/sh\n", "ziti"), None);
    }

    #[test]
    fn socket_of_any_trusted_uid_is_accepted() {
        let (dir, _daemon) =
            fake_daemon(r#"{"Success":true,"Code":0,"Data":{"Active":true,"Identities":[]}}"#);
        let own = own_uid(&dir);
        let client = Client::new(dir.path().join("cmd.sock"))
            .with_trusted_uids(vec![own.wrapping_add(1), own]);
        assert!(client.status().is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn peer_of_other_uid_is_rejected() {
        let (a, _b) = std::os::unix::net::UnixStream::pair().unwrap();
        let me = own_uid(&tempdir::Dir::new());
        assert!(verify_peer(&a, &[me]).is_ok());
        assert!(matches!(
            verify_peer(&a, &[me + 1]),
            Err(IpcError::Untrusted(_))
        ));
    }

    #[test]
    fn group_writable_directory_is_rejected() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir::Dir::new();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o770)).unwrap();
        let socket = dir.path().join("s.sock");
        let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let uid = own_uid(&dir);
        assert!(matches!(
            verify_socket_owner(&socket, &[uid]),
            Err(IpcError::Untrusted(_))
        ));
    }

    #[test]
    fn slow_reply_hits_the_overall_deadline() {
        let (mut tx, rx) = std::os::unix::net::UnixStream::pair().unwrap();
        let sender = thread::spawn(move || {
            for _ in 0..20 {
                if tx.write_all(b" ").is_err() {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(50));
            }
        });
        let start = std::time::Instant::now();
        let reader = Deadline {
            stream: rx,
            until: start + std::time::Duration::from_millis(300),
        };
        assert!(read_reply(reader).is_err());
        assert!(start.elapsed() < std::time::Duration::from_millis(600));
        drop(sender);
    }

    #[test]
    fn garbage_reply_is_protocol_error() {
        assert!(matches!(
            parse_reply("not json"),
            Err(IpcError::Protocol(_))
        ));
    }

    /// Minimal self-cleaning temporary directory for socket tests.
    mod tempdir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicU32, Ordering};

        static COUNTER: AtomicU32 = AtomicU32::new(0);

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                let n = COUNTER.fetch_add(1, Ordering::SeqCst);
                let path = std::env::temp_dir().join(format!("zd-test-{}-{n}", std::process::id()));
                std::fs::create_dir_all(&path).unwrap();
                Dir(path)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
