//! Node's process-wide extra trust is host-owned public material, never a WIT
//! variable or a copy of private PEM blocks. Preserve operator/profile roots.
use crate::extensions::env::ApprovedAgentCa;
use base64::{engine::general_purpose::STANDARD, Engine};
use rustls::pki_types::{pem::PemObject, CertificateDer};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_CERTS: usize = 1024;
fn error() -> String {
    "Could not preserve the agent's existing extra certificate roots. Check NODE_EXTRA_CA_CERTS in its profile before starting it.".into()
}
fn add(certificates: &mut BTreeMap<String, Vec<u8>>, bytes: &[u8]) -> Result<(), String> {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from(bytes.to_vec()))
        .map_err(|_| error())?;
    certificates.insert(format!("{:x}", Sha256::digest(bytes)), bytes.to_vec());
    if certificates.len() > MAX_CERTS {
        return Err(error());
    }
    Ok(())
}
fn pem(certificates: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut output = String::new();
    for der in certificates.values() {
        output.push_str("-----BEGIN CERTIFICATE-----\n");
        for line in STANDARD.encode(der).as_bytes().chunks(64) {
            output.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
            output.push('\n');
        }
        output.push_str("-----END CERTIFICATE-----\n");
    }
    output.into_bytes()
}
fn private_child(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let path = parent.join(name);
    match fs::create_dir(&path) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(_) => return Err(error()),
    }
    super::private_dir(&path).map_err(|_| error())?;
    Ok(path)
}
/// No work is performed without a host-approved certificate. `existing` follows
/// Node's usual cwd-relative path semantics, and is read once with a hard bound.
pub fn bundle(
    root: &Path,
    cwd: &Path,
    existing: Option<&OsStr>,
    approved: &[ApprovedAgentCa],
) -> Result<PathBuf, String> {
    if approved.is_empty() {
        return Err("No native-approved local certificate is available.".into());
    }
    let mut certificates = BTreeMap::new();
    if let Some(existing) = existing.filter(|p| !p.is_empty()) {
        let path = Path::new(existing);
        let path = if path.is_absolute() {
            path.to_owned()
        } else {
            cwd.join(path)
        };
        let file = fs::File::open(path).map_err(|_| error())?;
        if !file.metadata().map_err(|_| error())?.is_file() {
            return Err(error());
        }
        let mut bytes = Zeroizing::new(Vec::new());
        file.take((MAX_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| error())?;
        if bytes.len() > MAX_BYTES {
            return Err(error());
        }
        for cert in CertificateDer::pem_slice_iter(&bytes) {
            add(&mut certificates, cert.map_err(|_| error())?.as_ref())?;
        }
        if certificates.is_empty() {
            return Err(error());
        }
    }
    for ca in approved {
        if format!("{:x}", Sha256::digest(&ca.certificate_der)) != ca.fingerprint {
            return Err(
                "The approved local certificate fingerprint changed. Run local server setup again."
                    .into(),
            );
        }
        add(&mut certificates, &ca.certificate_der)?;
    }
    let output = pem(&certificates);
    if output.len() > MAX_BYTES {
        return Err(error());
    }
    let cache = private_child(root, "cache")?;
    let parent = private_child(&cache, "agent-ca")?;
    let name = format!("{:x}", Sha256::digest(&output));
    let destination = parent.join(&name);
    if !destination.exists() {
        let stage = parent.join(format!(".stage-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&stage).map_err(|_| error())?;
        super::private_dir(&stage).map_err(|_| error())?;
        let result = (|| {
            fs::write(stage.join("certificates.pem"), &output).map_err(|_| error())?;
            match super::publish_dir_new(&stage, &destination) {
                Ok(()) => Ok(()),
                Err(_) if destination.is_dir() => Ok(()),
                Err(_) => Err(error()),
            }
        })();
        let _ = fs::remove_dir_all(&stage);
        result?;
    }
    let metadata = fs::symlink_metadata(&destination).map_err(|_| error())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(error());
    }
    let path = destination.join("certificates.pem");
    let metadata = fs::symlink_metadata(&path).map_err(|_| error())?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() != output.len() as u64
        || fs::read(&path).map_err(|_| error())? != output
    {
        return Err(error());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ca() -> (ApprovedAgentCa, String) {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["localhost".into()]).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let cert = params.self_signed(&key).unwrap();
        let certificate_der = cert.der().to_vec();
        (
            ApprovedAgentCa {
                fingerprint: format!("{:x}", Sha256::digest(&certificate_der)),
                certificate_der,
            },
            format!("{}{}", cert.pem(), key.serialize_pem()),
        )
    }
    #[test]
    fn preserves_public_roots_deduplicates_and_never_copies_private_keys() {
        let temp = crate::testing::TempDir::new("agent-ca");
        let (local, _) = ca();
        let (profile, profile_pem) = ca();
        fs::write(temp.path().join("profile.pem"), profile_pem).unwrap();
        let path = bundle(
            temp.path(),
            temp.path(),
            Some(OsStr::new("profile.pem")),
            &[local.clone(), local.clone()],
        )
        .unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("PRIVATE KEY"));
        let certs: Vec<_> = CertificateDer::pem_slice_iter(&bytes)
            .map(Result::unwrap)
            .collect();
        assert_eq!(certs.len(), 2);
        assert!(certs.iter().any(|c| c.as_ref() == profile.certificate_der));
        assert!(certs.iter().any(|c| c.as_ref() == local.certificate_der));
        assert_eq!(
            path,
            bundle(
                temp.path(),
                temp.path(),
                Some(OsStr::new("profile.pem")),
                &[local]
            )
            .unwrap()
        );
    }
    #[test]
    fn refuses_changed_fingerprint_missing_profile_and_invalid_roots() {
        let temp = crate::testing::TempDir::new("agent-ca-refusal");
        let (mut local, _) = ca();
        assert!(bundle(
            temp.path(),
            temp.path(),
            Some(OsStr::new("missing.pem")),
            &[local.clone()]
        )
        .is_err());
        fs::write(
            temp.path().join("invalid.pem"),
            "private data, not a certificate",
        )
        .unwrap();
        assert!(bundle(
            temp.path(),
            temp.path(),
            Some(OsStr::new("invalid.pem")),
            &[local.clone()]
        )
        .is_err());
        local.fingerprint = "changed".into();
        assert!(bundle(temp.path(), temp.path(), None, &[local]).is_err());
    }
}
