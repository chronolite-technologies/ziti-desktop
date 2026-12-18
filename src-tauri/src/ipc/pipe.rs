//! Named pipe transport of the `ziti-edge-tunnel` sockets on Windows.
//!
//! Any local user can create a pipe with the daemon's name while the daemon
//! is stopped. [`connect`] therefore accepts only a pipe whose owner is
//! LocalSystem (the account of the tunnel service) or the Administrators
//! group, and opens it at identification level, so the pipe server cannot
//! act as the user.

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{LocalFree, ERROR_PIPE_BUSY, ERROR_SUCCESS};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows_sys::Win32::Security::{
    IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID,
};
use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;

use super::client::IpcError;

/// Pause between two attempts while all pipe instances are in use.
const BUSY_WAIT: Duration = Duration::from_millis(50);

/// Open `pipe` for one exchange and check its owner. Retries while all
/// instances are busy, until `deadline`.
pub fn connect(pipe: &Path, deadline: Instant) -> Result<File, IpcError> {
    let file = loop {
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(pipe);
        match opened {
            Ok(file) => break file,
            Err(e)
                if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(BUSY_WAIT)
            }
            Err(e) => return Err(e.into()),
        }
    };
    verify_owner(&file)?;
    Ok(file)
}

/// Reject a pipe that is not owned by LocalSystem or the Administrators group.
fn verify_owner(pipe: &File) -> Result<(), IpcError> {
    let mut owner: PSID = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: the handle is open for the lifetime of `pipe`; `owner` points
    // into `descriptor`, which is freed after the last use of `owner`.
    let trusted = unsafe {
        let rc = GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        );
        if rc != ERROR_SUCCESS {
            return Err(std::io::Error::from_raw_os_error(rc as i32).into());
        }
        let trusted = !owner.is_null()
            && (IsWellKnownSid(owner, WinLocalSystemSid) != 0
                || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0);
        LocalFree(descriptor);
        trusted
    };
    if trusted {
        Ok(())
    } else {
        Err(IpcError::Untrusted(
            "pipe is not owned by LocalSystem or the Administrators group".into(),
        ))
    }
}
