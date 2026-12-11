use super::*;
use crate::{Approvals, Config, ProcessIdentity, ViewerBackend};
use pitwall_core::{
    extensions::activity::Via,
    provider::Provider,
    store::Store,
    testing::{FakeExec, Harness},
};
use pitwall_proto::{
    ApprovalAnswer, ApprovalView, TerminalShow, TerminalTarget, ViewerShow, ViewerShown,
};
use serde_json::json;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

#[derive(Default)]
struct Backend {
    shows: Mutex<Vec<TerminalShow>>,
    moved: AtomicBool,
    fail: AtomicBool,
}
impl ViewerBackend for Backend {
    fn mirrored(&self, _: &str) -> Option<String> {
        None
    }
    fn show(&self, _: &ViewerShow) -> Result<ViewerShown, ErrorBody> {
        unreachable!()
    }
    fn terminal_target(
        &self,
        anchor: Option<&str>,
        place: ViewerPlace,
    ) -> Result<TerminalTarget, ErrorBody> {
        Ok(TerminalTarget {
            window: "test-window".into(),
            space: "work".into(),
            pane: if self.moved.load(Ordering::SeqCst) {
                "moved"
            } else {
                "caller"
            }
            .into(),
            anchor: anchor.map(String::from),
            place,
        })
    }
    fn show_terminal(&self, r: &TerminalShow) -> Result<String, ErrorBody> {
        self.shows.lock().unwrap().push(r.clone());
        if self.fail.load(Ordering::SeqCst) {
            Err(ErrorBody::new(code::NOT_FOUND, "pane moved"))
        } else {
            Ok("test-window".into())
        }
    }
}
fn setup() -> (Harness, Arc<FakeExec>, Arc<Server>, Arc<Backend>) {
    let exec = FakeExec::new();
    exec.dir(&pitwall_core::paths::home().to_string_lossy());
    let h = Harness::with_exec(vec![], exec.clone());
    h.provider.set_caps(pitwall_core::provider::ProviderCaps {
        local_process: true,
        ..h.provider.caps()
    });
    let backend = Arc::new(Backend::default());
    let s = crate::build(
        h.engine.clone(),
        Approvals::new(Duration::from_secs(3)),
        ProcessIdentity::new(h.engine.clone()),
        Config {
            socket: h.dir.path().join("unused"),
            version: "fixture".into(),
            viewer: Some(backend.clone()),
            settings: None,
            workspace: None,
            events: None,
            extensions: None,
            ext_backend: None,
        },
    );
    (h, exec, s, backend)
}
fn ui() -> Caller {
    Caller {
        ui: true,
        ..Caller::outside()
    }
}
fn call(s: &Server, caller: &Caller, m: &str, v: Value) -> Res {
    s.call_as(caller, m, v, Via::Socket)
}
fn metadata(h: &Harness, name: &str) -> Value {
    let cert = h.dir.path().join("certificate with spaces.pem");
    std::fs::write(&cert, "fixture-only private material sentinel").unwrap();
    json!({"name":name,"userName":"Build bot","email":"bot@example.com","azureBot":{"tenantId":"11111111-1111-1111-1111-111111111111","clientId":"22222222-2222-2222-2222-222222222222","certificate":cert}})
}
fn identity(h: &Harness, s: &Server) -> GitIdentity {
    let v = call(
        s,
        &ui(),
        method::GIT_IDENTITY_CREATE,
        metadata(h, "Build bot"),
    )
    .unwrap();
    find(&load(s).unwrap(), v["id"].as_str().unwrap()).unwrap()
}
fn cache(g: &GitIdentity) {
    let b = g.azure_bot.as_ref().unwrap();
    let dir = Path::new(&g.dir).join("azure");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("azureProfile.json"),json!({"subscriptions":[{"tenantId":b.tenant_id,"user":{"name":b.client_id,"type":"servicePrincipal"}}]}).to_string()).unwrap();
}
fn ask(s: &Server) -> ApprovalView {
    let until = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(a) = s.approvals.pending().first() {
            return a.clone();
        }
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn answer(s: &Server, a: &ApprovalView, allow: bool) {
    s.approvals
        .answer(&ApprovalAnswer {
            id: a.id.clone(),
            allow,
            remember: false,
        })
        .unwrap();
}

#[test]
fn azure_setup_denial_creates_no_identity_or_login_folder() {
    let (h, _, s, _) = setup();
    let request = metadata(&h, "Build bot");
    let worker = {
        let s = s.clone();
        std::thread::spawn(move || {
            call(&s, &Caller::outside(), method::GIT_IDENTITY_CREATE, request)
        })
    };
    let a = ask(&s);
    assert!(load(&s).unwrap().git.is_empty());
    assert!(!h.engine.paths().root().join("git").exists());
    answer(&s, &a, false);
    assert_eq!(worker.join().unwrap().unwrap_err().code, code::DENIED);
    assert!(load(&s).unwrap().git.is_empty());
}
#[test]
fn azure_setup_reload_preserves_unrelated_changes_during_approval() {
    let (h, _, s, _) = setup();
    let request = metadata(&h, "Build bot");
    let worker = {
        let s = s.clone();
        std::thread::spawn(move || {
            call(&s, &Caller::outside(), method::GIT_IDENTITY_CREATE, request)
        })
    };
    let a = ask(&s);
    let mut accounts = load(&s).unwrap();
    accounts.add_profile("Concurrent profile").unwrap();
    save(&s, &accounts).unwrap();
    answer(&s, &a, true);
    let result = worker.join().unwrap().unwrap();
    assert_eq!(result["state"], "needs-login");
    assert!(load(&s)
        .unwrap()
        .find_profile("Concurrent profile")
        .is_some());
    let raw = std::fs::read_to_string(h.engine.paths().root().join("accounts.json")).unwrap();
    assert!(!raw.contains("fixture-only private material sentinel"));
}
#[test]
fn azure_setup_configure_refuses_identity_changed_during_approval() {
    let (h, _, s, _) = setup();
    let g = identity(&h, &s);
    let before = g.azure_bot.clone();
    let mut b = config(g.azure_bot.as_ref().unwrap());
    b.client_id = "33333333-3333-3333-3333-333333333333".into();
    let request = json!({"identity":g.id,"azureBot":b});
    let worker = {
        let s = s.clone();
        std::thread::spawn(move || call(&s, &Caller::outside(), method::GIT_AZURE_BOT_SET, request))
    };
    let a = ask(&s);
    let mut accounts = load(&s).unwrap();
    accounts.git[0].user_name = "Changed by user".into();
    save(&s, &accounts).unwrap();
    answer(&s, &a, true);
    assert_eq!(worker.join().unwrap().unwrap_err().code, code::CONFLICT);
    let after = load(&s).unwrap().git[0].clone();
    assert_eq!(after.user_name, "Changed by user");
    assert_eq!(after.azure_bot, before);
}
#[test]
fn azure_login_uses_isolated_literal_argv_and_does_not_claim_authenticated() {
    let (h, _, s, b) = setup();
    let g = identity(&h, &s);
    b.fail.store(true, Ordering::SeqCst);
    let result = call(&s, &ui(), method::GIT_AZURE_LOGIN, json!({"identity":g.id})).unwrap();
    assert!(result["placementError"].is_string());
    assert!(result["id"].is_string());
    assert!(result["text"].as_str().unwrap().contains("do not rerun"));
    let records = h.store.load().agents;
    assert_eq!(records.len(), 1);
    let r = &records[0];
    assert_eq!(r.git_identity.as_deref(), Some(g.id.as_str()));
    assert!(r
        .command_argv
        .as_ref()
        .unwrap()
        .contains(&g.azure_bot.as_ref().unwrap().certificate));
    let launches = h.provider.launched();
    assert_eq!(launches.len(), 1);
    let dir = Path::new(&g.dir)
        .join("azure")
        .to_string_lossy()
        .into_owned();
    assert!(launches[0].env.contains(&("AZURE_CONFIG_DIR".into(), dir)));
    assert!(launches[0]
        .env
        .contains(&("AZURE_DEVOPS_EXT_PAT".into(), String::new())));
    assert_eq!(
        b.shows.lock().unwrap()[0].target.place,
        ViewerPlace::Replace
    );
    assert_eq!(
        call(
            &s,
            &ui(),
            method::GIT_IDENTITY_STATUS,
            json!({"identity":g.id})
        )
        .unwrap()["state"],
        "needs-login"
    );
    assert!(!result
        .to_string()
        .contains("fixture-only private material sentinel"));
}
#[test]
fn azure_login_does_not_start_when_placement_moves_while_approving() {
    let (h, _, s, b) = setup();
    let g = identity(&h, &s);
    let worker = {
        let s = s.clone();
        std::thread::spawn(move || {
            call(
                &s,
                &Caller::outside(),
                method::GIT_AZURE_LOGIN,
                json!({"identity":g.id}),
            )
        })
    };
    let a = ask(&s);
    b.moved.store(true, Ordering::SeqCst);
    answer(&s, &a, true);
    assert_eq!(worker.join().unwrap().unwrap_err().code, code::CONFLICT);
    assert!(h.provider.launched().is_empty());
}
#[test]
fn azure_test_returns_only_validated_metadata_and_uses_the_bot_environment() {
    let (h, exec, s, _) = setup();
    let g = identity(&h, &s);
    cache(&g);
    exec.on(&["az","account","get-access-token",".."],r#"{"tenant":"11111111-1111-1111-1111-111111111111","expiresOn":"2027-01-01 12:00:00","tokenType":"Bearer","accessToken":"DO_NOT_LEAK"}"#);
    let result = call(
        &s,
        &Caller::outside(),
        method::GIT_AZURE_TEST,
        json!({"identity":g.id}),
    )
    .unwrap();
    assert_eq!(result["authenticated"], true);
    assert!(!result.to_string().contains("DO_NOT_LEAK"));
    assert!(!result.to_string().contains("accessToken"));
    let c = exec.calls().pop().unwrap();
    assert!(c.env_has("AZURE_DEVOPS_EXT_PAT", ""));
    assert!(c.env_has(
        "AZURE_CONFIG_DIR",
        &Path::new(&g.dir).join("azure").to_string_lossy()
    ));
    assert_eq!(c.timeout, Duration::from_secs(20));
    assert!(!c.argv.iter().any(|v| v == "accessToken"));
    assert!(s.approvals.pending().is_empty());
}
#[test]
fn azure_test_errors_and_unexpected_fields_never_echo_output() {
    let (h, exec, s, _) = setup();
    let g = identity(&h, &s);
    cache(&g);
    for (status, stdout, stderr) in [
        (1, "DO_NOT_LEAK", "DO_NOT_LEAK"),
        (0, "not json DO_NOT_LEAK", ""),
        (0, r#"{"tenant":"DO_NOT_LEAK"}"#, ""),
    ] {
        exec.on_exit(
            &["az", "account", "get-access-token", ".."],
            status,
            stdout,
            stderr,
        );
        let error = call(&s, &ui(), method::GIT_AZURE_TEST, json!({"identity":g.id})).unwrap_err();
        assert!(!error.message.contains("DO_NOT_LEAK"));
    }
}
#[test]
fn azure_methods_are_unavailable_to_extensions_and_reject_secret_fields() {
    let (h, _, s, _) = setup();
    let g = identity(&h, &s);
    let ext = Caller {
        extension: Some(("example".into(), "Example".into())),
        ..Caller::outside()
    };
    for m in [
        method::GIT_IDENTITY_CREATE,
        method::GIT_IDENTITY_STATUS,
        method::GIT_AZURE_BOT_SET,
        method::GIT_AZURE_LOGIN,
        method::GIT_AZURE_TEST,
    ] {
        assert!(call(&s, &ext, m, json!({"identity":g.id})).is_err());
    }
    let mut request = metadata(&h, "Other");
    request["password"] = json!("DO_NOT_LEAK");
    let e = call(&s, &Caller::outside(), method::GIT_IDENTITY_CREATE, request).unwrap_err();
    assert_eq!(e.code, code::BAD_PARAMS);
    assert!(!e.message.contains("DO_NOT_LEAK"));
    assert!(s.approvals.pending().is_empty());
}

#[test]
fn azure_test_without_a_matching_login_never_runs_a_command() {
    let (h, exec, s, _) = setup();
    let g = identity(&h, &s);
    let e = call(&s, &ui(), method::GIT_AZURE_TEST, json!({"identity":g.id})).unwrap_err();
    assert_eq!(e.code, code::BAD_PARAMS);
    assert!(exec.calls().is_empty());
}

#[test]
fn azure_setup_refuses_to_overwrite_invalid_account_configuration() {
    let (h, _, s, _) = setup();
    let p = h.engine.paths().root().join("accounts.json");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "invalid user data DO_NOT_LEAK").unwrap();
    let error = call(&s, &ui(), method::GIT_IDENTITY_CREATE, metadata(&h, "Bot")).unwrap_err();
    assert!(!error.message.contains("DO_NOT_LEAK"));
    assert_eq!(
        std::fs::read_to_string(p).unwrap(),
        "invalid user data DO_NOT_LEAK"
    );
}
