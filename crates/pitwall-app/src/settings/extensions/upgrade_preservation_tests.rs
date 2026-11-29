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
        m["contributes"]["setup"] = json!({"view":"setup"});
        m["permissions"]["programs"] = json!({"reason":"Manage the fixture server","commands":[{"command":"fixture-bridge-never-run","args":["--version"]}]});
        m["permissions"]["agents.env"] = json!({"reason":"Tell agents where the fixture server is","names":["BRIDGE_URL","BRIDGE_SESSION"]});
    } else {
        // An inert legacy declaration: the extension stays off, and the
        // update review can explicitly describe its retained data.
        m["service"] = json!({"label":"Bridge server","run":["fixture-bridge-never-run","--data","{data}"],"ready":{"line":"fixture-ready"}});
    }
    m
}
fn init(root: &Path, store: Arc<Memory>, cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(Some(root.to_path_buf()), cx);
        crate::extensions::init(Some(root.to_path_buf()), cx);
        crate::extensions::set_test_secret_store(store, cx);
        crate::extensions::index::set_setup(None,cx);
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

#[gpui::test]
fn a_native_major_update_keeps_api_key_and_data_while_new_permissions_wait(cx: &mut TestAppContext) {
    let t = TempDir::new("major-update-preservation");
    let root = t.path().join("data");
    let paths = Paths::new(&root);
    let source=Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/hello");
    let from=json!({"manifest":manifest("2.0.0",false),"data":{"state/queue.db":"fixture-queue-v2\n"},"permissions":["programs","agents.env"]});
    let offer=prepare_upgrade_from(&manifest("3.0.0",true),&from,&source,&root,t.path());
    let bundle=offer.folder.parent().unwrap().to_path_buf();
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
    let changes=view.read_with(vcx,|v,_|v.fixture_upgrade_review(ID).unwrap());
    let snapshot=vcx.update(|_,cx|UpgradeSnapshot::capture(&root,ID,&from,cx));
    snapshot.assert_review(&changes);
    assert!(changes.iter().any(|c|c.title.contains("its data stays")),"actual native data-retention review: {changes:?}");
    assert_eq!(install::local(&paths.extensions_dir().join(ID)).version.as_deref(), Some("2.0.0"));
    assert_eq!(store.get(&account).unwrap().as_deref(),Some(KEY));
    click(&view,vcx,"extension-review-update-bridge");
    until(vcx,"the installed 3.0.0 copy",|cx| {assert!(view.read_with(cx,|v,_|v.fixture_upgrade_error(ID)).is_none()); cx.update(|_,cx|crate::extensions::manifest_of(ID,cx).and_then(|m|m.version).as_deref()==Some("3.0.0"))});
    vcx.update(|_,cx| snapshot.assert_kept(cx));
    assert_eq!(install::previous(&paths.extensions_dir(),ID).and_then(|m|m.version).as_deref(),Some("2.0.0"));
    vcx.executor().advance_clock(Duration::from_millis(300));
    until(vcx,"saved grant metadata", |_| crate::main_screen::workspace::load(&root).extension(ID).grants.contains_key("net"));

    // A fresh App and reloaded account/ui files, using the same external
    // memory secure store, proves retention does not rely on old globals.
    let mut reopened=vcx.new_app();
    init(&root,store.clone(),&mut reopened);
    reopened.update(|cx| snapshot.assert_kept(cx));
}

/// Upgrade fixtures are trusted source, but their file names must stay within
/// the isolated extension data directory on every platform.
pub(crate) fn fixture_data_path(root: &Path, key: &str) -> std::path::PathBuf {
    assert!(!key.is_empty() && !key.contains(['\\', ':', '\0']) && Path::new(key).components().all(|c| matches!(c,std::path::Component::Normal(_))), "upgrade_from data path must be relative without traversal: {key}");
    root.join(key)
}
fn stage_manifest(source: &Path, to: &Path, value: &Value) -> pitwall_core::extensions::Manifest {
    let manifest=pitwall_core::extensions::parse(&value.to_string()).expect("upgrade fixture manifest is valid");
    std::fs::create_dir_all(to).unwrap();
    std::fs::write(to.join("extension.json"),serde_json::to_vec_pretty(value).unwrap()).unwrap();
    let mut files=pitwall_core::extensions::media::files(source,&manifest).expect("fixture media is valid");
    files.extend(manifest.contributes.tiles.iter().map(|t|t.wasm.clone()));
    files.sort(); files.dedup();
    for file in files {
        let target=fixture_data_path(to,&file);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(source.join(file),target).expect("fixture file exists");
    }
    manifest
}
/// Install the inert old copy as a bundled installation and stage the real new
/// manifest/components. Neither version runs during this preparation.
pub(crate) fn prepare_upgrade_from(new: &Value, from: &Value, source: &Path, root: &Path, work: &Path) -> install::Offer {
    let id=new["id"].as_str().expect("new fixture id");
    let old_dir=work.join("upgrade-old").join(id);
    let new_dir=work.join("upgrade-new").join(id);
    let old=stage_manifest(source,&old_dir,&from["manifest"]);
    let fresh=stage_manifest(source,&new_dir,new);
    assert_eq!(old.id,fresh.id,"upgrade_from identity must match the fresh copy");
    assert!(old.version.as_ref().zip(fresh.version.as_ref()).is_some_and(|(a,b)|install::compare_versions(a,b).is_lt()),"upgrade_from must be an older version");
    let paths=Paths::new(root);
    install::install(&install::Offer {manifest:old,folder:old_dir,origin:install::Origin::Bundled},&paths.extensions_dir()).unwrap();
    for (key,value) in from["data"].as_object().into_iter().flatten() {
        let path=fixture_data_path(&paths.extension_data_dir(id),key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path,value.as_str().expect("upgrade_from data values are strings")).unwrap();
    }
    install::Offer {manifest:fresh,folder:new_dir,origin:install::Origin::Bundled}
}
/// Opaque host-side snapshot taken before Update. Re-entry of fixture settings
/// or secrets after the update cannot hide a preservation regression.
pub(crate) struct UpgradeSnapshot {
    root:std::path::PathBuf,
    id:String,
    data:std::collections::BTreeMap<String,String>,
    values:std::collections::BTreeMap<String,String>,
    secrets:Vec<(String,String,String)>,
    permissions:Vec<String>,
}
impl UpgradeSnapshot {
    pub(crate) fn capture(root:&Path,id:&str,from:&Value,cx:&mut gpui::App)->Self {
        assert!(!crate::ui_state::get(cx).extension_on(id),"old upgrade fixture must stay off");
        assert!(crate::tiles::try_tiles(cx).is_none_or(|t|t.read(cx).get(id).is_none_or(|r|r.state!=crate::tiles::State::Running)),"old fixture component must not run before upgrade");
        let target=connections::settings_target(id,cx);
        let store=crate::extensions::secret_store(cx);
        let mut secrets=vec![];
        if let Some(target)=&target {
            for key in &target.secrets_set {
                let account=crate::extensions::account(target.secrets_name(),key,cx);
                let value=store.get(&account).unwrap().expect("seeded fixture secret is present");
                secrets.push((key.clone(),account,value));
            }
        }
        Self {root:root.into(),id:id.into(),data:from["data"].as_object().into_iter().flatten().map(|(k,v)|(k.clone(),v.as_str().unwrap().into())).collect(),values:target.map(|t|t.values).unwrap_or_default(),secrets,
            permissions:from["permissions"].as_array().into_iter().flatten().map(|p|p.as_str().unwrap().into()).collect()}
    }
    pub(crate) fn assert_review(&self,changes:&[install::Change]) {
        let actual=changes.iter().map(|c|format!("{}\n{}",c.title,c.lines.join("\n"))).collect::<Vec<_>>().join("\n");
        for permission in &self.permissions {assert!(actual.contains(permission),"native upgrade review omits {permission}: {actual}");}
        if !self.permissions.is_empty() {assert!(actual.contains("not granted until you allow them"),"native review must explain pending grants: {actual}");}
    }
    pub(crate) fn assert_kept(&self,cx:&mut gpui::App) {
        for (key,value) in &self.data {
            let path=fixture_data_path(&Paths::new(&self.root).extension_data_dir(&self.id),key);
            assert_eq!(std::fs::read(&path).unwrap(),value.as_bytes(),"upgrade kept data file {key}");
        }
        let target=connections::settings_target(&self.id,cx);
        assert_eq!(target.as_ref().map(|t|t.values.clone()).unwrap_or_default(),self.values,"upgrade kept saved settings");
        let store=crate::extensions::secret_store(cx);
        for (key,account,value) in &self.secrets {
            let target=target.as_ref().expect("existing secret connection retained");
            assert_eq!(crate::extensions::account(target.secrets_name(),key,cx),*account,"upgrade kept the opaque secure-store account");
            assert!(target.secrets_set.contains(key) && store.get(account).unwrap().as_ref()==Some(value),"upgrade kept secret {key}");
        }
        let manifest=crate::extensions::manifest_of(&self.id,cx).unwrap();
        let decisions=crate::ui_state::get(cx).extension(&self.id).grants;
        let pending=permissions::undecided(&manifest,&decisions);
        for permission in &self.permissions {
            assert!(manifest.permissions.iter().any(|p|&p.name==permission) && pending.iter().any(|p|&p.name==permission) && !crate::tiles::grants_of(&manifest,cx).has(permission),"new permission {permission} waits for explicit Allow");
        }
        assert!(!crate::ui_state::get(cx).extension_on(&self.id),"upgrade fixture remains off until its ordinary setup phase");
    }
}
impl SettingsView {
    /// Test-only entry to the same callback as the native Review button.
    #[allow(dead_code)] // The macOS headless shipped-fixture runner calls it.
    pub(crate) fn fixture_review_upgrade(&mut self,id:&str,offer:install::Offer,cx:&mut gpui::Context<Self>) {self.review_update(id,offer,cx);}
    pub(crate) fn fixture_upgrade_error(&self,id:&str)->Option<String> {self.exts.failed.get(id).cloned()}
    pub(crate) fn fixture_upgrade_review(&self,id:&str)->Option<Vec<install::Change>> {self.exts.prepared.get(id).map(|p|p.changes.clone())}
    /// Test-only entry to the same callback as the native Update button.
    #[allow(dead_code)] // The macOS headless shipped-fixture runner calls it.
    pub(crate) fn fixture_apply_upgrade(&mut self,id:&str,cx:&mut gpui::Context<Self>) {self.start_update(id,false,cx);}
}

#[test]
#[should_panic(expected="upgrade_from data path must be relative without traversal")]
fn upgrade_fixture_refuses_parent_data_paths() {fixture_data_path(Path::new("fixture-data"),"../outside.db");}
