//! Host Programs controls, rendered offscreen with neutral command lines.
//! `PITWALL_PROGRAM_SHOTS=/tmp/program-shots cargo test -p pitwall-app programs_shots -- --ignored`

use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::AtomicBool};
use std::time::Duration;

use gpui::{px, size, AnyWindowHandle, AppContext, HeadlessAppContext};
use pitwall_core::extensions::permissions::{Decision, PROGRAMS};
use pitwall_core::extensions::programs::supervisor::{State, Status, Supervisor};
use pitwall_core::testing::TempDir;

use super::{Always, Managed};

struct Shell(gpui::AnyView);
impl gpui::Render for Shell {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{div, prelude::*};
        let t = crate::theme::theme(cx).clone();
        div().size_full().bg(t.bg).text_color(t.text).child(self.0.clone())
    }
}

#[test]
#[ignore]
fn programs_shots() {
    let Ok(out) = std::env::var("PITWALL_PROGRAM_SHOTS") else { return };
    let out = PathBuf::from(out); std::fs::create_dir_all(&out).unwrap();
    let t = TempDir::new("program-shots");
    let root = t.path().join("data");
    let dir = root.join("extensions/programs"); std::fs::create_dir_all(&dir).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/programs");
    for name in ["extension.json", "tile.wasm"] { std::fs::copy(fixture.join(name), dir.join(name)).unwrap(); }
    let mut cx = HeadlessAppContext::with_platform(crate::platform::screenshot_text_system(), Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark()); crate::kit::init(cx); crate::ui_state::init(None, cx);
        crate::extensions::init(Some(root.clone()), cx); crate::extensions::catalog::set_bundle(None, cx);
        crate::settings::data::set_page(cx, pitwall_proto::settings::Page::Extensions);
        crate::ui_state::update(cx, |u| *u = std::mem::take(u).set_extension("programs", true).with_extension("programs", |p| {
            p.grants.insert(PROGRAMS.into(), Decision { granted: true, at: 1_764_288_000 });
            p.program_grants.push(Always { key: "fixture".into(), line: "/usr/local/bin/example-helper serve --listen 127.0.0.1:8791".into(), folder: "its private data folder".into(), variables: vec!["HELPER_TOKEN=secret(token)".into()], scope: "Keep running; HTTP access at http://127.0.0.1:8791".into() });
        }));
        super::model(cx).update(cx, |p, _| {
            p.managed.insert("programs".into(), Managed { generation: 0, previous: vec![], supervisor: Arc::new(Supervisor::new()), cancelled: Arc::new(AtomicBool::new(false)), queued_logs: Arc::new(std::sync::atomic::AtomicUsize::new(0)), downloads: Arc::new(std::sync::Mutex::new(())), download_cancellations: Default::default(), requests: Default::default(), prepared: Default::default(), states: [("server".into(), Status { state: State::Running, pid: Some(42), exit: None, why: Some("Listening on 127.0.0.1:8791".into()) })].into(), logs: [("server".into(), ["Ready on http://127.0.0.1:8791".into(), "A request completed (200)".into()].into())].into(), pending: Default::default(), cancelled_pending: Default::default() });
        });
    });
    let settings = std::rc::Rc::new(std::cell::RefCell::new(None)); let save = settings.clone();
    let w = cx.open_window(size(px(1100.), px(900.)), move |_, cx| {
        let v = cx.new(crate::settings::view::SettingsView::extensions_surface); *save.borrow_mut() = Some(v.clone()); cx.new(|_| Shell(v.into()))
    }).unwrap();
    let settings = settings.borrow().clone().unwrap(); let w: AnyWindowHandle = w.into();
    cx.update(|cx| settings.update(cx, |v, cx| v.show_extension_detail(Some("programs"), cx)));
    for (name, light) in [("dark", false), ("light", true)] {
        cx.update(|cx| cx.set_global(if light { crate::theme::Theme::light() } else { crate::theme::Theme::dark() }));
        for _ in 0..3 { cx.run_until_parked(); let _ = cx.update_window(w, |_, w, _| w.refresh()); std::thread::sleep(Duration::from_millis(20)); }
        cx.update(|cx| settings.read(cx).scroll_by(px(480.)));
        cx.run_until_parked(); let _ = cx.update_window(w, |_, w, _| w.refresh()); cx.run_until_parked();
        cx.capture_screenshot(w).unwrap().save(out.join(format!("programs-page-{name}.png"))).unwrap();
        cx.update(|cx| settings.read(cx).scroll_by(px(-480.)));
    }
}
