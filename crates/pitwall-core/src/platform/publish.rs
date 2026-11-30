//! Publish a staged download without replacing a path that appeared
//! since it was checked. A normal rename may replace it on Unix/Windows.

use std::io;
use std::path::Path;

#[cfg(unix)]
fn paths(from: &Path, to: &Path) -> io::Result<(std::ffi::CString, std::ffi::CString)> {
    use std::os::unix::ffi::OsStrExt;
    let string = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a path contains NUL"));
    Ok((string(from)?, string(to)?))
}

#[cfg(target_os = "linux")]
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = paths(from, to)?;
    // SAFETY: both C strings live for the syscall; the flags prohibit
    // replacement even if another writer creates the destination.
    let rc = unsafe { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE) };
    if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = paths(from, to)?;
    // SAFETY: valid C strings, held through the call. RENAME_EXCL makes
    // the existence check and rename one filesystem operation.
    let rc = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(windows)]
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| -> io::Result<Vec<u16>> {
        let mut w: Vec<u16> = p.as_os_str().encode_wide().collect();
        if w.contains(&0) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "a path contains NUL")); }
        w.push(0);
        Ok(w)
    };
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: terminated UTF-16 paths remain alive. MoveFileW (without
    // MoveFileEx's replacement flag) refuses an existing destination.
    let rc = unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(from.as_ptr(), to.as_ptr()) };
    if rc != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_never_replaces_a_file_or_a_folder() {
        let t = crate::testing::TempDir::new("publish-download");
        for directory in [false, true] {
            let (from, to) = (t.path().join("staged"), t.path().join("published"));
            if directory {
                std::fs::create_dir(&from).unwrap();
                std::fs::create_dir(&to).unwrap();
            } else {
                std::fs::write(&from, b"new").unwrap();
                std::fs::write(&to, b"old").unwrap();
            }
            assert!(rename_new(&from, &to).is_err());
            assert!(from.exists());
            if directory {
                std::fs::remove_dir(&to).unwrap();
            } else {
                assert_eq!(std::fs::read(&to).unwrap(), b"old");
                std::fs::remove_file(&to).unwrap();
            }
            rename_new(&from, &to).unwrap();
            assert!(!from.exists());
            if directory { std::fs::remove_dir(&to).unwrap(); } else { std::fs::remove_file(&to).unwrap(); }
        }
    }
}
