//! Native orchestration with a fake trust backend and temporary app data only.
//! No OS trust changes, Node processes, browsers or real credentials.
use super::*;
use crate::platform::secrets::SecretStore;
use gpui::{TestAppContext, VisualTestContext};
use pitwall_core::{
    extensions::permissions::{Decision, PROGRAMS},
    testing::TempDir,
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicUsize,
    time::{Duration, Instant},
};
#[derive(Default)]
struct FakeTrust(AtomicUsize);
impl TrustBackend for FakeTrust {
    fn details(&self, _: &PublicIdentity) -> Result<Vec<String>, String> {
        Ok(vec![
            "Fixture-only user-store trust. No native OS action is run.".into(),
        ])
    }
    fn is_trusted(&self, _: &PublicIdentity) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
    fn remove(&self, _: &PublicIdentity, _: &AtomicBool) -> Result<(), String> {
        self.0.store(0, Ordering::SeqCst);
        Ok(())
    }
    fn install(&self, _: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        if cancelled.load(Ordering::Acquire) {
            return Err("cancelled".into());
        }
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
struct Fixture {
    tile: Entity<crate::tiles::TileView>,
    approvals: Arc<pitwall_daemon::Approvals>,
    trust: Arc<FakeTrust>,
    secrets: Arc<crate::platform::secrets::Memory>,
}
fn put(root: &Path) {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../pitwall-tile-host/tests/fixtures/programs");
    let to = root.join("extensions/programs");
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(from.join("tile.wasm"), to.join("tile.wasm")).unwrap();
    let mut m: serde_json::Value =
        serde_json::from_slice(&std::fs::read(from.join("extension.json")).unwrap()).unwrap();
    m["settings"].as_array_mut().unwrap().extend([serde_json::json!({"key":"server","type":"url","label":"Server"}),serde_json::json!({"key":"listen","type":"text","label":"Listener","default":"127.0.0.1:8443"})]);
    m["permissions"]["net"] =
        serde_json::json!({"reason":"Connect this fixture","hosts":["{setting:server}"]});
    m["permissions"]["programs"]["commands"] = serde_json::json!([{"command":"helper","args":["serve","{setting:server}","{setting:listen}",local_https::CERT_ARG,local_https::KEY_ARG]}]);
    std::fs::write(to.join("extension.json"), serde_json::to_vec(&m).unwrap()).unwrap();
}
fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < end, "no {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn open<'a>(root: &Path, cx: &'a mut TestAppContext) -> (Fixture, &'a mut VisualTestContext) {
    put(root);
    let approvals = pitwall_daemon::Approvals::new(Duration::from_secs(20));
    let trust = Arc::new(FakeTrust::default());
    let secrets = Arc::new(crate::platform::secrets::Memory::default());
    let (a, t, s) = (approvals.clone(), trust.clone(), secrets.clone());
    let root = root.to_path_buf();
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        super::super::set_test_secret_store(s, cx);
        crate::extensions::init(Some(root.clone()), cx);
        crate::extensions::catalog::set_bundle(None, cx);
        cx.set_global(crate::tiles::DataDir(root.clone()));
        cx.set_global(super::super::programs::ApprovalSource(a));
        cx.set_global(TrustSource(t));
        crate::accounts::model(cx).update(cx, |m, _| {
            m.set_paths(pitwall_core::paths::Paths::new(root))
        });
        crate::ui_state::update(cx, |u| {
            *u = std::mem::take(u)
                .set_extension("programs", true)
                .with_extension("programs", |p| {
                    p.grants.insert(PROGRAMS.into(), Decision::now(true));
                    p.grants.insert("net".into(), Decision::now(true));
                })
        });
        super::super::follow(cx);
    });
    let (tile, cx) =
        cx.add_window_view(|_, cx| crate::tiles::TileView::new("programs", "main", cx));
    until(cx, "the old signed-world fixture", |cx| {
        tile.read_with(cx, |t, _| t.texts())
            .iter()
            .any(|s| s == "Ready")
    });
    (
        Fixture {
            tile,
            approvals,
            trust,
            secrets,
        },
        cx,
    )
}
fn begin(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let generation = super::super::programs::generation("programs", cx).unwrap();
        request(
            "programs",
            generation,
            Plan {
                program: "server".into(),
                port: 8443,
                origin_setting: "server".into(),
                listen_setting: "listen".into(),
            },
            cx,
        );
    });
}
fn answer(f: &Fixture, allow: bool) {
    let ask = f
        .approvals
        .pending()
        .into_iter()
        .find(|a| a.action.starts_with("local-https:") || a.action.starts_with("local-https-remove:"))
        .unwrap();
    assert!(ask.always.is_none());
    f.approvals
        .answer(&pitwall_proto::ApprovalAnswer {
            id: ask.id,
            allow,
            remember: false,
        })
        .unwrap();
}
fn finished(cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| model(cx).read(cx).pending.is_empty())
}
#[gpui::test]
fn approval_is_required_and_success_preserves_old_keys_and_binds_only_owned_tls_process(
    cx: &mut TestAppContext,
) {
    let temp = TempDir::new("tls-native-approved");
    let (f, cx) = open(temp.path(), cx);
    cx.update(|_, cx| {
        super::super::connections::set_setting_value(
            "programs",
            "server",
            Some("https://old.example".into()),
            cx,
        )
        .unwrap();
    });
    let old =
        cx.update(|_, cx| super::super::connections::settings_target("programs", cx).unwrap());
    let secret_account =
        cx.update(|_, cx| crate::extensions::account(old.secrets_name(), "token", cx));
    f.secrets
        .set(&secret_account, "fixture-old-private-key")
        .unwrap();
    begin(cx);
    until(cx, "explicit native trust review", |_| {
        !f.approvals.pending().is_empty()
    });
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 0);
    assert!(f.approvals.pending()[0]
        .details
        .iter()
        .any(|s| s.contains("Public CA SHA-256")));
    assert_eq!(
        cx.update(
            |_, cx| super::super::connections::settings_values("programs", cx)["server"].clone()
        ),
        "https://old.example"
    );
    answer(&f, true);
    until(cx, "trusted local setup", finished);
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 1);
    assert_eq!(
        f.secrets.get(&secret_account).unwrap().as_deref(),
        Some("fixture-old-private-key")
    );
    let now =
        cx.update(|_, cx| super::super::connections::settings_target("programs", cx).unwrap());
    assert_ne!(old.id, now.id);
    assert_eq!(now.values["server"], "https://localhost:8443");
    assert!(now.secrets_set.is_empty());
    cx.update(|_, cx| {
        let m = model(cx);
        let entry = m
            .read(cx)
            .entries
            .get(&("programs".into(), "server".into()))
            .unwrap();
        assert!(!entry.authority.is_active());
        let generation = entry.generation;
        let plan = entry.plan.clone();
        let i = entry.identity.clone();
        let command = Prepared {
            program: "fixture-never-run".into(),
            args: vec![
                plan.origin(),
                plan.listen(),
                i.cert_path.to_string_lossy().into_owned(),
                i.key_path.to_string_lossy().into_owned(),
            ],
            env: vec![],
            cwd: temp.path().into(),
            private_output: false,
        };
        process_changed(
            "programs",
            generation,
            ProcessState {
                name: "server".into(),
                status: Status {
                    state: State::Running,
                    pid: None,
                    ..Default::default()
                },
                command: Some(command.clone()),
                listen: Some(plan.listen()),
            },
            cx,
        );
        assert!(!m.read(cx).entries[&("programs".into(), "server".into())]
            .authority
            .is_active());
        process_changed(
            "programs",
            generation,
            ProcessState {
                name: "server".into(),
                status: Status {
                    state: State::Running,
                    pid: Some(123),
                    ..Default::default()
                },
                command: Some(command),
                listen: Some(plan.listen()),
            },
            cx,
        );
        assert!(m.read(cx).entries[&("programs".into(), "server".into())]
            .authority
            .is_active());
        revoke("programs", Some("server"), cx);
        assert!(!m.read(cx).entries[&("programs".into(), "server".into())]
            .authority
            .is_active());
    });
    let _ = f.tile;
}
#[gpui::test]
fn denial_and_configuration_change_before_approval_never_install_trust(cx: &mut TestAppContext) {
    let temp = TempDir::new("tls-native-denied");
    let (f, cx) = open(temp.path(), cx);
    begin(cx);
    until(cx, "native review", |_| !f.approvals.pending().is_empty());
    answer(&f, false);
    until(cx, "declined task", finished);
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 0);
    begin(cx);
    until(cx, "new review", |_| !f.approvals.pending().is_empty());
    cx.update(|_, cx| {
        super::super::connections::set_setting_value(
            "programs",
            "server",
            Some("https://changed.example".into()),
            cx,
        )
        .unwrap()
    });
    until(cx, "stale setup cancellation", finished);
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 0);
    assert_eq!(
        cx.update(
            |_, cx| super::super::connections::settings_values("programs", cx)["server"].clone()
        ),
        "https://changed.example"
    );
}

#[gpui::test]
fn approved_identity_resumes_only_after_read_only_trust_verification(cx: &mut TestAppContext) {
    let temp = TempDir::new("tls-native-resume");
    let (f, cx) = open(temp.path(), cx);
    begin(cx);
    until(cx, "native review", |_| !f.approvals.pending().is_empty());
    answer(&f, true);
    until(cx, "first approval", finished);
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 1);
    cx.update(|_, cx| {
        model(cx).update(cx, |m, _| m.entries.clear());
    });
    begin(cx);
    until(cx, "approved resume", finished);
    assert!(f.approvals.pending().is_empty());
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 1);
    // A receipt alone never substitutes for current user-store trust.
    f.trust.0.store(0, Ordering::SeqCst);
    cx.update(|_, cx| {
        model(cx).update(cx, |m, _| m.entries.clear());
    });
    begin(cx);
    until(cx, "renewed trust review", |_| {
        !f.approvals.pending().is_empty()
    });
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 0);
    answer(&f, false);
    until(cx, "declined renewed trust", finished);
}

#[gpui::test]
fn removing_local_trust_requires_approval_and_keeps_database_and_saved_keys(
    cx: &mut TestAppContext,
) {
    let temp = TempDir::new("tls-native-remove");
    let (f, cx) = open(temp.path(), cx);
    begin(cx);
    until(cx, "initial native review", |_| {
        !f.approvals.pending().is_empty()
    });
    answer(&f, true);
    until(cx, "local setup", finished);
    let saved_key=cx.update(|_,cx|{let connection=super::super::connections::settings_target("programs",cx).unwrap();crate::extensions::account(connection.secrets_name(),"token",cx)});
    f.secrets.set(&saved_key,"fixture-retained-local-key").unwrap();
    let data = cx.update(|_, cx| super::super::service::data_dir("programs", cx).unwrap());
    std::fs::write(data.join("agention.db"), b"retained local database").unwrap();
    cx.update(|_, cx| remove_setup("programs", cx));
    until(cx, "removal approval", |_| {
        !f.approvals.pending().is_empty()
    });
    assert!(data.join("server-tls/key.pem").exists());
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 1);
    answer(&f, true);
    until(cx, "trust removed", |cx| {
        !cx.update(|_, cx| has_setup("programs", cx))
    });
    assert_eq!(f.trust.0.load(Ordering::SeqCst), 0);
    assert!(!data.join("server-tls").exists());
    assert_eq!(f.secrets.get(&saved_key).unwrap().as_deref(),Some("fixture-retained-local-key"));
    assert_eq!(
        std::fs::read(data.join("agention.db")).unwrap(),
        b"retained local database"
    );
}

struct PartialTrust;
impl TrustBackend for PartialTrust{
    fn details(&self,_:&PublicIdentity)->Result<Vec<String>,String>{Ok(vec!["Fixture: installation succeeds but subsequent verification fails.".into()])}
    fn install(&self,_:&PublicIdentity,_:&AtomicBool)->Result<(),String>{Err("Simulated partial trust verification failure.".into())}
    fn remove(&self,_:&PublicIdentity,_:&AtomicBool)->Result<(),String>{Ok(())}
}
#[gpui::test]
fn failed_trust_installation_still_exposes_native_cleanup_without_a_connection(cx:&mut TestAppContext){
    let temp=TempDir::new("tls-native-partial");let(f,cx)=open(temp.path(),cx);cx.update(|_,cx|cx.set_global(TrustSource(Arc::new(PartialTrust))));begin(cx);
    until(cx,"native review",|_|!f.approvals.pending().is_empty());answer(&f,true);until(cx,"partial installation stopped",finished);
    assert!(cx.update(|_,cx|super::super::connections::list("programs",cx).is_empty()));
    assert!(cx.update(|_,cx|has_setup("programs",cx)),"a partially changed trust store must remain removable");
    cx.update(|_,cx|remove_setup("programs",cx));until(cx,"cleanup review",|_|!f.approvals.pending().is_empty());answer(&f,true);
    until(cx,"partial trust cleaned",|cx|!cx.update(|_,cx|has_setup("programs",cx)));
}
