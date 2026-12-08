//! The host keeps Agention's default Codex plugin in step with the extension.
//! Work is serialized outside the UI thread, including rapid off/on changes.
use gpui::{App, BorrowAppContext, Global};
use pitwall_core::agent_plugins::Outcome;
use std::path::PathBuf;

pub struct State {
    config: PathBuf,
    receipt: PathBuf,
    desired: bool,
    applied: bool,
    running: bool,
    message: Option<String>,
    failed: bool,
}
impl Global for State {}

pub fn sync(cx: &mut App) {
    let present = super::manifest_of("agention", cx).is_some();
    let ui = crate::ui_state::get(cx);
    let linked = ui
        .extensions
        .get("agention")
        .is_some_and(|prefs| prefs.linked_codex_plugin);
    // Unlinking restores only a setting this integration previously changed.
    let on = !linked || (present && ui.extension_on("agention"));
    if cx.try_global::<State>().is_none() {
        if !present {
            return;
        }
        let root = super::engine(cx)
            .map(|e| e.paths().root().to_path_buf())
            .or_else(|| {
                cx.try_global::<super::Installed>()
                    .and_then(|installed| installed.dir.as_ref()?.parent().map(PathBuf::from))
            })
            .unwrap_or_else(|| {
                #[cfg(test)]
                {
                    std::env::temp_dir()
                        .join(format!("pitwall-plugin-fixture-{}", uuid::Uuid::new_v4()))
                }
                #[cfg(not(test))]
                {
                    pitwall_core::paths::Paths::default_root()
                }
            });
        #[cfg(not(test))]
        let config = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| pitwall_core::paths::expand_tilde("~/.codex"))
            .join("config.toml");
        #[cfg(test)]
        let config = root.join("fixture-codex/config.toml");
        // Only an explicit linked_codex_plugin choice can disable a CLI plugin.
        // A persisted opt-in is reconciled after a restart too.
        let receipt = pitwall_core::agent_plugins::receipt_path(&root, &config);
        cx.set_global(State {
            config,
            receipt,
            desired: on,
            applied: !on,
            running: false,
            message: None,
            failed: false,
        });
    }
    cx.update_global::<State, _>(|s, _| s.desired = on);
    drive(cx);
}

pub fn status(cx: &App) -> Option<(&str, bool, bool)> {
    let state = cx.try_global::<State>()?;
    state
        .message
        .as_deref()
        .map(|message| (message, state.running, state.failed))
}

pub fn retry(cx: &mut App) {
    cx.update_global::<State, _>(|s, _| {
        s.applied = !s.desired;
    });
    drive(cx);
}

fn drive(cx: &mut App) {
    let Some(s) = cx.try_global::<State>() else {
        return;
    };
    if s.running || s.desired == s.applied {
        return;
    }
    let (config, receipt, on) = (s.config.clone(), s.receipt.clone(), s.desired);
    cx.update_global::<State, _>(|s, _| {
        s.running = true;
        s.failed = false;
        s.message = Some("Updating the Codex Agention plugin setting…".into());
    });
    let task = cx
        .background_executor()
        .spawn(async move { pitwall_core::agent_plugins::reconcile_codex(&config, &receipt, on) });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let (message, failed) = match result {
                Ok(Outcome::Disabled) => ("Codex Agention plugin disabled. Restart existing Codex sessions to apply it.".to_string(), false),
                Ok(Outcome::Restored) => ("Codex Agention plugin restored. Restart existing Codex sessions to load it.".to_string(), false),
                Ok(Outcome::NotConfigured) => ("No default Codex Agention plugin setting was found. Named profiles need their own plugin setup.".to_string(), false),
                Ok(Outcome::Unchanged) => ("Codex Agention plugin already uses the requested setting.".to_string(), false),
                Err(error) => (format!("Agention changed, but its Codex plugin could not be synced. {error}"), true),
            };
            cx.update_global::<State, _>(|s, _| { s.running = false; s.applied = on; s.failed = failed; s.message = Some(message.clone()); });
            if failed { crate::windows::extension_toast("agention", "Codex plugin needs attention".into(), message, None, cx); }
            cx.refresh_windows();
            drive(cx);
        });
    }).detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use pitwall_core::testing::TempDir;
    use std::{fs, rc::Rc};

    fn init(cx: &mut TestAppContext) -> TempDir {
        let dir = TempDir::new("agention-plugin-lifecycle");
        let config = dir.path().join("codex/config.toml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            &config,
            "# preserve me\n[plugins.\"agention@agention\"]\nenabled = true\n",
        )
        .unwrap();
        let receipt = dir.path().join("receipt.json");
        cx.executor().allow_parking();
        cx.update(|cx| {
            cx.set_global(crate::theme::Theme::dark());
            crate::ui_state::init(None, cx);
            cx.set_global(super::super::Installed {
                found: Rc::new(vec![pitwall_core::extensions::Found {
                    folder: "agention".into(),
                    manifest: pitwall_core::extensions::parse(
                        r#"{"id":"agention","name":"Agention"}"#,
                    ),
                }]),
                ..Default::default()
            });
            assert!(super::super::manifest_of("agention", cx).is_some());
            cx.set_global(State {
                config,
                receipt,
                desired: true,
                applied: true,
                running: false,
                message: None,
                failed: false,
            });
        });
        dir
    }
    fn change(cx: &mut TestAppContext, on: bool, linked: bool) {
        cx.update(|cx| {
            crate::ui_state::update(cx, |state| {
                *state = state
                    .clone()
                    .set_extension("agention", on)
                    .with_extension("agention", |p| p.linked_codex_plugin = linked)
            });
            sync(cx);
        });
    }
    fn enabled(dir: &TempDir) -> bool {
        let text = fs::read_to_string(dir.path().join("codex/config.toml")).unwrap();
        assert!(text.contains("# preserve me"));
        text.contains("enabled = true")
    }
    #[gpui::test]
    fn extension_switch_controls_the_plugin_only_after_opt_in(cx: &mut TestAppContext) {
        let dir = init(cx);
        change(cx, false, false);
        cx.run_until_parked();
        assert!(enabled(&dir));
        change(cx, false, true);
        cx.run_until_parked();
        assert!(!enabled(&dir));
        change(cx, true, true);
        cx.run_until_parked();
        assert!(enabled(&dir));
        assert!(!dir.path().join("receipt.json").exists());
    }
    #[gpui::test]
    fn rapid_off_on_keeps_the_latest_choice_and_serializes_file_updates(cx: &mut TestAppContext) {
        let dir = init(cx);
        change(cx, false, true);
        change(cx, true, true);
        cx.run_until_parked();
        assert!(enabled(&dir));
        assert!(!dir.path().join("receipt.json").exists());
        cx.update(|cx| assert!(!cx.global::<State>().running));
    }
    #[gpui::test]
    fn unlinking_restores_the_plugin_even_while_the_extension_stays_off(cx: &mut TestAppContext) {
        let dir = init(cx);
        change(cx, false, true);
        cx.run_until_parked();
        assert!(!enabled(&dir));
        change(cx, false, false);
        cx.run_until_parked();
        assert!(enabled(&dir));
        cx.update(|cx| assert!(!crate::ui_state::get(cx).extension_on("agention")));
    }
    #[gpui::test]
    fn failed_sync_is_visible_and_can_retry_after_configuration_is_fixed(cx: &mut TestAppContext) {
        let dir = init(cx);
        fs::write(dir.path().join("codex/config.toml"), "invalid = [").unwrap();
        change(cx, false, true);
        cx.run_until_parked();
        cx.update(|cx| {
            let (_, running, failed) = status(cx).unwrap();
            assert!(!running && failed);
        });
        fs::write(
            dir.path().join("codex/config.toml"),
            "# preserve me\n[plugins.\"agention@agention\"]\nenabled = true\n",
        )
        .unwrap();
        cx.update(retry);
        cx.run_until_parked();
        assert!(!enabled(&dir));
        cx.update(|cx| assert!(!status(cx).unwrap().2));
    }
}
