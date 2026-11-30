//! Offline catalog key setup. Only explicit operator-selected paths are used.
use std::io::{IsTerminal, Write};
use std::path::Path;

use pitwall_client::Error;
use pitwall_core::{extensions::signing, platform};
use pitwall_proto::{code, ErrorBody};
use serde_json::json;

use crate::Output;

const ROLES: [&str; 4] = ["publisher", "index-current", "index-next", "review"];

fn failed(message: impl Into<String>) -> Error { Error::Server(ErrorBody::new(code::BAD_PARAMS, message.into())) }

/// Prompt on the terminal; environment use is explicit for headless workflows.
pub fn password(confirm: bool) -> Result<zeroize::Zeroizing<String>, String> {
    password_from("PITWALL_SIGN_PASSWORD", confirm)
}
fn password_from(variable: &str, confirm: bool) -> Result<zeroize::Zeroizing<String>, String> {
    let password = match std::env::var(variable) {
        Ok(value) => zeroize::Zeroizing::new(value),
        Err(std::env::VarError::NotUnicode(_)) => return Err(format!("{variable} must be UTF-8.")),
        Err(_) => {
            if !std::io::stdin().is_terminal() { return Err(format!("A password is required: use a terminal or set {variable} for headless use.")); }
            let value = zeroize::Zeroizing::new(rpassword::prompt_password("Signing key password: ").map_err(|_| "Could not read the signing key password.".to_string())?);
            if confirm && zeroize::Zeroizing::new(rpassword::prompt_password("Confirm password: ").map_err(|_| "Could not read password confirmation.".to_string())?) != value {
                return Err("Passwords do not match. Nothing was created.".into());
            }
            value
        }
    };
    if password.is_empty() || password.len() > 4096 { return Err("The signing password must contain 1–4096 UTF-8 bytes.".into()); }
    Ok(password)
}

pub fn setup(directory: &Path) -> Result<Output, Error> {
    // Refuse existing paths before prompting or generating anything.
    new_destination(directory).map_err(failed)?;
    let password = password(true).map_err(failed)?;
    setup_with(directory, || {
        let key = signing::generate()?;
        Ok((signing::encrypt_key(&key, &password)?, signing::public_key(&key)))
    }).map_err(failed)
}
fn new_destination(directory: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(directory) {
        Ok(_) => Err(format!("{} already exists. Choose a new directory; no files were changed.", directory.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = directory.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            let canonical = std::fs::canonicalize(parent).map_err(|e| format!("Cannot resolve signing directory parent {}: {e}", parent.display()))?;
            for ancestor in canonical.ancestors() {
                let checkout = std::fs::symlink_metadata(ancestor.join(".git")).is_ok();
                let bare = ancestor.join("HEAD").is_file() && ancestor.join("objects").is_dir() && ancestor.join("refs").is_dir();
                if checkout || bare { return Err("Signing keys must be outside Git repositories, including linked worktrees. Choose another directory.".into()); }
            }
            Ok(())
        }
        Err(e) => Err(format!("Cannot check {}: {e}", directory.display())),
    }
}
fn setup_with(directory: &Path, mut generate: impl FnMut() -> Result<(String, String), String>) -> Result<Output, String> {
    new_destination(directory)?;
    let parent = directory.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let staged = tempfile::Builder::new().prefix(".pitwall-catalog-").tempdir_in(parent).map_err(|e| format!("Cannot stage signing keys in {}: {e}", parent.display()))?;
    platform::private_dir(staged.path()).map_err(|e| format!("Cannot make the signing directory private: {e}"))?;
    let mut roles = Vec::new();
    let mut human = format!("Created private signing keys in {}. Keep this directory outside repositories and back it up securely.\n", directory.display());
    for role in ROLES {
        let (encrypted, public) = generate()?;
        let key_id = signing::key_id(&public)?;
        for (suffix, content) in [("key", encrypted), ("pub", format!("{public}\n"))] {
            let path = staged.path().join(format!("{role}.{suffix}"));
            // tempfile creates a private file; no existing path is replaced.
            let mut file = tempfile::NamedTempFile::new_in(staged.path()).map_err(|e| e.to_string())?;
            file.write_all(content.as_bytes()).and_then(|()| file.as_file().sync_all()).map_err(|e| e.to_string())?;
            file.persist_noclobber(&path).map_err(|e| format!("Cannot write {role}.{suffix}: {}", e.error))?;
        }
        roles.push(json!({ "role": role, "key": directory.join(format!("{role}.key")), "publicKey": directory.join(format!("{role}.pub")), "keyId": key_id }));
        human.push_str(&format!("  {role}: {role}.key / {role}.pub (key {key_id})\n"));
    }
    platform::publish_dir_new(staged.path(), directory).map_err(|e| format!("Cannot publish signing directory {}: {e}. Nothing was replaced.", directory.display()))?;
    human.push_str(&format!("\nSign a package: pitwall extension sign <file.pwtile> --key {}\nPublic .pub files may be shared; encrypted .key files and their password must stay private.\n", directory.join("publisher.key").display()));
    Ok(Output { json: json!({ "directory": directory, "keys": roles }), human, failed: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwall_core::testing::TempDir;

    #[test]
    fn creates_four_distinct_encrypted_pairs_and_no_secret_output() {
        let root = TempDir::new("catalog-setup"); let directory = root.path().join("keys");
        let password = "fixture-password-only";
        let out = setup_with(&directory, || { let key = signing::generate()?; Ok((signing::encrypt_key(&key, password)?, signing::public_key(&key))) }).unwrap();
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 8);
        let mut publics = std::collections::BTreeSet::new();
        for role in ROLES {
            let text = std::fs::read_to_string(directory.join(format!("{role}.key"))).unwrap();
            let key = signing::decrypt_key(&text, password).unwrap();
            let public = std::fs::read_to_string(directory.join(format!("{role}.pub"))).unwrap();
            assert_eq!(public.trim(), signing::public_key(&key));
            assert!(publics.insert(public));
            assert!(!out.human.contains(&text)); assert!(!out.json.to_string().contains(&text));
            assert!(signing::decrypt_key(&text, "wrong-password").is_err());
            #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(directory.join(format!("{role}.key"))).unwrap().permissions().mode() & 0o777, 0o600); }
        }
        assert!(!out.human.contains(password)); assert!(!out.json.to_string().contains(password));
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(directory).unwrap().permissions().mode() & 0o777, 0o700); }
    }
    #[test]
    fn existing_paths_and_partial_generation_never_publish_or_replace() {
        let root = TempDir::new("catalog-setup-rollback"); let directory = root.path().join("keys");
        std::fs::create_dir(&directory).unwrap(); std::fs::write(directory.join("keep"), "unchanged").unwrap();
        assert!(setup_with(&directory, || panic!("no generation for existing path")).is_err());
        assert_eq!(std::fs::read_to_string(directory.join("keep")).unwrap(), "unchanged");
        std::fs::remove_dir_all(&directory).unwrap();
        let mut generated = 0;
        let result = setup_with(&directory, || { generated += 1; if generated == 2 { return Err("injected generation failure".into()); } let key = signing::generate()?; Ok((signing::encrypt_key(&key, "fixture-only")?, signing::public_key(&key))) });
        assert!(result.is_err()); assert!(!directory.exists()); assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
    #[test]
    fn repository_parents_and_linked_worktrees_are_refused() {
        let root = TempDir::new("catalog-repository-check");
        for (name, linked) in [("checkout", false), ("worktree", true)] {
            let checkout = root.path().join(name); std::fs::create_dir(&checkout).unwrap();
            if linked { std::fs::write(checkout.join(".git"), "gitdir: ../metadata/worktrees/fixture").unwrap(); }
            else { std::fs::create_dir(checkout.join(".git")).unwrap(); }
            let nested = checkout.join("nested"); std::fs::create_dir(&nested).unwrap();
            assert!(setup_with(&nested.join("keys"), || panic!("no generation inside repository")).is_err());
        }
        #[cfg(unix)] {
            let alias = root.path().join("alias");
            std::os::unix::fs::symlink(root.path().join("checkout/nested"), &alias).unwrap();
            assert!(new_destination(&alias.join("keys")).is_err(), "canonical parent catches symlink into checkout");
        }
        assert!(new_destination(&root.path().join("outside")).is_ok());
    }
    #[test]
    fn publication_race_cannot_replace_an_existing_directory() {
        let root = TempDir::new("catalog-setup-race"); let directory = root.path().join("keys");
        let mut generated = 0;
        let result = setup_with(&directory, || {
            generated += 1;
            if generated == 4 { std::fs::create_dir(&directory).unwrap(); std::fs::write(directory.join("keep"), "winner").unwrap(); }
            let key = signing::generate()?; Ok((signing::encrypt_key(&key, "fixture-only")?, signing::public_key(&key)))
        });
        assert!(result.is_err()); assert_eq!(std::fs::read_to_string(directory.join("keep")).unwrap(), "winner");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1, "staged secrets cleaned up");
    }
}
