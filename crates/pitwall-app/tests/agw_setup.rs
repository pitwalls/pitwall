//! Opt-in smoke test with the released CLI, no configured workstation or VM.
//! Set PITWALL_TEST_AGW to an absolute path to agw from agentworks-cli==0.22.0
//! and PITWALL_TEST_CLI to a built pitwall-cli. Run with
//! cargo test -p pitwall-app --test agw_setup -- --ignored
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use pitwall_core::exec::LocalExec;
use pitwall_core::paths::Paths;
use pitwall_core::testing::{FakeProvider, ManualClock, MemStore, RecordingSink, TempDir};
use pitwall_core::{Deps, Engine};
use pitwall_daemon::{serve, Approvals, Config, ProcessIdentity};
use pitwall_providers::agw::{AgwConfig, AgwProvider};

#[test]
#[ignore = "requires an isolated Agentworks 0.22.0 installation and a built Pitwall CLI"]
fn race_engineer_preflight_uses_real_agentworks_without_a_vm() {
    let dir = TempDir::new("agw");
    let home = dir.path();
    let agw =
        std::path::PathBuf::from(std::env::var_os("PITWALL_TEST_AGW").expect("PITWALL_TEST_AGW"));
    assert!(agw.is_absolute() && agw.is_file());
    let cli = std::env::var_os("PITWALL_TEST_CLI").expect("PITWALL_TEST_CLI");
    std::os::unix::fs::symlink(&agw, home.join("real-agw")).unwrap();
    // Run only listing commands against a throwaway HOME. The wrapper also
    // prevents an accidentally added write from reaching the real executable.
    let wrapper = home.join("agw");
    std::fs::write(
        &wrapper,
        r#"#!/bin/sh
set -eu
base=$(dirname "$0")
case "$*" in
  *--version|*"resource list "*|*"vm list "*) ;;
  *) exit 80 ;;
esac
exec /usr/bin/env -i HOME="$base" PATH=/usr/bin:/bin:/usr/sbin "$base/real-agw" "$@"
"#,
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
    let init = Command::new(&agw)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin:/usr/sbin")
        .args(["--non-interactive", "config", "init"])
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let mut cfg = AgwConfig::new(home.join("hold"), Err("no holder in setup test".into()));
    cfg.agw = Some(wrapper);
    let engine = Engine::open(Deps {
        paths: Paths::new(home.join("pitwall")),
        events: RecordingSink::new(),
        clock: ManualClock::new(1),
        store: MemStore::with(vec![]),
        providers: vec![
            FakeProvider::named("local", "local", Arc::new(LocalExec)),
            Arc::new(AgwProvider::new(cfg)),
        ],
    });
    let config = Config {
        socket: home.join("s"),
        version: "test".into(),
        settings: None,
        workspace: None,
        viewer: None,
        events: None,
        extensions: None,
        ext_backend: None,
    };
    let approvals = Approvals::new(Duration::from_secs(2));
    let server = serve(
        engine.clone(),
        approvals.clone(),
        ProcessIdentity::new(engine),
        config,
    )
    .unwrap();
    let run = |action: &str| {
        let output = Command::new(&cli)
            .env_clear()
            .env("HOME", home)
            .arg("--socket")
            .arg(server.path())
            .args(["machine", action])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let report = run("preflight");
    assert_eq!(report["version"], "0.22.0", "{report}");
    let choices = &report["choices"];
    for field in ["templates", "adminTemplates"] {
        assert!(
            choices[field]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "default"),
            "{report}"
        );
    }
    assert!(!choices["sites"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "wsl2"));
    let machines = run("list");
    for provider in ["local", "agw"] {
        assert!(
            machines
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["provider"] == provider && p["error"].is_null()),
            "{machines}"
        );
    }
    assert!(approvals.pending().is_empty());
}
