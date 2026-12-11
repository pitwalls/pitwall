//! Fresh local command-backed terminals; no screen or stdin is returned.
use crate::{identity::Caller, server::Server};
use pitwall_core::{engine::lifecycle, model::CreateAgentRequest};
use pitwall_proto::{
    code, method, ErrorBody, Risk, TerminalOpen, TerminalOpened, TerminalShow, ViewerPlace,
    TERMINAL_PROTO,
};
use serde_json::Value;

fn bad(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(code::BAD_PARAMS, message)
}

fn checked(r: &TerminalOpen) -> Result<String, ErrorBody> {
    if r.proto.is_some_and(|p| p != TERMINAL_PROTO) {
        return Err(bad("unsupported terminal protocol"));
    }
    if r.argv.first().is_some_and(|s| s.is_empty()) || r.argv.iter().any(|s| s.contains('\0')) {
        return Err(bad("argv needs a nonempty program and no NUL bytes"));
    }
    if r.name
        .as_deref()
        .is_some_and(|n| n.trim().is_empty() || n.contains('\0'))
    {
        return Err(bad("terminal name is empty or contains NUL"));
    }
    let cwd = pitwall_core::paths::expand_tilde(&r.cwd);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err(bad("cwd must be an existing absolute local folder"));
    }
    Ok(cwd.to_string_lossy().into_owned())
}

pub fn open(s: &Server, caller: &Caller, r: TerminalOpen) -> Result<Value, ErrorBody> {
    // Defense in depth for in-process callers, too.
    if caller.extension.is_some() {
        return Err(ErrorBody::new(
            code::UNSUPPORTED,
            "terminal.open isn't available to extensions",
        ));
    }
    let cwd = checked(&r)?;
    let backend = s
        .viewer
        .as_deref()
        .ok_or_else(|| ErrorBody::new(code::UNSUPPORTED, "this Pitwall has no terminal windows"))?;
    let key =
        r.of.as_ref()
            .or(r.agent_id.as_ref())
            .cloned()
            .or_else(|| caller.agent.as_ref().map(|a| a.0.clone()));
    let anchor = key
        .as_deref()
        .map(|key| crate::viewer::agent_named(s, key, " for terminal placement"))
        .transpose()?;
    let place = r.place.unwrap_or(ViewerPlace::Right);
    let target = backend.terminal_target(anchor.as_ref().map(|a| a.id.as_str()), place)?;
    let command = if r.argv.is_empty() {
        "a new shell".to_string()
    } else {
        serde_json::to_string(&r.argv).map_err(|e| bad(e.to_string()))?
    };
    crate::manage::approve(s, caller, method::TERMINAL_OPEN, format!("open terminal: {}", r.name.as_deref().unwrap_or("Terminal")),
        vec![format!("Program and arguments: {command}"), format!("Working folder: {cwd}"), format!("Placement: {} in window {}", place.word(), target.window),
        "Starts a fresh local process. Only the user types in its terminal; its output is not returned to the caller.".into()], Risk::High, "Nothing was started.")?;
    // Approval can take minutes. Revalidate before executing, then the app
    // checks the exact target once more when placing the completed handoff.
    if backend.terminal_target(anchor.as_ref().map(|a| a.id.as_str()), place)? != target {
        return Err(ErrorBody::new(
            code::NOT_FOUND,
            "The anchor terminal moved while approval was open. Nothing was started.",
        ));
    }
    // Never inherit the anchor's account or environment. Always local,
    // regardless of the user's default provider for new coding agents.
    let direct = !r.argv.is_empty();
    let name = r.name.unwrap_or_else(|| {
        if direct {
            std::path::Path::new(&r.argv[0])
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            "Terminal".into()
        }
    });
    launch(s, CreateAgentRequest {
            name,
            kind: if direct { "custom" } else { "shell" }.into(),
            project_path: cwd,
            provider: Some("local".into()),
            account: Some(pitwall_core::accounts::DEFAULT.into()),
            custom_command: direct.then(|| r.argv[0].clone()),
            command_argv: direct.then_some(r.argv),
            ..Default::default()
        }, target, place)
}

/// Launch only after the calling handler has approved and revalidated its exact task.
pub(crate) fn launch(s: &Server, request: CreateAgentRequest, target: pitwall_proto::TerminalTarget, place: ViewerPlace) -> Result<Value, ErrorBody> {
    let backend = s.viewer.as_deref().ok_or_else(|| ErrorBody::new(code::UNSUPPORTED, "this Pitwall has no terminal windows"))?;
    let agent = lifecycle::create(&s.engine, request).map_err(|e| ErrorBody::new(code::OTHER, e))?;
    let mut opened = TerminalOpened {
        proto: TERMINAL_PROTO,
        id: agent.id.clone(),
        name: agent.name.clone(),
        window: target.window.clone(),
        place: place.word().into(),
        ..Default::default()
    };
    if let Err(error) = s.engine.save() {
        let stop = match lifecycle::stop(&s.engine, &agent.id) {
            Ok(()) => "A stop was requested for the task.".to_string(),
            Err(e) => format!("The task could not be stopped: {e}."),
        };
        opened.persistence_error = Some(error.clone());
        opened.text = format!("Created {} (id {}), but couldn't save it: {error}. {stop} The command may already have executed; do not rerun it automatically. No terminal tile was opened.\n", opened.name, opened.id);
        return serde_json::to_value(opened)
            .map_err(|e| ErrorBody::new(code::OTHER, e.to_string()));
    }
    match backend.show_terminal(&TerminalShow { agent, target }) {
        Ok(window) => {
            opened.window = window;
            opened.text = format!(
                "Opened {} (id {}) in Pitwall window {}, {}. Click the terminal to type.\n",
                opened.name, opened.id, opened.window, opened.place
            );
        }
        Err(e) => {
            opened.placement_error = Some(e.message.clone());
            opened.text = format!("Created {} (id {}), but couldn't place its terminal: {}. The task exists; do not rerun the command.\n", opened.name, opened.id, e.message);
        }
    }
    serde_json::to_value(opened).map_err(|e| ErrorBody::new(code::OTHER, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Approvals, Config, ProcessIdentity, ViewerBackend};
    use pitwall_core::extensions::activity::Via;
    use pitwall_core::testing::Harness;
    use pitwall_proto::{ApprovalAnswer, TerminalTarget, ViewerShow, ViewerShown};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    struct Backend {
        saved: Option<Arc<pitwall_core::testing::MemStore>>,
        fail_place: bool,
        moves: bool,
        targets: std::sync::atomic::AtomicUsize,
        shows: Mutex<Vec<TerminalShow>>,
    }
    impl ViewerBackend for Backend {
        fn show(&self, _: &ViewerShow) -> Result<ViewerShown, ErrorBody> {
            unreachable!()
        }
        fn mirrored(&self, _: &str) -> Option<String> {
            None
        }
        fn terminal_target(
            &self,
            anchor: Option<&str>,
            place: ViewerPlace,
        ) -> Result<TerminalTarget, ErrorBody> {
            Ok(TerminalTarget {
                window: "second".into(),
                space: "work".into(),
                pane: if self
                    .targets
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                    > 0
                    && self.moves
                {
                    "moved-pane"
                } else {
                    "caller-pane"
                }
                .into(),
                anchor: anchor.map(str::to_string),
                place,
            })
        }
        fn show_terminal(&self, req: &TerminalShow) -> Result<String, ErrorBody> {
            if let Some(store) = &self.saved {
                use pitwall_core::store::Store;
                let records = store.load().agents;
                assert!(
                    records.iter().any(|r| r.id == req.agent.id
                        && r.command_argv.as_ref().is_some_and(|a| a.len() == 3)),
                    "persisted before UI exposure"
                );
            }
            self.shows.lock().unwrap().push(req.clone());
            if self.fail_place {
                Err(ErrorBody::new(code::NOT_FOUND, "anchor moved"))
            } else {
                Ok(req.target.window.clone())
            }
        }
    }
    fn server(h: &Harness, backend: Arc<Backend>) -> Arc<Server> {
        use pitwall_core::provider::Provider;
        h.provider.set_caps(pitwall_core::provider::ProviderCaps {
            local_process: true,
            ..h.provider.caps()
        });
        crate::build(
            h.engine.clone(),
            Approvals::new(Duration::from_secs(5)),
            ProcessIdentity::new(h.engine.clone()),
            Config {
                socket: h.dir.path().join("unused"),
                version: "test".into(),
                viewer: Some(backend),
                settings: None,
                workspace: None,
                events: None,
                extensions: None,
                ext_backend: None,
            },
        )
    }
    fn request(h: &Harness) -> TerminalOpen {
        TerminalOpen {
            name: Some("Catalog setup".into()),
            cwd: h.dir.path().to_string_lossy().into_owned(),
            argv: vec![
                "program with spaces".into(),
                "".into(),
                "\"quote\" %PATH% $HOME".into(),
            ],
            place: Some(ViewerPlace::Left),
            ..Default::default()
        }
    }
    #[test]
    fn approved_terminal_runs_once_with_exact_argv_and_returns_no_screen() {
        let h = Harness::new(vec![]);
        let b = Arc::new(Backend {
            saved: Some(h.store.clone()),
            fail_place: true,
            moves: false,
            targets: Default::default(),
            shows: Mutex::new(vec![]),
        });
        let s = server(&h, b.clone());
        let r = request(&h);
        let worker = {
            let (s, r) = (s.clone(), r.clone());
            std::thread::spawn(move || {
                s.call_as(
                    &Caller::outside(),
                    method::TERMINAL_OPEN,
                    serde_json::to_value(r).unwrap(),
                    Via::Socket,
                )
            })
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let ask = loop {
            if let Some(a) = s.approvals.pending().first().cloned() {
                break a;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(!ask.rememberable);
        assert_eq!(ask.risk, Risk::High);
        assert!(ask.details.iter().any(|d| d.contains(&r.cwd)));
        assert!(ask.details.iter().any(|d| d.contains("%PATH%")));
        assert!(
            h.provider.launched().is_empty(),
            "approval precedes execution"
        );
        s.approvals
            .answer(&ApprovalAnswer {
                id: ask.id,
                allow: true,
                remember: true,
            })
            .unwrap();
        let answer = worker.join().unwrap().unwrap();
        assert_eq!(answer["name"], "Catalog setup");
        assert_eq!(answer["placementError"], "anchor moved");
        assert!(!answer["id"].as_str().unwrap().is_empty());
        assert!(
            answer.get("argv").is_none()
                && answer.get("screen").is_none()
                && answer.get("stdin").is_none()
        );
        let launches = h.provider.launched();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].command_argv, Some(r.argv));
        assert_eq!(launches[0].cwd, r.cwd);
        assert!(launches[0].env.iter().all(|(k, _)| k != "CODEX_HOME"));
        assert_eq!(b.shows.lock().unwrap().len(), 1);
    }
    #[test]
    fn blank_terminal_uses_the_existing_shell_path() {
        let h = Harness::new(vec![]);
        let b = Arc::new(Backend {
            saved: None,
            fail_place: false,
            moves: false,
            targets: Default::default(),
            shows: Mutex::new(vec![]),
        });
        let s = server(&h, b.clone());
        let mut r = request(&h);
        r.argv.clear();
        r.name = None;
        let mut caller = Caller::outside();
        caller.ui = true;
        let answer = open(&s, &caller, r).unwrap();
        assert_eq!(answer["name"], "Terminal");
        let launches = h.provider.launched();
        assert_eq!(launches[0].kind, "shell");
        assert!(launches[0].command_argv.is_none());
        assert!(b.shows.lock().unwrap()[0].agent.terminal);
    }

    #[test]
    fn terminal_save_failure_reports_created_id_and_does_not_expose_input() {
        use pitwall_core::{
            provider::{NativeState, Provider},
            store::{Snapshot, Store},
            Deps, Engine,
        };
        struct Refusing;
        impl Store for Refusing {
            fn load(&self) -> Snapshot {
                Snapshot::default()
            }
            fn save(&self, _: &Snapshot) -> Result<(), String> {
                Err("fixture disk full".into())
            }
        }
        let h = Harness::new(vec![]);
        let b = Arc::new(Backend {
            saved: None,
            fail_place: false,
            moves: false,
            targets: Default::default(),
            shows: Mutex::new(vec![]),
        });
        let mut s = server(&h, b.clone());
        Arc::get_mut(&mut s).unwrap().engine = Engine::open(Deps {
            paths: h.engine.paths().clone(),
            events: h.events.clone(),
            clock: h.clock.clone(),
            store: Arc::new(Refusing),
            providers: vec![h.provider.clone()],
        });
        let mut caller = Caller::outside();
        caller.ui = true;
        let answer = open(&s, &caller, request(&h)).unwrap();
        assert!(answer["id"].as_str().is_some_and(|id| !id.is_empty()));
        assert_eq!(answer["persistenceError"], "fixture disk full");
        assert!(answer["text"]
            .as_str()
            .unwrap()
            .contains("may already have executed"));
        assert!(b.shows.lock().unwrap().is_empty());
        let loc = h.provider.launched()[0].locator.clone();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while h.provider.state(&loc).unwrap() != NativeState::Stopped
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(h.provider.state(&loc).unwrap(), NativeState::Stopped);
    }

    #[test]
    fn moved_anchor_after_approval_starts_nothing() {
        let h = Harness::new(vec![]);
        let b = Arc::new(Backend {
            saved: None,
            fail_place: false,
            moves: true,
            targets: Default::default(),
            shows: Mutex::new(vec![]),
        });
        let s = server(&h, b.clone());
        let worker = {
            let (s, r) = (s.clone(), request(&h));
            std::thread::spawn(move || open(&s, &Caller::outside(), r))
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(a) = s.approvals.pending().first() {
                s.approvals
                    .answer(&ApprovalAnswer {
                        id: a.id.clone(),
                        allow: true,
                        remember: false,
                    })
                    .unwrap();
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(worker.join().unwrap().unwrap_err().code, code::NOT_FOUND);
        assert!(h.provider.launched().is_empty() && b.shows.lock().unwrap().is_empty());
    }

    #[test]
    fn terminal_denial_starts_nothing() {
        let h = Harness::new(vec![]);
        let s = server(
            &h,
            Arc::new(Backend {
                saved: None,
                fail_place: false,
                moves: false,
                targets: Default::default(),
                shows: Mutex::new(vec![]),
            }),
        );
        let worker = {
            let (s, r) = (s.clone(), request(&h));
            std::thread::spawn(move || open(&s, &Caller::outside(), r))
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(a) = s.approvals.pending().first() {
                s.approvals
                    .answer(&ApprovalAnswer {
                        id: a.id.clone(),
                        allow: false,
                        remember: false,
                    })
                    .unwrap();
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(worker.join().unwrap().unwrap_err().code, code::DENIED);
        assert!(h.provider.launched().is_empty());
    }
    #[test]
    fn invalid_or_extension_requests_never_start_or_ask() {
        let h = Harness::new(vec![]);
        let s = server(
            &h,
            Arc::new(Backend {
                saved: None,
                fail_place: false,
                moves: false,
                targets: Default::default(),
                shows: Mutex::new(vec![]),
            }),
        );
        for argv in [vec!["".into()], vec!["tool".into(), "bad\0arg".into()]] {
            let mut r = request(&h);
            r.argv = argv;
            assert_eq!(
                open(&s, &Caller::outside(), r).unwrap_err().code,
                code::BAD_PARAMS
            );
        }
        let mut caller = Caller::outside();
        caller.extension = Some(("ext".into(), "Extension".into()));
        assert_eq!(
            crate::methods::dispatch(
                &s,
                &caller,
                method::TERMINAL_OPEN,
                serde_json::to_value(request(&h)).unwrap()
            )
            .unwrap_err()
            .code,
            code::UNSUPPORTED
        );
        assert!(h.provider.launched().is_empty() && s.approvals.pending().is_empty());
        // Public agent.create does not accept the protected custom command
        // fields, so it cannot bypass terminal.open's execution approval.
        let bypass = serde_json::json!({"kind":"custom", "project":request(&h).cwd, "customCommand":"must-not-run", "commandArgv":["must-not-run"]});
        assert!(
            crate::methods::dispatch(&s, &Caller::outside(), method::AGENT_CREATE, bypass).is_err()
        );
        assert!(h.provider.launched().is_empty());
    }
}
