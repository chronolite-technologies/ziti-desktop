//! End-to-end tests against a real `ziti-edge-tunnel run-host` daemon.
//!
//! Ignored by default. `scripts/e2e/run.sh` starts a quickstart network and the
//! daemon, then runs `cargo test -- --ignored e2e_` with these variables:
//! `ZD_E2E_SOCKET` (command socket), `ZD_E2E_JWT` (one-time enrollment token file),
//! `ZD_E2E_SERVICE` (service name the identity may dial).

use super::client::{Client, Request};
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, Instant};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run scripts/e2e/run.sh"))
}

fn client() -> Client {
    let socket = env("ZD_E2E_SOCKET");
    let uid = std::fs::metadata(&socket).expect("socket exists").uid();
    Client::new(&socket).with_trusted_uids(vec![uid])
}

fn wait_for<T>(what: &str, mut probe: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[test]
#[ignore]
fn e2e_identity_lifecycle() {
    let client = client();
    let jwt = std::fs::read_to_string(env("ZD_E2E_JWT")).expect("jwt file");
    let service = env("ZD_E2E_SERVICE");

    client
        .send(&Request::AddIdentity {
            file_name: "e2e-client".into(),
            jwt: jwt.trim().into(),
        })
        .expect("enroll");

    let id = wait_for("identity with service", || {
        let status = client.status().ok()?;
        status
            .identities
            .into_iter()
            .find(|i| i.loaded && i.services.iter().any(|s| s.name == service))
    });
    assert!(id.active);
    assert!(!id.needs_ext_auth);

    client
        .send(&Request::IdentityOnOff {
            identifier: id.identifier.clone(),
            on: false,
        })
        .expect("switch off");
    wait_for("identity off", || {
        let status = client.status().ok()?;
        status
            .identities
            .iter()
            .any(|i| i.identifier == id.identifier && !i.active)
            .then_some(())
    });

    client
        .send(&Request::RemoveIdentity {
            identifier: id.identifier.clone(),
        })
        .expect("remove");
    wait_for("identity removed", || {
        let status = client.status().ok()?;
        (!status
            .identities
            .iter()
            .any(|i| i.identifier == id.identifier))
        .then_some(())
    });
}

#[test]
#[ignore]
fn e2e_rejects_unknown_provider() {
    let client = client();
    let result = client.external_auth("does-not-exist.json", Some("no-such-provider"));
    assert!(result.is_err(), "daemon accepted an unknown identity");
}
