//! Key-directory privacy and exclusive publication at the OS boundary.
use std::{io, path::Path};

/// Restrict an existing directory to its current user. Children inherit that
/// boundary on Windows; Unix callers create secret files with mode 0600 too.
/// Refuse links/reparse points rather than changing their targets.
pub fn private_dir(path: &Path) -> io::Result<()> {
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "private key directory must be a real directory")); }
    protect(path, &metadata)
}

#[cfg(unix)]
fn protect(path: &Path, _metadata: &std::fs::Metadata) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

#[cfg(windows)]
fn protect(path: &Path, metadata: &std::fs::Metadata) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows_sys::Win32::{Foundation::LocalFree, Security::{Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SE_FILE_OBJECT}, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION}};
    if metadata.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0 { return Err(io::Error::new(io::ErrorKind::InvalidInput, "private key directory must not be a reparse point")); }
    let sid = super::windows::current_user_sid()?;
    // Protected DACL, one full-access ACE, inherited by files/subfolders.
    // No inherited or broad-group ACE survives. Ownership is the same SID.
    let sddl: Vec<u16> = format!("O:{sid}D:P(A;OICI;FA;;;{sid})").encode_utf16().chain(Some(0)).collect();
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: all buffers outlive the calls. The descriptor is LocalAlloc'd
    // by Windows and released after its embedded pointers are no longer used.
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
    let result = (|| {
        let (mut present, mut defaulted, mut dacl, mut owner) = (0, 0, std::ptr::null_mut(), std::ptr::null_mut());
        if unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) } == 0 || present == 0 || dacl.is_null() { return Err(io::Error::last_os_error()); }
        if unsafe { GetSecurityDescriptorOwner(descriptor, &mut owner, &mut defaulted) } == 0 || owner.is_null() { return Err(io::Error::last_os_error()); }
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "directory path contains NUL")); }
        wide.push(0);
        let code = unsafe { SetNamedSecurityInfoW(wide.as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, owner, std::ptr::null_mut(), dacl, std::ptr::null_mut()) };
        if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code as i32)) }
    })();
    unsafe { LocalFree(descriptor); }
    result
}

/// Atomically publish a staged directory, refusing an existing destination.
/// Paths must share a filesystem. The source remains intact on collision.
pub fn publish_dir_new(from: &Path, to: &Path) -> io::Result<()> {
    if !std::fs::symlink_metadata(from)?.is_dir() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "staged signing key is not a directory")); }
    super::rename_new(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_directory_and_exclusive_publication() {
        let t = crate::testing::TempDir::new("key-private-dir");
        let (stage, final_path) = (t.path().join("stage"), t.path().join("keys"));
        std::fs::create_dir(&stage).unwrap();
        private_dir(&stage).unwrap();
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&stage).unwrap().permissions().mode() & 0o777, 0o700);
            std::os::unix::fs::symlink(&stage, t.path().join("link")).unwrap();
            assert!(private_dir(&t.path().join("link")).is_err());
        }
        std::fs::create_dir(&final_path).unwrap();
        assert!(publish_dir_new(&stage, &final_path).is_err());
        assert!(stage.exists());
        std::fs::remove_dir(&final_path).unwrap();
        publish_dir_new(&stage, &final_path).unwrap();
        assert!(final_path.is_dir() && !stage.exists());
        let file = t.path().join("file"); std::fs::write(&file, "fixture").unwrap();
        assert!(private_dir(&file).is_err());
    }
}
