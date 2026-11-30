//! Screenshots of an extension's page with `agents.env`, headless (GPUI's
//! test platform, no window shown), dark and light: the permission row
//! with the variable names as written and the values its component set,
//! and the Projects ticks (one project unticked). The tile host's
//! questions fixture. Run by hand:
//!
//! `PITWALL_AGENT_ENV_SHOTS=<folder> cargo test -p pitwall-app agent_env_shots -- --ignored`
#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{px, size, AnyWindowHandle, AppContext, Entity, HeadlessAppContext};
use pitwall_core::extensions::env::Var;
use pitwall_core::extensions::permissions::{Decision, AGENTS_ENV, AGENTS_QUEUE, AGENTS_READ, SHORTCUT};
use pitwall_core::testing::{FakeProvider, ManualClock, MemStore, RecordingSink, TempDir};
use pitwall_proto::settings::Page;

use super::super::view::SettingsView;
use crate::extensions::catalog;

struct Shell(gpui::AnyView);

impl gpui::Render for Shell {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{div, prelude::*};
        let t = crate::theme::theme(cx).clone();
        div().size_full().flex().flex_col().bg(t.bg).text_color(t.text).child(self.0.clone())
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/questions")
}

#[test]
#[ignore]
fn agent_env_shots() {
    let Ok(out) = std::env::var("PITWALL_AGENT_ENV_SHOTS") else { return };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let t = TempDir::new("agent-env-shots");
    let root = t.path().join("data");
    let dir = root.join("extensions/questions");
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(fixture()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
    }
    let projects: Vec<String> = ["web-app", "api", "docs-site"].iter().map(|p| t.path().join(p)).inspect(|p| std::fs::create_dir_all(p).unwrap()).map(|p| p.to_string_lossy().into_owned()).collect();
    let engine = pitwall_core::Engine::open(pitwall_core::Deps {
        paths: pitwall_core::paths::Paths::new(t.path().join("engine")),
        events: RecordingSink::new(),
        clock: ManualClock::new(1),
        store: MemStore::with(vec![]),
        providers: vec![FakeProvider::named("local", "this-mac", Arc::new(pitwall_core::exec::LocalExec))],
    });
    engine.projects().add(&projects).unwrap();

    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    let (r2, off) = (root.clone(), projects[1].clone());
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::extensions::init(Some(r2.clone()), cx);
        catalog::set_bundle(None, cx);
        crate::extensions::set_engine(engine, cx);
        cx.set_global(crate::tiles::DataDir(r2));
        crate::settings::data::set_page(cx, Page::Extensions);
        crate::ui_state::update(cx, |u| {
            *u = std::mem::take(u).set_extension("questions", true).with_extension("questions", |x| {
                for p in [AGENTS_READ, AGENTS_ENV] {
                    x.grants.insert(p.into(), Decision { granted: true, at: 1_764_288_000 });
                }
                for p in [AGENTS_QUEUE, SHORTCUT] {
                    x.grants.insert(p.into(), Decision { granted: false, at: 1_764_288_000 });
                }
                x.agent_vars = vec![Var { name: "RELEASE_URL".into(), value: "{setting:server}".into() }, Var { name: "RELEASE_AGENT".into(), value: "{project}".into() }, Var { name: "RELEASE_SESSION".into(), value: "{agent_id}".into() }];
                x.projects_off = vec![off.clone()];
            })
        });
    });
    let sv = std::rc::Rc::new(std::cell::RefCell::new(None));
    let sv2 = sv.clone();
    let win = cx
        .open_window(size(px(1100.), px(900.)), move |_, cx| {
            let v = cx.new(SettingsView::extensions_surface);
            *sv2.borrow_mut() = Some(v.clone());
            cx.new(|_| Shell(v.into()))
        })
        .unwrap();
    let settings: Entity<SettingsView> = sv.borrow().clone().unwrap();
    let w: AnyWindowHandle = win.into();
    let shoot = |cx: &mut HeadlessAppContext, name: &str| {
        for (theme, light) in [("dark", false), ("light", true)] {
            cx.update(|cx| cx.set_global(if light { crate::theme::Theme::light() } else { crate::theme::Theme::dark() }));
            for _ in 0..3 {
                cx.run_until_parked();
                let _ = cx.update_window(w, |_, window, _| window.refresh());
                std::thread::sleep(Duration::from_millis(30));
            }
            cx.run_until_parked();
            let img = cx.capture_screenshot(w).expect("rendered");
            img.save(out.join(format!("agents-env-{name}-{theme}.png"))).expect("saved");
        }
        cx.update(|cx| cx.set_global(crate::theme::Theme::dark()));
    };
    cx.update(|cx| settings.update(cx, |v, cx| v.show_extension_detail(Some("questions"), cx)));
    shoot(&mut cx, "page");
    cx.update(|cx| settings.read(cx).scroll_by(px(420.)));
    shoot(&mut cx, "permission");
    cx.update(|cx| settings.read(cx).scroll_by(px(420.)));
    shoot(&mut cx, "projects");
}
