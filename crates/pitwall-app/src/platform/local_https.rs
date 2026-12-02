//! OS/browser trust is a separate, explicit native action. Tests inspect plans
//! or inject a fake operation; they never add certificates to the user's stores.
use pitwall_core::extensions::local_https::identity::{self, PublicIdentity};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct TrustPlan {
    identity: PublicIdentity,
    operation: Operation,
}
enum Operation {
    #[cfg(target_os = "macos")]
    Mac { keychain: std::path::PathBuf },
    #[cfg(windows)]
    Windows,
    #[cfg(not(any(target_os = "macos", windows)))]
    Unsupported,
}
fn checked(identity: &PublicIdentity) -> Result<PublicIdentity, String> {
    let data = identity
        .ca_path
        .parent()
        .and_then(|p| p.parent())
        .ok_or("The local identity path is invalid.")?;
    let fresh = identity::inspect(data, &identity.extension)?;
    if fresh.fingerprint != identity.fingerprint
        || fresh.ca_der != identity.ca_der
        || fresh.cert_der != identity.cert_der
    {
        return Err("The local identity changed after review. Nothing was trusted.".into());
    }
    Ok(fresh)
}
impl TrustPlan {
    /// Read-only native discovery, performed off GPUI. No trust changes here.
    pub fn prepare(identity: &PublicIdentity) -> Result<Self, String> {
        let identity = checked(identity)?;
        #[cfg(target_os = "macos")]
        {
            let keychain = mac::default_keychain()?;
            Ok(Self {
                identity,
                operation: Operation::Mac { keychain },
            })
        }
        #[cfg(windows)]
        {
            Ok(Self {
                identity,
                operation: Operation::Windows,
            })
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = (identity, Operation::Unsupported);
            Err("Local certificates are prepared, but automatic trust for this Linux browser/store is not supported yet. Keep this step unfinished or choose an existing HTTPS server; no trust was installed.".into())
        }
    }
    /// Read-only user-store verification for a previously approved receipt.
    pub fn is_trusted(&self) -> bool {
        if cfg!(test) {
            return false;
        }
        let Ok(identity) = checked(&self.identity) else {
            return false;
        };
        match &self.operation {
            #[cfg(target_os = "macos")]
            Operation::Mac { .. } => mac::verify(&identity, &AtomicBool::new(false)).is_ok(),
            #[cfg(windows)]
            Operation::Windows => windows::verify(&identity).is_ok(),
            #[cfg(not(any(target_os = "macos", windows)))]
            Operation::Unsupported => {let _=identity;false},
        }
    }
    pub fn details(&self) -> Vec<String> {
        match &self.operation {
            #[cfg(target_os="macos")] Operation::Mac{keychain}=>vec!["Trust this extension's public localhost CA in your user Keychain for SSL/localhost. macOS may ask you to confirm.".into(),format!("User Keychain: {}",keychain.display()),format!("/usr/bin/security add-trusted-cert -r trustRoot -p ssl -s localhost -k {:?} {:?}",keychain,self.identity.ca_path),"The system/admin trust store is not changed. Normal certificate and hostname checks stay enabled.".into()],
            #[cfg(not(any(target_os="macos",windows)))] Operation::Unsupported=>vec!["This browser trust backend is unsupported.".into()],
            #[cfg(windows)] Operation::Windows=>vec!["Add this extension's public CA to the Windows current-user Root store using CryptoAPI.".into(),"Only your user store is changed. The local leaf is verified with the normal SSL/localhost chain policy; no checks are disabled.".into()],
        }
    }
    pub fn removal_details(&self) -> Vec<String> {
        match &self.operation{
            #[cfg(target_os="macos")]Operation::Mac{keychain}=>vec![format!("Remove only this exact public CA and its SSL trust settings from your user Keychain: {}",keychain.display()),format!("/usr/bin/security delete-certificate -Z {} -t {:?}",self.identity.fingerprint,keychain)],
            #[cfg(windows)]Operation::Windows=>vec!["Remove only the exact matching public CA DER from your Windows current-user Root store through CryptoAPI.".into()],
            #[cfg(not(any(target_os="macos",windows)))]Operation::Unsupported=>vec!["This user-store trust backend is unsupported.".into()],
        }
    }
    /// Renewal keeps the reviewed CA/path and only refreshes its localhost leaf.
    pub fn install_renewed(
        &self,
        identity: &PublicIdentity,
        cancelled: &AtomicBool,
    ) -> Result<(), String> {
        if cfg!(test) {
            return Err("OS trust mutations are disabled in tests.".into());
        }
        if identity.fingerprint != self.identity.fingerprint
            || identity.ca_der != self.identity.ca_der
            || identity.ca_path != self.identity.ca_path
            || identity.extension != self.identity.extension
        {
            return Err("The reviewed local authority changed.".into());
        }
        let identity = checked(identity)?;
        self.install_identity(&identity, cancelled)
    }
    /// Explicitly remove only the reviewed extension CA from the user store.
    pub fn remove(&self, cancelled: &AtomicBool) -> Result<(), String> {
        if cfg!(test) {
            return Err("OS trust mutations are disabled in tests.".into());
        }
        if cancelled.load(Ordering::Acquire) {
            return Err("Local trust removal was cancelled.".into());
        }
        let identity = checked(&self.identity)?;
        match &self.operation {
            #[cfg(target_os = "macos")]
            Operation::Mac { keychain } => mac::remove(&identity, keychain, cancelled),
            #[cfg(windows)]
            Operation::Windows => windows::remove(&identity, cancelled),
            #[cfg(not(any(target_os = "macos", windows)))]
            Operation::Unsupported => {
                let _=identity;
                Err("User-store trust removal is unsupported on this platform.".into())
            }
        }
    }
    fn install_identity(
        &self,
        identity: &PublicIdentity,
        cancelled: &AtomicBool,
    ) -> Result<(), String> {
        match &self.operation {
            #[cfg(target_os = "macos")]
            Operation::Mac { keychain } => mac::install(identity, keychain, cancelled),
            #[cfg(windows)]
            Operation::Windows => windows::install(identity, cancelled),
            #[cfg(not(any(target_os = "macos", windows)))]
            Operation::Unsupported => {
                let _ = (identity,cancelled);
                Err("Browser trust is unsupported on this platform.".into())
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        io::Read,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    const SECURITY: &str = "/usr/bin/security";
    pub(super) fn default_keychain() -> Result<PathBuf, String> {
        let mut child = Command::new(SECURITY)
            .args(["default-keychain", "-d", "user"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not discover your user Keychain.".to_string())?;
        let stdout = child.stdout.take().ok_or("No Keychain discovery output.")?;
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.take(8193).read_to_end(&mut bytes);
            bytes
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Err("Could not discover your user Keychain.".into()),
                Err(_) => {let _=child.kill();let _=child.wait();return Err("Could not discover your user Keychain.".into());}
                _ => {}
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("User Keychain discovery timed out.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let bytes = reader
            .join()
            .map_err(|_| "Could not read Keychain discovery.")?;
        if bytes.len() > 8192 {
            return Err("Keychain discovery exceeded its limit.".into());
        }
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| "The Keychain path is not valid text.")?
            .trim()
            .trim_matches('"');
        let path = PathBuf::from(text);
        if !path.is_absolute() || text.contains(['\n', '\r', '\0']) {
            return Err("The user Keychain path is invalid.".into());
        }
        use std::os::unix::fs::MetadataExt;
        let path = path
            .canonicalize()
            .map_err(|_| "The user Keychain cannot be resolved.")?;
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .and_then(|p| p.canonicalize().ok())
            .ok_or("Your home folder cannot be resolved.")?;
        let metadata =
            std::fs::metadata(&path).map_err(|_| "Your user Keychain cannot be inspected.")?;
        if !path.starts_with(home.join("Library/Keychains"))
            || !metadata.is_file()
            || metadata.uid() != unsafe { libc::geteuid() }
        {
            return Err("The default Keychain must be a current-user file in your Library/Keychains folder. System/admin stores are not supported.".into());
        }
        Ok(path)
    }
    fn command(args: &[&std::ffi::OsStr], cancelled: &AtomicBool) -> Result<(), String> {
        if cancelled.load(Ordering::Acquire) {
            return Err("Local trust setup was cancelled.".into());
        }
        let mut child = Command::new(SECURITY)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not open macOS certificate trust.".to_string())?;
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            match child.try_wait() {
                Ok(Some(s)) => {
                    return if s.success() {
                        Ok(())
                    } else {
                        Err("macOS did not confirm this certificate operation. Your user trust step is unfinished.".into())
                    }
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Could not finish the certificate operation.".into());
                }
                _ => {}
            }
            if cancelled.load(Ordering::Acquire) || Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("The certificate operation was cancelled or timed out; review local trust before retrying.".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    pub(super) fn install(
        i: &PublicIdentity,
        keychain: &Path,
        cancelled: &AtomicBool,
    ) -> Result<(), String> {
        use std::ffi::OsStr;
        command(
            &[
                OsStr::new("add-trusted-cert"),
                OsStr::new("-r"),
                OsStr::new("trustRoot"),
                OsStr::new("-p"),
                OsStr::new("ssl"),
                OsStr::new("-s"),
                OsStr::new("localhost"),
                OsStr::new("-k"),
                keychain.as_os_str(),
                i.ca_path.as_os_str(),
            ],
            cancelled,
        )?;
        verify(i, cancelled)
    }
    pub(super) fn remove(
        i: &PublicIdentity,
        keychain: &Path,
        cancelled: &AtomicBool,
    ) -> Result<(), String> {
        use std::ffi::OsStr;
        command(
            &[
                OsStr::new("delete-certificate"),
                OsStr::new("-Z"),
                OsStr::new(&i.fingerprint),
                OsStr::new("-t"),
                keychain.as_os_str(),
            ],
            cancelled,
        )
    }
    pub(super) fn verify(i: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        use std::ffi::OsStr;
        // No explicit anchor is passed: verify the actual user trust store.
        command(
            &[
                OsStr::new("verify-cert"),
                OsStr::new("-c"),
                i.cert_path.as_os_str(),
                OsStr::new("-p"),
                OsStr::new("ssl"),
                OsStr::new("-s"),
                OsStr::new("localhost"),
            ],
            cancelled,
        )
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::Security::Cryptography::*;
    struct Store(HCERTSTORE);
    impl Drop for Store {
        fn drop(&mut self) {
            unsafe {
                CertCloseStore(self.0, 0);
            }
        }
    }
    struct Certificate(*mut CERT_CONTEXT);
    impl Drop for Certificate {
        fn drop(&mut self) {
            unsafe {
                CertFreeCertificateContext(self.0);
            }
        }
    }
    struct Chain(*mut CERT_CHAIN_CONTEXT);
    impl Drop for Chain {
        fn drop(&mut self) {
            unsafe {
                CertFreeCertificateChain(self.0);
            }
        }
    }
    fn current_user_root() -> Result<Store, String> {
        let name: Vec<u16> = "ROOT".encode_utf16().chain(Some(0)).collect();
        // Explicitly current-user, never local-machine/admin trust.
        let store = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                0,
                0,
                CERT_SYSTEM_STORE_CURRENT_USER | CERT_STORE_OPEN_EXISTING_FLAG,
                name.as_ptr().cast(),
            )
        };
        if store.is_null() {
            Err("Could not open the current-user certificate store.".into())
        } else {
            Ok(Store(store))
        }
    }
    fn present(store: &Store, der: &[u8]) -> bool {
        let mut previous = std::ptr::null_mut();
        loop {
            let cert = unsafe { CertEnumCertificatesInStore(store.0, previous) };
            if cert.is_null() {
                return false;
            }
            let same = unsafe {
                (*cert).cbCertEncoded as usize == der.len()
                    && std::slice::from_raw_parts((*cert).pbCertEncoded, der.len()) == der
            };
            if same {
                unsafe {
                    CertFreeCertificateContext(cert);
                }
                return true;
            }
            previous = cert;
        }
    }
    pub(super) fn install(i: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        let store = current_user_root()?;
        if cancelled.load(Ordering::Acquire) {
            return Err("Local trust setup was cancelled.".into());
        }
        if !present(&store, &i.ca_der) {
            if unsafe {
                CertAddEncodedCertificateToStore(
                    store.0,
                    X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                    i.ca_der.as_ptr(),
                    i.ca_der.len() as u32,
                    CERT_STORE_ADD_NEW,
                    std::ptr::null_mut(),
                )
            } == 0
            {
                return Err("Windows did not add this exact public CA to your user store.".into());
            }
        }
        if cancelled.load(Ordering::Acquire) {
            return Err(
                "Trust changed while setup was cancelled; review this CA in local trust settings."
                    .into(),
            );
        }
        verify(i)
    }
    pub(super) fn remove(i: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        let store = current_user_root()?;
        let mut previous: *mut CERT_CONTEXT = std::ptr::null_mut();
        loop {
            if cancelled.load(Ordering::Acquire) {
                if !previous.is_null() {
                    unsafe {
                        CertFreeCertificateContext(previous);
                    }
                }
                return Err("Local trust removal was cancelled.".into());
            }
            let cert = unsafe { CertEnumCertificatesInStore(store.0, previous) };
            if cert.is_null() {
                return Ok(());
            }
            let same = unsafe {
                (*cert).cbCertEncoded as usize == i.ca_der.len()
                    && std::slice::from_raw_parts((*cert).pbCertEncoded, i.ca_der.len()) == i.ca_der
            };
            if same {
                if unsafe { CertDeleteCertificateFromStore(cert) } == 0 {
                    return Err(
                        "Windows did not remove this exact CA from your current-user Root store."
                            .into(),
                    );
                }
                if present(&store, &i.ca_der) {
                    return Err("The CA remains in the current-user store. Review local trust before retrying.".into());
                }
                return Ok(());
            }
            previous = cert;
        }
    }
    pub(super) fn verify(i: &PublicIdentity) -> Result<(), String> {
        let store = current_user_root()?;
        if !present(&store, &i.ca_der) {
            return Err("This public CA is absent from the current-user Root store.".into());
        }
        let cert = unsafe {
            CertCreateCertificateContext(
                X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                i.cert_der.as_ptr(),
                i.cert_der.len() as u32,
            )
        };
        if cert.is_null() {
            return Err("The local leaf certificate could not be read.".into());
        }
        let cert = Certificate(cert);
        let params = CERT_CHAIN_PARA {
            cbSize: std::mem::size_of::<CERT_CHAIN_PARA>() as u32,
            ..Default::default()
        };
        let mut chain = std::ptr::null_mut();
        if unsafe {
            CertGetCertificateChain(
                std::ptr::null_mut(),
                cert.0,
                std::ptr::null(),
                std::ptr::null_mut(),
                &params,
                CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL,
                std::ptr::null(),
                &mut chain,
            )
        } == 0
            || chain.is_null()
        {
            return Err("Windows could not build the local certificate chain.".into());
        }
        let chain = Chain(chain);
        let mut hostname: Vec<u16> = "localhost".encode_utf16().chain(Some(0)).collect();
        let mut ssl = HTTPSPolicyCallbackData {
            Anonymous: HTTPSPolicyCallbackData_0 {
                cbSize: std::mem::size_of::<HTTPSPolicyCallbackData>() as u32,
            },
            dwAuthType: AUTHTYPE_SERVER,
            fdwChecks: 0,
            pwszServerName: hostname.as_mut_ptr(),
        };
        let policy = CERT_CHAIN_POLICY_PARA {
            cbSize: std::mem::size_of::<CERT_CHAIN_POLICY_PARA>() as u32,
            dwFlags: 0,
            pvExtraPolicyPara: std::ptr::addr_of_mut!(ssl).cast(),
        };
        let mut status = CERT_CHAIN_POLICY_STATUS {
            cbSize: std::mem::size_of::<CERT_CHAIN_POLICY_STATUS>() as u32,
            ..Default::default()
        };
        if unsafe {
            CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, chain.0, &policy, &mut status)
        } == 0
            || status.dwError != 0
        {
            return Err("Windows has not confirmed valid SSL trust for localhost. The trust step is unfinished.".into());
        }
        Ok(())
    }
}
