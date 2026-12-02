//! Private host storage, outside the component's `files` root. No Debug or
//! serialization implementation can expose a generated signing key.
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose,
    GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose, NameConstraints,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use time::{Duration, OffsetDateTime};
use zeroize::Zeroizing;

/// Serialize host identity and OS-trust mutations for one extension, without
/// holding a lock while waiting for the operator's approval.
pub fn operation_lock(data: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    static LOCKS: OnceLock<Mutex<std::collections::BTreeMap<PathBuf, Weak<Mutex<()>>>>> =
        OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    locks.retain(|_, v| v.strong_count() > 0);
    let key = data.canonicalize().unwrap_or_else(|_| data.to_path_buf());
    if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
        return lock;
    }
    let lock = Arc::new(Mutex::new(()));
    locks.insert(key, Arc::downgrade(&lock));
    lock
}

const MAX_FILE: usize = 64 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    version: u8,
    extension: String,
    ca_sha256: String,
    ca_pem_sha256: String,
    cert_sha256: String,
    cert_der_sha256: String,
    key_sha256: String,
    ca_key_sha256: String,
    expires: i64,
    ca_expires: i64,
}
/// Public certificate material and fixed host paths only; never a signing key.
#[derive(Debug, Clone)]
pub struct PublicIdentity {
    pub extension: String,
    pub ca_der: Vec<u8>,
    pub cert_der: Vec<u8>,
    pub fingerprint: String,
    pub ca_path: PathBuf,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub expires: i64,
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn fail(what: &str) -> String {
    format!("Local HTTPS identity: {what}. Nothing was trusted.")
}
fn safe_file(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| fail("a required file is missing"))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_FILE as u64
    {
        return Err(fail("a required file is not a bounded regular file"));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000);
    }
    let file = options
        .open(path)
        .map_err(|_| fail("could not open its file"))?;
    if !file
        .metadata()
        .map_err(|_| fail("could not inspect its file"))?
        .is_file()
    {
        return Err(fail("not a regular file"));
    }
    let mut bytes = Vec::new();
    file.take((MAX_FILE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| fail("could not read its file"))?;
    if bytes.len() > MAX_FILE {
        return Err(fail("a file exceeds its limit"));
    }
    Ok(bytes)
}
fn private_directory(path: &Path) -> Result<(), String> {
    fs::create_dir(path).map_err(|_| fail("could not create its private directory"))?;
    crate::platform::private_dir(path)
        .map_err(|_| fail("could not enforce owner-only directory access"))
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| fail("could not create its file"))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| fail("could not save its file"))
}
/// Reuse only a complete, unexpired identity matching its receipt. Never silently
/// replace an installed/trusted authority or read a component-controlled symlink.
pub fn load(data: &Path, extension: &str) -> Result<PublicIdentity, String> {
    let identity = inspect(data, extension)?;
    if identity.expires <= OffsetDateTime::now_utc().unix_timestamp() {
        return Err(fail(
            "its server certificate expired; renew it through native setup",
        ));
    }
    Ok(identity)
}
/// Inspection allows an expired leaf only for a native renewal review.
pub fn inspect(data: &Path, extension: &str) -> Result<PublicIdentity, String> {
    let directory = data.join("server-tls");
    let meta = fs::symlink_metadata(&directory).map_err(|_| fail("its directory is missing"))?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(fail("its directory is not a real directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(fail("its directory permissions are not private"));
        }
    }
    let receipt: Receipt = serde_json::from_slice(&safe_file(&directory.join("identity.json"))?)
        .map_err(|_| fail("its receipt is invalid"))?;
    if receipt.version != 1 || receipt.extension != extension {
        return Err(fail(
            "its identity is different or expired; renew it through native setup",
        ));
    }
    let ca_der = safe_file(&directory.join("ca.der"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["key.pem", "ca-key.pem"] {
            let m = fs::symlink_metadata(directory.join(name))
                .map_err(|_| fail("a private key is missing"))?;
            if m.permissions().mode() & 0o077 != 0 {
                return Err(fail("a signing key is not private"));
            }
        }
    }
    for (name, expected) in [
        ("ca.der", &receipt.ca_sha256),
        ("ca.pem", &receipt.ca_pem_sha256),
        ("cert.pem", &receipt.cert_sha256),
        ("cert.der", &receipt.cert_der_sha256),
        ("key.pem", &receipt.key_sha256),
        ("ca-key.pem", &receipt.ca_key_sha256),
    ] {
        if hash(&Zeroizing::new(safe_file(&directory.join(name))?)) != *expected {
            return Err(fail("a stored file changed; repair requires review"));
        }
    }
    Ok(PublicIdentity {
        extension: extension.into(),
        cert_der: safe_file(&directory.join("cert.der"))?,
        ca_der,
        fingerprint: receipt.ca_sha256,
        ca_path: directory.join("ca.pem"),
        cert_path: directory.join("cert.pem"),
        key_path: directory.join("key.pem"),
        expires: receipt.expires,
    })
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    version: u8,
    extension: String,
    plan: crate::extensions::local_https::Plan,
    fingerprint: String,
}
fn approval_name(plan:&crate::extensions::local_https::Plan)->String{
    format!("approval-{}.json",hash(&serde_json::to_vec(plan).expect("a string-only plan serializes")))
}
/// A receipt is not OS trust: callers must independently verify user-store trust
/// before resuming it, and still bind network authority to an owned live server.
pub fn was_approved(
    data: &Path,
    extension: &str,
    plan: &crate::extensions::local_https::Plan,
    identity: &PublicIdentity,
) -> bool {
    let Ok(bytes) = safe_file(&data.join("server-tls").join(approval_name(plan))) else {
        return false;
    };
    serde_json::from_slice::<Approval>(&bytes).is_ok_and(|r| {
        r.version == 1
            && r.extension == extension
            && r.plan == *plan
            && r.fingerprint == identity.fingerprint
    })
}
/// Native management remains available after an approved OS operation fails,
/// even when no connection was selected. Only host-owned public receipt names
/// are inspected; no key bytes or credential data is read.
pub fn has_approval(data:&Path)->bool{
    fs::read_dir(data.join("server-tls")).ok().is_some_and(|entries|entries.take(256).filter_map(Result::ok).any(|e|e.file_name().to_str().is_some_and(|n|n.starts_with("approval-")&&n.ends_with(".json"))&&e.file_type().is_ok_and(|t|t.is_file()&&!t.is_symlink())))
}
pub fn record_approval(
    data: &Path,
    extension: &str,
    plan: &crate::extensions::local_https::Plan,
    identity: &PublicIdentity,
) -> Result<(), String> {
    let fresh = load(data, extension)?;
    if fresh.fingerprint != identity.fingerprint {
        return Err(fail("the approved identity changed"));
    }
    let directory = data.join("server-tls");
    let destination = directory.join(approval_name(plan));
    if was_approved(data, extension, plan, identity) {
        return Ok(());
    }
    if fs::symlink_metadata(&destination).is_ok() {
        return Err(fail("another setup receipt exists; remove trust through native settings before changing the plan"));
    }
    let bytes = serde_json::to_vec(&Approval {
        version: 1,
        extension: extension.into(),
        plan: plan.clone(),
        fingerprint: identity.fingerprint.clone(),
    })
    .map_err(|_| fail("could not record approval"))?;
    let staged = directory.join(format!(".approval-{}", uuid::Uuid::new_v4()));
    write_new(&staged, &bytes)?;
    let result = crate::platform::rename_new(&staged, &destination)
        .map_err(|_| fail("could not commit approval"));
    let _ = fs::remove_file(staged);
    result
}

/// Generate without installing OS/browser trust. The caller must own an existing
/// private extension-data parent; Windows inherits that user-owned parent's ACL.
pub fn prepare(data: &Path, extension: &str) -> Result<PublicIdentity, String> {
    if !crate::extensions::programs::valid_name(extension) {
        return Err(fail("invalid extension identity"));
    }
    let data = data
        .canonicalize()
        .map_err(|_| fail("its private data parent is unavailable"))?;
    if fs::symlink_metadata(data.join("server-tls.previous")).is_ok()
        && fs::symlink_metadata(data.join("server-tls")).is_err()
    {
        crate::platform::rename_new(&data.join("server-tls.previous"), &data.join("server-tls"))
            .map_err(|_| fail("renewal recovery needs attention"))?;
    }
    if fs::symlink_metadata(data.join("server-tls")).is_ok() {
        return inspect(&data, extension);
    }
    let temporary = data.join(format!(".server-tls-{}", uuid::Uuid::new_v4()));
    private_directory(&temporary)?;
    let outcome = (|| {
        let now = OffsetDateTime::now_utc();
        let mut ca = CertificateParams::default();
        ca.distinguished_name = DistinguishedName::new();
        ca.distinguished_name.push(
            DnType::CommonName,
            format!("Pitwall {extension} localhost authority"),
        );
        ca.not_before = now - Duration::minutes(5);
        ca.not_after = now + Duration::days(365 * 5);
        ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        ca.name_constraints = Some(NameConstraints {
            permitted_subtrees: vec![GeneralSubtree::DnsName("localhost".into())],
            excluded_subtrees: vec![],
        });
        let ca_key =
            KeyPair::generate().map_err(|_| fail("could not generate the authority key"))?;
        let ca_cert = ca
            .self_signed(&ca_key)
            .map_err(|_| fail("could not create its authority certificate"))?;
        let issuer = Issuer::from_params(&ca, &ca_key);
        let mut leaf = CertificateParams::new(vec!["localhost".into()])
            .map_err(|_| fail("invalid leaf identity"))?;
        leaf.distinguished_name = DistinguishedName::new();
        leaf.distinguished_name
            .push(DnType::CommonName, "localhost");
        leaf.is_ca = IsCa::ExplicitNoCa;
        leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        leaf.not_before = now - Duration::minutes(5);
        leaf.not_after = now + Duration::days(90);
        let leaf_key =
            KeyPair::generate().map_err(|_| fail("could not generate its server key"))?;
        let cert = leaf
            .signed_by(&leaf_key, &issuer)
            .map_err(|_| fail("could not sign its server certificate"))?;
        let ca_pem = ca_cert.pem();
        let cert_pem = cert.pem();
        let ca_key_pem = Zeroizing::new(ca_key.serialize_pem());
        let key_pem = Zeroizing::new(leaf_key.serialize_pem());
        let receipt = Receipt {
            version: 1,
            extension: extension.into(),
            ca_sha256: hash(ca_cert.der()),
            ca_pem_sha256: hash(ca_pem.as_bytes()),
            cert_sha256: hash(cert_pem.as_bytes()),
            cert_der_sha256: hash(cert.der()),
            key_sha256: hash(key_pem.as_bytes()),
            ca_key_sha256: hash(ca_key_pem.as_bytes()),
            expires: leaf.not_after.unix_timestamp(),
            ca_expires: ca.not_after.unix_timestamp(),
        };
        for (name, bytes) in [
            ("ca.der", ca_cert.der().as_ref()),
            ("ca.pem", ca_pem.as_bytes()),
            ("cert.pem", cert_pem.as_bytes()),
            ("cert.der", cert.der().as_ref()),
            ("key.pem", key_pem.as_bytes()),
            ("ca-key.pem", ca_key_pem.as_bytes()),
        ] {
            write_new(&temporary.join(name), bytes)?;
        }
        write_new(
            &temporary.join("identity.json"),
            &serde_json::to_vec(&receipt).map_err(|_| fail("could not serialize its receipt"))?,
        )?;
        if fs::symlink_metadata(data.join("server-tls")).is_ok() {
            return Err(fail("another identity appeared; review it before retrying"));
        }
        crate::platform::publish_dir_new(&temporary, &data.join("server-tls"))
            .map_err(|_| fail("could not commit its identity"))?;
        load(&data, extension)
    })();
    if outcome.is_err() {
        let _ = fs::remove_dir_all(&temporary);
    }
    outcome
}

/// After an exact native untrust operation, discard only this host identity.
/// Server databases, bundled files, existing connections and their keys remain.
pub fn forget(data: &Path, extension: &str, fingerprint: &str) -> Result<(), String> {
    let identity = inspect(data, extension)?;
    if identity.fingerprint != fingerprint {
        return Err(fail("the identity changed before removal"));
    }
    let previous=data.join("server-tls.previous");
    if let Ok(metadata)=fs::symlink_metadata(&previous){
        if !metadata.is_dir()||metadata.file_type().is_symlink(){return Err(fail("the previous identity needs review before removal"));}
        let receipt:Receipt=serde_json::from_slice(&safe_file(&previous.join("identity.json"))?).map_err(|_|fail("the previous identity receipt is invalid"))?;
        if receipt.version!=1||receipt.extension!=extension||receipt.ca_sha256!=fingerprint||hash(&safe_file(&previous.join("ca.der"))?)!=fingerprint{return Err(fail("the previous identity belongs to another authority"));}
        fs::remove_dir_all(&previous).map_err(|_|fail("could not remove the previous private identity"))?;
    }
    fs::remove_dir_all(data.join("server-tls"))
        .map_err(|_| fail("could not remove its private identity"))
}

/// Renew a leaf only after native approval and while its managed process is
/// stopped. Keep the exact CA/key, database and approval receipt. Directory
/// publication leaves a recoverable previous identity on an interrupted swap.
pub fn renew_expired(data: &Path, extension: &str) -> Result<PublicIdentity, String> {
    let identity = inspect(data, extension)?;
    if identity.expires > OffsetDateTime::now_utc().unix_timestamp() {
        return Ok(identity);
    }
    let directory = data.join("server-tls");
    let previous = data.join("server-tls.previous");
    if fs::symlink_metadata(&previous).is_ok() {
        return Err(fail(
            "a previous renewal needs recovery before another change",
        ));
    }
    let staged = data.join(format!(".server-tls-renew-{}", uuid::Uuid::new_v4()));
    private_directory(&staged)?;
    let result = (|| {
        let mut receipt: Receipt =
            serde_json::from_slice(&safe_file(&directory.join("identity.json"))?)
                .map_err(|_| fail("invalid renewal receipt"))?;
        let ca_key_pem = Zeroizing::new(safe_file(&directory.join("ca-key.pem"))?);
        let ca_key = KeyPair::from_pem(
            std::str::from_utf8(&ca_key_pem).map_err(|_| fail("invalid authority key"))?,
        )
        .map_err(|_| fail("could not load its authority key"))?;
        // These issuer fields exactly match this host format's generated CA.
        let mut ca = CertificateParams::default();
        ca.distinguished_name = DistinguishedName::new();
        ca.distinguished_name.push(
            DnType::CommonName,
            format!("Pitwall {extension} localhost authority"),
        );
        ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let issuer = Issuer::from_params(&ca, &ca_key);
        let now = OffsetDateTime::now_utc();
        let mut leaf = CertificateParams::new(vec!["localhost".into()])
            .map_err(|_| fail("invalid renewal identity"))?;
        leaf.distinguished_name = DistinguishedName::new();
        leaf.distinguished_name
            .push(DnType::CommonName, "localhost");
        leaf.is_ca = IsCa::ExplicitNoCa;
        leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        leaf.not_before = now - Duration::minutes(5);
        leaf.not_after = (now + Duration::days(90)).min(
            OffsetDateTime::from_unix_timestamp(receipt.ca_expires)
                .map_err(|_| fail("invalid authority expiry"))?,
        );
        if leaf.not_after <= now + Duration::minutes(5) {
            return Err(fail(
                "its authority expired; remove its native trust and set up a new identity",
            ));
        }
        let key =
            KeyPair::generate().map_err(|_| fail("could not generate a renewed server key"))?;
        let cert = leaf
            .signed_by(&key, &issuer)
            .map_err(|_| fail("could not sign renewal"))?;
        let cert_pem = cert.pem();
        let key_pem = Zeroizing::new(key.serialize_pem());
        receipt.cert_sha256 = hash(cert_pem.as_bytes());
        receipt.cert_der_sha256 = hash(cert.der());
        receipt.key_sha256 = hash(key_pem.as_bytes());
        receipt.expires = leaf.not_after.unix_timestamp();
        for name in ["ca.der", "ca.pem", "ca-key.pem"] {
            write_new(
                &staged.join(name),
                &Zeroizing::new(safe_file(&directory.join(name))?),
            )?;
        }
        for (name, bytes) in [
            ("cert.pem", cert_pem.as_bytes()),
            ("cert.der", cert.der().as_ref()),
            ("key.pem", key_pem.as_bytes()),
        ] {
            write_new(&staged.join(name), bytes)?;
        }
        let approvals:Vec<_>=fs::read_dir(&directory).map_err(|_|fail("could not read setup receipts"))?.filter_map(Result::ok).filter(|e|e.file_name().to_str().is_some_and(|n|n.starts_with("approval-")&&n.ends_with(".json"))).collect();
        if approvals.len()>128{return Err(fail("too many setup receipts"));}
        for approval in approvals {write_new(&staged.join(approval.file_name()),&safe_file(&approval.path())?)?;}
        write_new(
            &staged.join("identity.json"),
            &serde_json::to_vec(&receipt).map_err(|_| fail("invalid renewal receipt"))?,
        )?;
        crate::platform::rename_new(&directory, &previous)
            .map_err(|_| fail("could not preserve the previous identity"))?;
        if crate::platform::publish_dir_new(&staged, &directory).is_err() {
            let _ = crate::platform::rename_new(&previous, &directory);
            return Err(fail("could not publish renewal"));
        }
        let renewed = load(data, extension)?;
        let _ = fs::remove_dir_all(&previous);
        Ok(renewed)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::client::danger::ServerCertVerifier;
    #[test]
    fn identities_are_unique_private_and_reused_without_touching_database() {
        let first = crate::testing::TempDir::new("tls-identity-one");
        let second = crate::testing::TempDir::new("tls-identity-two");
        fs::write(
            first.path().join("agention.db"),
            b"retained fixture database",
        )
        .unwrap();
        let a = prepare(first.path(), "one").unwrap();
        let b = prepare(second.path(), "two").unwrap();
        assert_ne!(a.fingerprint, b.fingerprint);
        assert_eq!(
            a.fingerprint,
            prepare(first.path(), "one").unwrap().fingerprint
        );
        assert_eq!(
            fs::read(first.path().join("agention.db")).unwrap(),
            b"retained fixture database"
        );
        assert!(!first.path().join("files/server-tls").exists());
        assert!(!format!("{a:?}").contains("PRIVATE KEY"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&a.key_path).unwrap().permissions().mode() & 0o077,
                0
            );
            assert_eq!(
                fs::metadata(first.path().join("server-tls"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o077,
                0
            );
        }
    }
    #[test]
    fn renewal_retains_authority_and_database_and_produces_valid_localhost_chain() {
        let temp = crate::testing::TempDir::new("tls-renew");
        let old = prepare(temp.path(), "fixture").unwrap();
        let plan = crate::extensions::local_https::Plan {
            program: "server".into(),
            port: 8443,
            origin_setting: "server".into(),
            listen_setting: "listen".into(),
        };
        record_approval(temp.path(), "fixture", &plan, &old).unwrap();
        fs::write(temp.path().join("agention.db"), b"fixture database").unwrap();
        let receipt_path = temp.path().join("server-tls/identity.json");
        let mut receipt: Receipt =
            serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
        receipt.expires = 1;
        fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
        assert!(load(temp.path(), "fixture").is_err());
        let fresh = renew_expired(temp.path(), "fixture").unwrap();
        assert_eq!(old.fingerprint, fresh.fingerprint);
        assert_ne!(old.cert_der, fresh.cert_der);
        assert!(was_approved(temp.path(), "fixture", &plan, &fresh));
        assert_eq!(
            fs::read(temp.path().join("agention.db")).unwrap(),
            b"fixture database"
        );
        let mut roots = rustls::RootCertStore::empty();
        roots.add(fresh.ca_der.into()).unwrap();
        let verifier = rustls::client::WebPkiServerVerifier::builder_with_provider(
            std::sync::Arc::new(roots),
            std::sync::Arc::new(rustls::crypto::ring::default_provider()),
        )
        .build()
        .unwrap();
        verifier
            .verify_server_cert(
                &fresh.cert_der.into(),
                &[],
                &rustls::pki_types::ServerName::try_from("localhost").unwrap(),
                &[],
                rustls::pki_types::UnixTime::now(),
            )
            .unwrap();
    }
    #[test]
    fn interrupted_renewal_recovers_previous_identity_without_rotating_ca() {
        let temp = crate::testing::TempDir::new("tls-renew-recover");
        let old = prepare(temp.path(), "fixture").unwrap();
        fs::rename(
            temp.path().join("server-tls"),
            temp.path().join("server-tls.previous"),
        )
        .unwrap();
        assert_eq!(
            prepare(temp.path(), "fixture").unwrap().fingerprint,
            old.fingerprint
        );
    }
    #[test]
    fn removal_also_erases_the_same_ca_backup_after_an_interrupted_renewal(){
        let temp=crate::testing::TempDir::new("tls-remove-backup");let identity=prepare(temp.path(),"fixture").unwrap();
        let previous=temp.path().join("server-tls.previous");private_directory(&previous).unwrap();
        for file in fs::read_dir(temp.path().join("server-tls")).unwrap(){let file=file.unwrap();fs::copy(file.path(),previous.join(file.file_name())).unwrap();}
        fs::write(temp.path().join("agention.db"),b"retained fixture database").unwrap();forget(temp.path(),"fixture",&identity.fingerprint).unwrap();
        assert!(!previous.exists());assert!(!temp.path().join("server-tls").exists());assert_eq!(fs::read(temp.path().join("agention.db")).unwrap(),b"retained fixture database");
    }
    #[test]
    fn changed_material_is_refused_without_replacing_identity() {
        let temp = crate::testing::TempDir::new("tls-changed");
        let a = prepare(temp.path(), "fixture").unwrap();
        fs::write(&a.cert_path, b"changed fixture certificate").unwrap();
        assert!(prepare(temp.path(), "fixture").is_err());
        assert_eq!(
            fs::read(&a.cert_path).unwrap(),
            b"changed fixture certificate"
        );
        assert!(prepare(temp.path(), "another").is_err());
    }
    #[cfg(unix)]
    #[test]
    fn symlinked_identity_directory_never_writes_to_target() {
        let root = crate::testing::TempDir::new("tls-symlink-root");
        let outside = crate::testing::TempDir::new("tls-symlink-outside");
        std::os::unix::fs::symlink(outside.path(), root.path().join("server-tls")).unwrap();
        assert!(prepare(root.path(), "fixture").is_err());
        assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
    }
}
