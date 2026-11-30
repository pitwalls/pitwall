//! Only temporary fixture keys; no default profile, app socket or user key.
use std::process::{Command, Stdio};

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pitwall-cli"));
    command.stdin(Stdio::null()).env_remove("PITWALL_SIGN_PASSWORD").env_remove("PITWALL_SIGN_KEY");
    command
}

#[test]
fn headless_setup_requires_a_nonempty_password_without_creating_anything() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("fixture-keys");
    for password in [None, Some(String::new()), Some("x".repeat(4097))] {
        let mut command = cli();
        command.args(["catalog", "setup", "--directory"]).arg(&directory);
        if let Some(password) = &password { command.env("PITWALL_SIGN_PASSWORD", password); }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        assert!(!directory.exists());
        assert!(output.stdout.is_empty());
        if let Some(password) = password.filter(|p| !p.is_empty()) { assert!(!String::from_utf8_lossy(&output.stderr).contains(&password)); }
    }
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn headless_setup_prints_only_public_metadata_and_refuses_reuse() {
    use pitwall_core::extensions::signing;
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("fixture-keys");
    let password = "temporary-integration-fixture-password";
    let run = || cli().args(["catalog", "setup", "--directory"]).arg(&directory).env("PITWALL_SIGN_PASSWORD", password).output().unwrap();
    let output = run();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(metadata["keys"].as_array().unwrap().len(), 4);
    assert!(!String::from_utf8_lossy(&output.stdout).contains(password));
    for role in ["publisher", "index-current", "index-next", "review"] {
        let encrypted = std::fs::read_to_string(directory.join(format!("{role}.key"))).unwrap();
        assert!(!String::from_utf8_lossy(&output.stdout).contains(&encrypted));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(&encrypted));
        let key = signing::decrypt_key(&encrypted, password).unwrap();
        assert_eq!(std::fs::read_to_string(directory.join(format!("{role}.pub"))).unwrap().trim(), signing::public_key(&key));
    }
    let before = std::fs::read(directory.join("publisher.key")).unwrap();
    assert!(!run().status.success());
    assert_eq!(std::fs::read(directory.join("publisher.key")).unwrap(), before);
}
