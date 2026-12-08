//! Key-directory privacy and exclusive publication at the OS boundary.
//! Windows API: https://learn.microsoft.com/en-us/windows/win32/api/aclapi/nf-aclapi-setnamedsecurityinfow
use std::{io, path::Path};

/// Create a new staged settings file without replacing an existing path.
/// Unix files start owner-only; Windows files inherit the containing folder's ACL.
pub(crate) fn create_settings_file(path: &Path) -> io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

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
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if _metadata.uid() != unsafe { libc::geteuid() } { return Err(io::Error::new(io::ErrorKind::PermissionDenied,"private key directory must belong to the current user")); }
    #[cfg(target_os = "macos")]
    mac_acl::clear(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    if std::fs::metadata(path)?.permissions().mode() & 0o777 != 0o700 { return Err(io::Error::new(io::ErrorKind::PermissionDenied,"filesystem did not enforce private directory permissions")); }
    Ok(())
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

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{Foundation::LocalFree, Security::{Authorization::{ConvertStringSidToSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT}, EqualSid, GetAce, GetSecurityDescriptorControl, ACCESS_ALLOWED_ACE, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, SE_DACL_PROTECTED, INHERITED_ACE}};

    // Query the actual OS ACL, including the child file's inherited ACE;
    // checking the emitted SDDL alone would not establish the boundary.
    fn assert_owner_only(path: &Path, inherited: bool) {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let (mut owner, mut dacl, mut descriptor) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let code = unsafe { GetNamedSecurityInfoW(wide.as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner, std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut descriptor) };
        assert_eq!(code,0);
        let (mut control, mut revision) = (0,0);
        assert_ne!(unsafe { GetSecurityDescriptorControl(descriptor,&mut control,&mut revision) },0);
        assert!(!dacl.is_null());
        assert_eq!(unsafe { (*dacl).AceCount },1,"only the owner has an access ACE");
        let mut ace = std::ptr::null_mut();
        assert_ne!(unsafe { GetAce(dacl,0,&mut ace) },0);
        let ace = unsafe { &*(ace as *const ACCESS_ALLOWED_ACE) };
        assert_eq!(ace.Header.AceType,0,"access-allowed ACE");
        let sid: Vec<u16> = super::super::windows::current_user_sid().unwrap().encode_utf16().chain(Some(0)).collect();
        let mut expected = std::ptr::null_mut();
        assert_ne!(unsafe { ConvertStringSidToSidW(sid.as_ptr(),&mut expected) },0);
        assert_ne!(unsafe { EqualSid(expected,std::ptr::addr_of!(ace.SidStart).cast_mut().cast()) },0,"only the current user gets access");
        if !inherited { assert_ne!(unsafe { EqualSid(owner,expected) },0,"directory belongs to current user"); }
        unsafe { LocalFree(expected); }
        if inherited { assert_ne!(u32::from(ace.Header.AceFlags) & INHERITED_ACE,0); }
        else { assert_ne!(control & SE_DACL_PROTECTED,0,"parent inheritance disabled"); }
        unsafe { LocalFree(descriptor); }
    }
    #[test]
    fn private_key_files_inherit_only_the_current_owner_access() {
        let temp = crate::testing::TempDir::new("key-acl");
        let stage = temp.path().join("stage"); std::fs::create_dir(&stage).unwrap();
        private_dir(&stage).unwrap(); assert_owner_only(&stage,false);
        let secret = stage.join("fixture.key"); std::fs::write(&secret,b"disposable encrypted fixture").unwrap();
        assert_owner_only(&secret,true);
        let destination = temp.path().join("keys"); publish_dir_new(&stage,&destination).unwrap();
        assert_owner_only(&destination,false); assert_owner_only(&destination.join("fixture.key"),true);
    }
}

#[cfg(target_os = "macos")]
mod mac_acl {
    use super::*;
    use std::{ffi::{c_char,c_int,c_void,CString}, os::unix::ffi::OsStrExt};
    const EXTENDED: c_int = 0x100; // SDK sys/acl.h ACL_TYPE_EXTENDED.
    unsafe extern "C" {
        fn acl_init(count:c_int)->*mut c_void;
        fn acl_free(acl:*mut c_void)->c_int;
        fn acl_set_file(path:*const c_char,kind:c_int,acl:*mut c_void)->c_int;
        fn acl_get_fd(fd:c_int)->*mut c_void;
        fn acl_get_entry(acl:*mut c_void,id:c_int,entry:*mut *mut c_void)->c_int;
    }
    fn path(path:&Path)->io::Result<CString> { CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"directory path contains NUL")) }
    // ACL allow rules precede BSD mode bits, so chmod700 alone is insufficient.
    // https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/acl_set_file.3.html
    pub(super) fn clear(directory:&Path)->io::Result<()> {
        let path = path(directory)?;
        let mut fs = std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe { libc::statfs(path.as_ptr(),fs.as_mut_ptr()) } != 0 { return Err(io::Error::last_os_error()); }
        if unsafe { fs.assume_init() }.f_flags & libc::MNT_IGNORE_OWNERSHIP as u32 != 0 { return Err(io::Error::new(io::ErrorKind::PermissionDenied,"key directory volume ignores ownership permissions")); }
        // SAFETY: OS-owned ACL allocation and a live, terminated path.
        // An empty extended ACL removes inherited allow rules before any
        // secret file is created. Fail closed when the filesystem refuses.
        let empty = unsafe { acl_init(0) };
        if empty.is_null() { return Err(io::Error::last_os_error()); }
        let rc = unsafe { acl_set_file(path.as_ptr(),EXTENDED,empty) };
        let error = io::Error::last_os_error();
        unsafe { acl_free(empty); }
        if rc != 0 { return Err(io::Error::new(error.kind(),format!("cannot clear directory ACL: {error}"))); }
        if has_entries(directory)? { return Err(io::Error::new(io::ErrorKind::PermissionDenied,"key directory still has access-control entries")); }
        Ok(())
    }
    pub(super) fn has_entries(directory:&Path)->io::Result<bool> {
        use std::os::fd::AsRawFd;
        let file = std::fs::File::open(directory)?;
        let acl = unsafe { acl_get_fd(file.as_raw_fd()) };
        if acl.is_null() {
            let error = io::Error::last_os_error();
            // Darwin reports an absent ACL property as ENOENT. The open
            // descriptor proves the object itself exists; other errors
            // (including unsupported ACLs) fail closed.
            // https://github.com/apple-oss-distributions/Libc/blob/main/posix1e/acl_file.c
            if error.raw_os_error() == Some(libc::ENOENT) { return Ok(false); }
            return Err(io::Error::new(error.kind(),format!("cannot query directory ACL: {error}")));
        }
        let mut entry = std::ptr::null_mut();
        let rc = unsafe { acl_get_entry(acl,0,&mut entry) };
        let error = io::Error::last_os_error();
        unsafe { acl_free(acl); }
        if rc == 0 { Ok(true) } else if error.raw_os_error() == Some(libc::EINVAL) { Ok(false) } else { Err(io::Error::new(error.kind(),format!("cannot query first ACL entry: {error}"))) }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::{OpenOptionsExt,PermissionsExt};
        #[test]
        fn inherited_allow_acl_is_removed_before_writing_secret_files() {
            let temp = crate::testing::TempDir::new("inherited-key-acl");
            let parent = temp.path().join("parent"); std::fs::create_dir(&parent).unwrap();
            let command = std::process::Command::new("/bin/chmod").args(["+a","everyone allow list,search,readattr,readsecurity,file_inherit,directory_inherit"]).arg(&parent).output().unwrap();
            assert!(command.status.success(),"{}",String::from_utf8_lossy(&command.stderr));
            let stage = parent.join("stage"); std::fs::create_dir(&stage).unwrap();
            std::fs::set_permissions(&stage,std::fs::Permissions::from_mode(0o700)).unwrap();
            assert!(has_entries(&stage).unwrap(),"chmod700 leaves the inherited allow ACE");
            private_dir(&stage).unwrap(); assert!(!has_entries(&stage).unwrap());
            let file = stage.join("fixture.key");
            std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file).unwrap();
            assert!(!has_entries(&file).unwrap());
            let final_path = parent.join("keys"); publish_dir_new(&stage,&final_path).unwrap();
            assert!(!has_entries(&final_path).unwrap()); assert!(!has_entries(&final_path.join("fixture.key")).unwrap());
        }
    }
}
