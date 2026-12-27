//! Access to the local `ziti-edge-tunnel` daemon.

pub mod client;
#[cfg(all(test, unix))]
mod e2e;
#[cfg(all(test, windows))]
mod e2e_windows;
pub mod events;
pub mod expiry;
pub mod health;
pub mod model;
#[cfg(windows)]
mod pipe;
