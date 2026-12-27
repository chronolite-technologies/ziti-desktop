//! End-to-end tests against a real `ziti-edge-tunnel` on Windows.
//!
//! Ignored by default. `scripts/e2e/run-windows.ps1` starts the daemon from an
//! elevated shell, then runs `cargo test -- --ignored e2e_windows_`. The tests
//! use the default pipe names, so they check the pipe client, its owner check
//! and the event pipe against the real service.

use super::client::{connect_events, Client, DEFAULT_COMMAND_SOCKET};
use super::events::DEFAULT_EVENT_SOCKET;
use std::io::Read;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(60);

#[test]
#[ignore]
fn e2e_windows_status_over_the_command_pipe() {
    let client = Client::new(DEFAULT_COMMAND_SOCKET);
    let deadline = Instant::now() + WAIT;
    let status = loop {
        match client.status() {
            Ok(status) => break status,
            Err(e) if Instant::now() < deadline => {
                eprintln!("daemon not ready: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(e) => panic!("no status over the command pipe: {e}"),
        }
    };
    assert!(
        status.identities.is_empty(),
        "the test daemon has no identities"
    );
    client
        .list_identities()
        .expect("identity list over the pipe");
}

#[test]
#[ignore]
fn e2e_windows_event_pipe_sends_the_first_event() {
    // The daemon may not have the next pipe instance ready yet; retry like
    // the command pipe test.
    let deadline = Instant::now() + WAIT;
    let mut stream = loop {
        match connect_events(Path::new(DEFAULT_EVENT_SOCKET)) {
            Ok(stream) => break stream,
            Err(e) if Instant::now() < deadline => {
                eprintln!("event pipe not ready: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(e) => panic!("no event pipe: {e}"),
        }
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let _ = tx.send(stream.read(&mut buf).map(|n| buf[..n].to_vec()));
    });
    let first = rx
        .recv_timeout(WAIT)
        .expect("an event within the wait")
        .expect("read from the event pipe");
    let text = String::from_utf8_lossy(&first);
    assert!(text.trim_start().starts_with('{'), "event is JSON: {text}");
}
