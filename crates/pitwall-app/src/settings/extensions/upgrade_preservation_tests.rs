//! A native bundled update across a major tile version: retained data and
//! opaque secure-store account, explicit review of newly requested reach.
//! All files are temporary; no component, native program or HTTP server runs.
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pitwall_core::extensions::{install, permissions};
use pitwall_core::paths::Paths;
use pitwall_core::testing::TempDir;
use pitwall_proto::settings::Page;
use serde_json::{json, Value};

use super::super::view::{SettingsView, HEIGHT};
use crate::extensions::{catalog, connections};
use crate::platform::secrets::{Memory, SecretStore};

const ID: &str = "bridge";
const KEY: &str = "fixture-operator-key";
const SERVER: &str = "http://127.0.0.1:9";

fn manifest(version: &str, fresh: bool) -> Value {
    let mut m = json!({"v":2,"id":ID,"name":"Bridge","version":version,
        "settings":[{"key":"server","type":"url","label":"Server","default":"http://127.0.0.1:7"},
                    {"key":"apiKey","type":"secret","label":"Operator API key"}],
        "permissions":{"net":{"reason":"Read your fixture server","hosts":["{setting:server}"]}},
        "contributes":{"tiles":[{"id":"main","title":"Bridge","wasm":"tile.wasm"}]}});
    if fresh {
        m["contributes"]["setup"] = json!({"view":"main"});
        m["permissions"]["programs"] = json!({"reason":"Manage the fixture server","commands":[{"command":"fixture-bridge-never-run","args":["--version"]}]});
        m["permissions"]["agents.env"] = json!({"reason":"Tell agents where the fixture server is","names":["BRIDGE_URL","BRIDGE_SESSION"]});
    } else {
        // An inert legacy declaration: the extension stays off, and the
        // update review can explicitly describe its retained data.
        m["service"] = json!({"label":"Bridge server","run":["fixture-bridge-never-run","--data","{data}"],"ready":{"line":"fixture-ready"}});
    }
    m
}
fn ship(bundle: &Path, m: &Value) {
    let dir = bundle.join(ID);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("extension.json"), serde_json::to_vec_pretty(m).unwrap()).unwrap();
    let wasm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/hello/tile.wasm");
    std::fs::copy(wasm, dir.join("tile.wasm")).unwrap();
}
fn init(root: &Path, store: Arc<Memory>, cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(Some(root.to_path_buf()), cx);
        crate::extensions::init(Some(root.to_path_buf()), cx);
        crate::extensions::set_test_secret_store(store, cx);
        crate::accounts::model(cx).update(cx, |m, _| m.set_paths(Paths::new(root)));
        cx.set_global(crate::tiles::DataDir(root.to_path_buf()));
        crate::settings::data::set_page(cx, Page::Extensions);
    });
}
fn frame(cx: &mut VisualTestContext) {
    cx.update(|w,_| w.refresh());
    cx.run_until_parked();
}
fn until(cx: &mut VisualTestContext, what: &str, mut ready: impl FnMut(&mut VisualTestContext) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        frame(cx);
        if ready(cx) {return;}
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn click(view: &Entity<SettingsView>, cx: &mut VisualTestContext, selector: &'static str) {
    frame(cx);
    let b = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing native control {selector}"));
    let (top, bottom) = (gpui::px(120.), gpui::px(HEIGHT-40.));
    let dy = if b.bottom() > bottom {b.bottom()-bottom} else if b.origin.y < top {b.origin.y-top} else {gpui::px(0.)};
    if dy != gpui::px(0.) {
        view.update(cx, |v,cx| {v.scroll_by(dy); cx.notify();});
        frame(cx);
    }
    let b = cx.debug_bounds(selector).expect("native control remains drawn");
    cx.simulate_click(b.center(), Modifiers::none());
    frame(cx);
}
fn assert_kept(root: &Path, data: &Path, account: &str, store: &Memory, cx: &mut gpui::App) {
    assert_eq!(std::fs::read(data).unwrap(), b"fixture-queue-v2\n");
    assert_eq!(data, Paths::new(root).extension_data_dir(ID).join("state/queue.db"));
    assert_eq!(store.get(account).unwrap().as_deref(), Some(KEY));
    let target = connections::settings_target(ID, cx).expect("same connection retained");
    assert_eq!(crate::extensions::account(target.secrets_name(), "apiKey", cx), account);
    assert_eq!(target.values.get("server").map(String::as_str), Some(SERVER));
    assert!(target.secrets_set.iter().any(|key| key == "apiKey"));
    let m = crate::extensions::manifest_of(ID, cx).unwrap();
    let decisions = crate::ui_state::get(cx).extension(ID).grants;
    assert!(decisions.get("net").is_some_and(|d| d.granted));
    let mut waiting: Vec<_> = permissions::undecided(&m, &decisions).iter().map(|p| p.name.as_str()).collect();
    waiting.sort();
    assert_eq!(waiting, ["agents.env", "programs"]);
    assert!(!crate::tiles::grants_of(&m, cx).has("programs") && !crate::tiles::grants_of(&m, cx).has("agents.env"));
    assert!(!crate::ui_state::get(cx).extension_on(ID), "review/update does not turn it on");
}

#[gpui::test]
fn a_native_major_update_keeps_api_key_and_data_while_new_permissions_wait(cx: &mut TestAppContext) {
    let t = TempDir::new("major-update-preservation");
    let root = t.path().join("data");
    let paths = Paths::new(&root);
    let bundle = t.path().join("bundle");
    ship(&bundle, &manifest("2.0.0", false));
    let old = install::bundled(&bundle).remove(0);
    install::install(&old, &paths.extensions_dir()).unwrap();
    let data = paths.extension_data_dir(ID).join("state/queue.db");
    std::fs::create_dir_all(data.parent().unwrap()).unwrap();
    std::fs::write(&data, b"fixture-queue-v2\n").unwrap();
    ship(&bundle, &manifest("3.0.0", true));
    let store = Arc::new(Memory::default());
    init(&root, store.clone(), cx);
    let done = Arc::new(Mutex::new(None));
    let done2 = done.clone();
    cx.update(|cx| {
        catalog::set_bundle(Some(bundle.clone()), cx);
        connections::set_setting_value(ID, "server", Some(SERVER.into()), cx).unwrap();
        crate::extensions::set_secret(ID, "apiKey", KEY.into(), cx, move |error,_| *done2.lock().unwrap()=Some(error));
        crate::ui_state::update(cx, |u| *u=std::mem::take(u).with_extension(ID, |e| {
            e.enabled=false;
            e.grants.insert("net".into(), permissions::Decision {granted:true,at:1});
        }));
    });
    let (view, vcx) = cx.add_window_view(|_,cx| SettingsView::extensions_surface(cx));
    vcx.simulate_resize(gpui::size(gpui::px(1100.),gpui::px(2000.)));
    until(vcx, "the memory secure-store write", |_| done.lock().unwrap().is_some());
    assert_eq!(*done.lock().unwrap(), Some(None));
    let account = vcx.update(|_,cx| {
        let target=connections::settings_target(ID,cx).unwrap();
        crate::extensions::account(target.secrets_name(),"apiKey",cx)
    });
    view.update(vcx, |v,cx| {v.show_extension_detail(Some(ID),cx); v.exts_open(ID); cx.notify();});
    until(vcx, "native Review button", |cx| cx.debug_bounds("extension-update-bridge").is_some());
    click(&view,vcx,"extension-update-bridge");
    until(vcx,"prepared update review",|cx| view.read_with(cx,|v,_|v.exts.prepared.contains_key(ID)));
    let review = view.read_with(vcx,|v,_| v.exts.prepared[ID].changes.iter().map(|c| format!("{}\n{}",c.title,c.lines.join("\n"))).collect::<Vec<_>>().join("\n"));
    assert!(review.contains("programs") && review.contains("agents.env") && review.contains("not granted until you allow them"), "actual native review: {review}");
    assert!(review.contains("its data stays"), "actual native data-retention review: {review}");
    assert_eq!(install::local(&paths.extensions_dir().join(ID)).version.as_deref(), Some("2.0.0"));
    assert_eq!(store.get(&account).unwrap().as_deref(),Some(KEY));
    click(&view,vcx,"extension-review-update-bridge");
    until(vcx,"the installed 3.0.0 copy",|cx| cx.update(|_,cx|crate::extensions::manifest_of(ID,cx).and_then(|m|m.version).as_deref()==Some("3.0.0")));
    vcx.update(|_,cx| assert_kept(&root,&data,&account,&store,cx));
    assert_eq!(install::previous(&paths.extensions_dir(),ID).and_then(|m|m.version).as_deref(),Some("2.0.0"));
    vcx.executor().advance_clock(Duration::from_millis(300));
    until(vcx,"saved grant metadata", |_| crate::main_screen::workspace::load(&root).extension(ID).grants.contains_key("net"));

    // A fresh App and reloaded account/ui files, using the same external
    // memory secure store, proves retention does not rely on old globals.
    let mut reopened=vcx.new_app();
    init(&root,store.clone(),&mut reopened);
    reopened.update(|cx| assert_kept(&root,&data,&account,&store,cx));
}
