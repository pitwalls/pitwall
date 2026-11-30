//! Extensions' variables on agents (`agents.env`), headless (GPUI's test
//! platform): the tile host's questions fixture sets its variables from
//! its tile; an agent Pitwall starts in a project it is on for gets them
//! filled in, one in a project unticked on its card gets none; turned off
//! or revoked, none. And `skillProjects` from before carried over to the
//! projects it is off for.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Entity, TestAppContext, VisualTestContext};
use pitwall_core::extensions::permissions::{Decision, AGENTS_ENV, AGENTS_READ};
use pitwall_core::testing::{FakeProvider, ManualClock, MemStore, RecordingSink, TempDir};
use pitwall_core::model::CreateAgentRequest;

use crate::tiles::TileView;

const WAIT: Duration = Duration::from_secs(60);

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/questions")
}

fn copy_fixture(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(fixture()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
    }
}

fn until(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let end = Instant::now() + WAIT;
    loop {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < end, "no {what} within {WAIT:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn has_text(tile: &Entity<TileView>, text: &str, cx: &mut VisualTestContext) -> bool {
    tile.read_with(cx, |t, _| t.texts()).iter().any(|t| t.contains(text))
}

fn req(project: &str) -> CreateAgentRequest {
    CreateAgentRequest { kind: "claude".into(), project_path: project.into(), ..Default::default() }
}

#[gpui::test]
fn agents_in_its_projects_get_its_variables_and_others_none(cx: &mut TestAppContext) {
    let t = TempDir::new("agents-env");
    let root = t.path().join("data");
    copy_fixture(&root.join("extensions/questions"));
    let (on, off) = (t.path().join("web"), t.path().join("api"));
    std::fs::create_dir_all(&on).unwrap();
    std::fs::create_dir_all(&off).unwrap();
    let [p_on, p_off] = [&on, &off].map(|p| p.to_string_lossy().into_owned());
    let provider = FakeProvider::named("local", "this-mac", Arc::new(pitwall_core::exec::LocalExec));
    let engine = pitwall_core::Engine::open(pitwall_core::Deps {
        paths: pitwall_core::paths::Paths::new(t.path().join("engine")),
        events: RecordingSink::new(),
        clock: ManualClock::new(1),
        store: MemStore::with(vec![]),
        providers: vec![provider.clone()],
    });
    engine.projects().add(&[p_on.clone(), p_off.clone()]).unwrap();
    cx.executor().allow_parking();
    let (r2, e2, off2) = (root.clone(), engine.clone(), p_off.clone());
    cx.update(move |cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::extensions::init(Some(r2.clone()), cx);
        crate::extensions::catalog::set_bundle(None, cx);
        let paths = e2.paths().clone();
        crate::accounts::model(cx).update(cx, |m, _| m.set_paths(paths));
        crate::extensions::set_engine(e2, cx);
        crate::extensions::follow(cx);
        cx.set_global(crate::tiles::DataDir(r2));
        crate::ui_state::update(cx, |u| {
            *u = std::mem::take(u).set_extension("questions", true).with_extension("questions", |x| {
                for p in [AGENTS_ENV, AGENTS_READ] {
                    x.grants.insert(p.into(), Decision { granted: true, at: 1 });
                }
            })
        });
        // Unticked on its card: that project's agents are kept out.
        super::agent_env::set_on_in("questions", &off2, false, cx);
    });
    let (tile, vcx) = cx.add_window_view(|_, cx| TileView::new("questions", "main", cx));
    vcx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(720.)));
    until(vcx, "the tile", |cx| has_text(&tile, "Release 0.9", cx));
    tile.read_with(vcx, |t, cx| assert!(t.click("env/set", pitwall_tile_host::ui::MouseButton::Left, pitwall_tile_host::ui::Modifiers::empty(), 1, pitwall_tile_host::ui::Point { x: 1., y: 1. }, cx)));
    until(vcx, "the set", |cx| has_text(&tile, "Variables set: 3", cx) && cx.update(|_, cx| !crate::ui_state::get(cx).extension("questions").agent_vars.is_empty()));
    let kept = vcx.update(|_, cx| crate::ui_state::get(cx).extension("questions").agent_vars);
    assert_eq!(kept.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["RELEASE_URL", "RELEASE_AGENT", "RELEASE_SESSION"], "kept in ui.json");

    let env_of = |n: usize, key: &str| provider.launched()[n].env.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let a = pitwall_core::engine::lifecycle::create(&engine, req(&p_on)).unwrap();
    pitwall_core::engine::lifecycle::create(&engine, req(&p_off)).unwrap();
    assert_eq!(env_of(0, "RELEASE_URL").as_deref(), Some("http://127.0.0.1:7300"), "the setting's default");
    assert_eq!(env_of(0, "RELEASE_AGENT").as_deref(), Some("web"));
    assert_eq!(env_of(0, "RELEASE_SESSION"), Some(pitwall_core::extensions::name_form(&a.id)));
    assert_eq!((env_of(1, "RELEASE_URL"), env_of(1, "RELEASE_AGENT")), (None, None), "unticked: none");

    // The user's own server address: the next agents get it.
    vcx.update(|_, cx| super::connections::set_setting_value("questions", "server", Some("http://127.0.0.1:7400".into()), cx)).unwrap();
    vcx.run_until_parked();
    pitwall_core::engine::lifecycle::create(&engine, req(&p_on)).unwrap();
    assert_eq!(env_of(2, "RELEASE_URL").as_deref(), Some("http://127.0.0.1:7400"));
    // A secret and another name are refused in the tile; the set stays.
    tile.read_with(vcx, |t, cx| assert!(t.click("env/secret", pitwall_tile_host::ui::MouseButton::Left, pitwall_tile_host::ui::Modifiers::empty(), 1, pitwall_tile_host::ui::Point { x: 1., y: 1. }, cx)));
    until(vcx, "the refusal", |cx| has_text(&tile, "secrets are never given to agents", cx));
    assert_eq!(vcx.update(|_, cx| crate::ui_state::get(cx).extension("questions").agent_vars), kept);

    // Revoked: agents started from now on get none.
    vcx.update(|_, cx| crate::ui_state::update(cx, |u| *u = std::mem::take(u).with_extension("questions", |x| {
        x.grants.insert(AGENTS_ENV.into(), Decision { granted: false, at: 2 });
    })));
    vcx.run_until_parked();
    pitwall_core::engine::lifecycle::create(&engine, req(&p_on)).unwrap();
    let launched = provider.launched().len();
    assert!(env_of(launched - 2, "RELEASE_URL").is_some(), "before the revoke");
    assert_eq!(env_of(launched - 1, "RELEASE_URL"), None, "revoked: none");
}

/// `skillProjects` (the projects given a skill, from before) become the
/// projects it is off for: every other project Pitwall has.
#[gpui::test]
fn skill_projects_from_before_become_the_projects_it_is_off_for(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::ui_state::init(None, cx);
        crate::ui_state::update(cx, |u| *u = std::mem::take(u).with_extension("hello", |x| x.skill_projects = vec!["/work/alpha".into()]));
        super::agent_env::migrate_projects(&["/work/alpha".into(), "/work/beta".into(), "/work/gamma".into()], cx);
        let x = crate::ui_state::get(cx).extension("hello");
        assert!(x.skill_projects.is_empty());
        assert_eq!(x.projects_off, ["/work/beta", "/work/gamma"]);
        assert!(super::agent_env::on_in("hello", "/work/alpha/", cx));
        assert!(!super::agent_env::on_in("hello", "/work/beta", cx));
        assert!(super::agent_env::on_in("other", "/work/beta", cx), "another extension: on everywhere");
    });
}
