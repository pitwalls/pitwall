//! Exact program approvals and live lifecycle, on GPUI's test platform.
//! The only native executable is this test binary, hard-linked into a
//! temporary PATH and invoked as one isolated helper test.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Entity, TestAppContext, VisualTestContext};
use pitwall_core::extensions::{permissions::{Decision, PROGRAMS}, programs::{Command, EnvValue, Request, supervisor::State}};
use pitwall_core::testing::TempDir;

use super::programs;

#[test]
fn program_child() {
    if std::env::var("PROGRAM_TEST_MODE").as_deref() != Ok("wait") { return; }
    println!("program-ready");
    std::thread::sleep(Duration::from_secs(10));
}

fn command() -> Command {
    Command { program: "helper".into(), args: vec!["--exact".into(), "extensions::programs_tests::program_child".into(), "--nocapture".into(), "--test-threads={setting:version}".into()], env: vec![("PROGRAM_TEST_MODE".into(), EnvValue::Text("wait".into()))], cwd: None, private_output: false }
}

fn fixture() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/programs") }

fn put(root: &Path) -> PathBuf {
    let dir = root.join("extensions/programs");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(fixture().join("tile.wasm"), dir.join("tile.wasm")).unwrap();
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(fixture().join("extension.json")).unwrap()).unwrap();
    m["settings"][1]["default"] = "1".into();
    m["permissions"]["programs"]["commands"] = serde_json::json!([{"command":"helper","args":command().args}]);
    std::fs::write(dir.join("extension.json"), serde_json::to_vec(&m).unwrap()).unwrap();
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let exe = std::env::current_exe().unwrap();
    let name = if exe.extension().is_some_and(|s| s == "exe") { "helper.exe" } else { "helper" };
    let dest = bin.join(name);
    std::fs::hard_link(&exe, &dest).or_else(|_| std::fs::copy(&exe, &dest).map(|_| ())).unwrap();
    bin
}

fn until(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        cx.update(|w, _| w.refresh()); cx.run_until_parked();
        if done(cx) { return; }
        assert!(Instant::now() < end, "no {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn open<'a>(root: &Path, cx: &'a mut TestAppContext) -> (Entity<crate::tiles::TileView>, Arc<pitwall_daemon::Approvals>, &'a mut VisualTestContext) {
    let bin = put(root);
    let approvals = pitwall_daemon::Approvals::new(Duration::from_secs(30));
    let a = approvals.clone();
    let root = root.to_path_buf();
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark()); crate::kit::init(cx); crate::ui_state::init(None, cx);
        super::set_test_secret_store(Arc::new(crate::platform::secrets::Memory::default()), cx);
        crate::extensions::init(Some(root.clone()), cx); crate::extensions::catalog::set_bundle(None, cx);
        cx.set_global(crate::tiles::DataDir(root.clone()));
        cx.set_global(super::actions::StepsPath(bin.to_string_lossy().into_owned()));
        cx.set_global(programs::ApprovalSource(a));
        crate::accounts::model(cx).update(cx, |m, _| m.set_paths(pitwall_core::paths::Paths::new(root)));
        crate::ui_state::update(cx, |u| *u = std::mem::take(u).set_extension("programs", true).with_extension("programs", |p| { p.grants.insert(PROGRAMS.into(), Decision::now(true)); }));
        super::follow(cx);
    });
    let (tile, vcx) = cx.add_window_view(|_, cx| crate::tiles::TileView::new("programs", "main", cx));
    until(vcx, "the component", |cx| tile.read_with(cx, |t, _| t.texts()).iter().any(|s| s == "Ready"));
    (tile, approvals, vcx)
}

fn ask(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let gen = crate::tiles::tiles(cx).read(cx).generation("programs").unwrap();
        programs::request("programs", gen, Request::Start { name: "server".into(), command: command(), listen: None }, cx);
        let status = programs::model(cx).read(cx).statuses("programs");
        assert!(status.iter().any(|(_, s)| s.state == State::Asking), "{status:?}");
    });
}

fn status(cx: &mut VisualTestContext) -> State {
    cx.update(|_, cx| programs::model(cx).read(cx).statuses("programs").into_iter().find(|(n, _)| n == "server").map(|(_, s)| s.state).unwrap_or(State::Stopped))
}

fn answer(approvals: &pitwall_daemon::Approvals, always: bool) {
    let pending = approvals.pending();
    approvals.answer(&pitwall_proto::ApprovalAnswer { id: pending[0].id.clone(), allow: true, remember: always }).unwrap();
}

fn stop(cx: &mut VisualTestContext) {
    cx.update(|_, cx| programs::model(cx).update(cx, |p, cx| p.stop("programs", "server", cx)));
    until(cx, "the program stopped", |cx| status(cx) == State::Stopped);
}

#[gpui::test]
fn a_program_starts_after_confirming_its_exact_line_and_revoke_stops_it(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx);
    until(cx, "its approval", |_| !approvals.pending().is_empty());
    assert_eq!(status(cx), State::Asking);
    let shown = &approvals.pending()[0];
    assert!(shown.details.iter().any(|s| s.contains("--test-threads=1")));
    assert_eq!(shown.always.as_deref(), Some("Always"));
    answer(&approvals, true);
    until(cx, "the approved process", |cx| status(cx) == State::Running);
    assert_eq!(cx.update(|_, cx| crate::ui_state::get(cx).extension("programs").program_grants.len()), 1);
    cx.update(|_, cx| super::calls::decide("programs", PROGRAMS, false, cx));
    let all = cx.update(|_, cx| programs::hold("programs", true, cx));
    until(cx, "its process group ended", |_| all.iter().all(|s| s.settled()));
    assert_eq!(status(cx), State::Stopped);
    assert!(all.iter().all(|s| s.listening().is_empty()));
}

#[gpui::test]
fn a_setting_changed_during_approval_asks_for_the_new_line(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-setting");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx);
    until(cx, "first approval", |_| !approvals.pending().is_empty());
    let first = approvals.pending()[0].id.clone();
    cx.update(|_, cx| super::connections::set_setting_value("programs", "version", Some("2".into()), cx)).unwrap();
    answer(&approvals, true);
    until(cx, "a new exact-line approval", |_| approvals.pending().first().is_some_and(|a| a.id != first));
    assert!(approvals.pending()[0].details.iter().any(|s| s.contains("--test-threads=2")));
    assert_eq!(status(cx), State::Asking);
    assert!(cx.update(|_, cx| crate::ui_state::get(cx).extension("programs").program_grants.is_empty()), "the outdated Always answer was not kept");
    answer(&approvals, false);
    until(cx, "the newly approved process", |cx| status(cx) == State::Running);
    stop(cx);
}

#[gpui::test]
fn removing_always_keeps_the_delivered_run_and_asks_next_time(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-always");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx); until(cx, "approval", |_| !approvals.pending().is_empty()); answer(&approvals, true);
    until(cx, "running", |cx| status(cx) == State::Running);
    let key = cx.update(|_, cx| crate::ui_state::get(cx).extension("programs").program_grants[0].key.clone());
    cx.update(|_, cx| programs::remove_always("programs", &key, cx));
    assert_eq!(status(cx), State::Running);
    stop(cx); ask(cx); until(cx, "approval after Remove", |_| !approvals.pending().is_empty());
    cx.update(|_, cx| super::calls::decide("programs", PROGRAMS, false, cx));
    until(cx, "pending approval cancelled", |_| approvals.pending().is_empty());
    assert!(matches!(status(cx), State::Stopped | State::Denied));
}

#[gpui::test]
fn update_hold_stops_before_data_copy_and_quit_stops_the_next_generation(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-update");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx); until(cx, "approval", |_| !approvals.pending().is_empty()); answer(&approvals, true);
    until(cx, "running", |cx| status(cx) == State::Running);
    let old_gen = cx.update(|_, cx| crate::tiles::tiles(cx).read(cx).generation("programs").unwrap());
    let all = cx.update(|_, cx| programs::hold("programs", true, cx));
    until(cx, "the update barrier", |_| all.iter().all(|s| s.settled()));
    assert_eq!(status(cx), State::Stopped);
    cx.update(|_, cx| { programs::hold("programs", false, cx); });
    until(cx, "the replacement component", |cx| cx.update(|_, cx| crate::tiles::tiles(cx).read(cx).generation("programs").is_some_and(|g| g != old_gen)));
    ask(cx);
    until(cx, "the replacement program", |cx| status(cx) == State::Running);
    assert!(approvals.pending().is_empty(), "the same resolved command retains Always after the update barrier");
    let all = cx.update(|_, cx| programs::quit(cx));
    until(cx, "quit stops all groups", |_| all.iter().all(|s| s.settled()));
    assert!(all.iter().all(|s| s.listening().is_empty()));
}

#[gpui::test]
fn turning_the_extension_off_stops_its_program_group(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-off");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx); until(cx, "approval", |_| !approvals.pending().is_empty()); answer(&approvals, false);
    until(cx, "running", |cx| status(cx) == State::Running);
    cx.update(|_, cx| crate::ui_state::update(cx, |u| *u = std::mem::take(u).set_extension("programs", false)));
    until(cx, "off stops its group", |cx| status(cx) == State::Stopped);
}

#[gpui::test]
fn removal_waits_for_its_program_before_deleting_its_files(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-remove");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx); until(cx, "approval", |_| !approvals.pending().is_empty()); answer(&approvals, false);
    until(cx, "running", |cx| status(cx) == State::Running);
    let result = std::rc::Rc::new(std::cell::RefCell::new(None)); let save = result.clone();
    cx.update(|_, cx| {
        let m = super::manifest_of("programs", cx).unwrap();
        super::catalog::remove_one(&m, true, cx, move |outcome, _| *save.borrow_mut() = Some(outcome));
    });
    until(cx, "removal completed", |_| result.borrow().is_some());
    assert_eq!(*result.borrow(), Some(super::catalog::Outcome::Done));
    assert!(!t.path().join("extensions/programs").exists());
    assert!(!t.path().join("extension-data/programs").exists());
    assert!(matches!(status(cx), State::Stopped | State::Denied));
}

#[gpui::test]
fn stop_withdraws_a_pending_start_and_never_delivers_it(cx: &mut TestAppContext) {
    let t = TempDir::new("program-app-stop-asking");
    let (_tile, approvals, cx) = open(t.path(), cx);
    ask(cx); until(cx, "approval", |_| !approvals.pending().is_empty());
    cx.update(|_, cx| programs::model(cx).update(cx, |p, cx| p.stop("programs", "server", cx)));
    until(cx, "the stopped approval", |_| approvals.pending().is_empty());
    until(cx, "the denied pending start", |cx| status(cx) == State::Denied);
    assert!(cx.update(|_, cx| crate::ui_state::get(cx).extension("programs").program_grants.is_empty()));
}
