//! Atomic file replacement for the state files of the app.
//!
//! The content goes to a temporary file next to the target first and then
//! replaces the target with one rename. A crash or a full disk leaves either
//! the old or the new file, never a truncated one.

use std::fs;
use std::io;
use std::path::Path;

/// Write `content` to `path` through a temporary file and a rename; create
/// the parent directory when it is missing.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    if let Err(e) = fs::write(tmp, content).and_then(|()| fs::rename(tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = std::env::temp_dir().join(format!("ziti-atomic-test-{}", std::process::id()));
        let path = dir.join("sub").join("state.json");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert!(!dir.join("sub").join("state.json.tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
