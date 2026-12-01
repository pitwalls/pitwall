//! The tiles of the extensions shipped in this repository, in the app
//! itself, headless (GPUI's test platform, no window shown): for every
//! `tests/fixtures/extensions/*/test/app.json`, the extension is installed from its
//! retained fixture or app bundle (its opaque tile.wasm), settings and secrets set, turned
//! on with what it asks for, and its tile opened against a fake server on
//! this computer that answers from the fixture's table, through the app's
//! own `net`. Each step clicks a node and waits for texts.
//!
//! The fixture:
//!
//! - `tile`: the tile's id, or `setup: true` to show its Setup view on
//!   its extension page instead.
//! - `cases`: optional nonempty array of fixture objects. Each overrides
//!   top-level defaults and runs with separate temporary data and server.
//!   `settings`, `secrets`, `server` and `steps` replace those defaults
//!   whole, so cases never share credentials or server responses.
//! - `without`: manifest keys left out of the installed copy, each with
//!   why (a `service`, so that nothing real is started).
//! - `settings`, `secrets`: values to set; `{url}` is the fake's address.
//! - `server`: `{method, path, status?, body?, headers?, hold?}`, matched in order on
//!   the method and the path without its query; optional string `headers` are returned
//!   exactly for protocol negotiation tests. `hold` keeps the request
//!   open (a long poll with no news). Anything else is a 404.
//! - `size`: the view's width and height.
//! - `steps`: `{click?, see, shot?, status?}`; `status` also waits for the
//!   host connection pill, such as `connected` or `signed out`.
//!
//! With `PITWALL_TILE_SHOTS=<folder>`, each step's `shot` is saved there,
//! dark and light, as `<extension>-<shot>-<theme>.png`.
#![cfg(target_os = "macos")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{px, size, AnyWindowHandle, AppContext, Entity, HeadlessAppContext};
use pitwall_core::testing::TempDir;
use pitwall_proto::settings::Page;
use pitwall_tile_host::ui;
use serde_json::Value;

use crate::extensions::catalog;
use crate::settings::view::SettingsView;

const WAIT: Duration = Duration::from_secs(120);

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/extensions")
}

/// A fake HTTP server on 127.0.0.1 answering from a table; held requests
/// stay open until it is dropped.
struct Fake {
    url: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn start(table: Vec<Value>) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (table, seen2) = (Arc::new(table), seen.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (table, seen) = (table.clone(), seen2.clone());
                std::thread::spawn(move || answer(stream, &table, &seen));
            }
        });
        Fake { url, seen }
    }
}

fn answer(mut stream: TcpStream, table: &[Value], seen: &Mutex<Vec<String>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let path = target.split('?').next().unwrap_or("").to_string();
    seen.lock().unwrap().push(format!("{method} {path}"));
    let row = table.iter().find(|r| r["method"].as_str() == Some(method.as_str()) && r["path"].as_str() == Some(path.as_str()));
    let Some(row) = row else { return reply(&mut stream, 404, &serde_json::json!({ "error": { "code": "not_found", "message": "not found" } })) };
    if row["hold"].as_bool() == Some(true) {
        // Open until the other side gives up or the test ends.
        let _ = reader.read_to_end(&mut Vec::new());
        return;
    }
    reply_headers(&mut stream, row["status"].as_u64().unwrap_or(200) as u16, &row["body"], row.get("headers"));
}

fn reply(stream: &mut TcpStream, status: u16, body: &Value) {
    reply_headers(stream,status,body,None);
}

fn reply_headers(stream:&mut TcpStream,status:u16,body:&Value,headers:Option<&Value>){
    let extra=headers.and_then(Value::as_object).into_iter().flatten().map(|(k,v)|format!("{k}: {}\r\n",v.as_str().expect("string header"))).collect::<String>();
    let body = serde_json::to_vec(body).unwrap();
    let head = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n{extra}\r\n", body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

fn with_url(v: &Value, url: &str) -> Option<String> {
    v.as_str().map(|s| s.replace("{url}", url))
}

#[test]
fn shipped_tiles_work_in_the_app() {
    let mut ran = 0;
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(fixtures_dir()).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("test/app.json").is_file()).collect();
    dirs.sort();
    for dir in dirs {
        run(&dir);
        ran += 1;
    }
    assert!(ran > 0, "no retained extension fixture has a test/app.json");
}

fn run(dir: &Path) {
    let path = dir.join("test/app.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for fixture in cases(&fixture, &path) {
        let payload = if dir.join("extension.json").is_file() { dir.to_path_buf() } else {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/extensions").join(dir.file_name().unwrap())
        };
        run_case(&payload, &fixture);
    }
}

/// Expand independent cases before starting a server or touching test data.
fn cases(fixture: &Value, path: &Path) -> Vec<Value> {
    let object = fixture.as_object().unwrap_or_else(|| panic!("{}: fixture must be an object", path.display()));
    let expanded = match object.get("cases") {
        None => vec![fixture.clone()],
        Some(value) => {
            let values = value.as_array().filter(|v| !v.is_empty()).unwrap_or_else(|| panic!("{}: cases must be a nonempty array", path.display()));
            values.iter().enumerate().map(|(i, value)| {
                let overrides = value.as_object().unwrap_or_else(|| panic!("{}: case {} must be an object", path.display(), i + 1));
                assert!(!overrides.contains_key("cases"), "{}: nested cases are not supported", path.display());
                let mut merged = object.clone();
                merged.remove("cases");
                merged.extend(overrides.clone());
                Value::Object(merged)
            }).collect()
        }
    };
    for (i, fixture) in expanded.iter().enumerate() {
        let at = format!("{}, case {}", path.display(), i + 1);
        if let Some(setup) = fixture.get("setup") { assert!(setup.is_boolean(), "{at}: setup must be true or false"); }
        assert!(fixture["setup"] == true || fixture["tile"].as_str().is_some_and(|v| !v.is_empty()), "{at}: name tile or set setup to true");
        for name in ["settings", "secrets"] {
            if let Some(value) = fixture.get(name) {
                assert!(value.as_object().is_some_and(|v| v.values().all(Value::is_string)), "{at}: {name} must be an object of strings");
            }
        }
        if let Some(server) = fixture.get("server") {
            let rows = server.as_array().unwrap_or_else(|| panic!("{at}: server must be an array"));
            for row in rows {
                assert!(row["method"].as_str().is_some_and(|v| !v.is_empty()) && row["path"].as_str().is_some_and(|v| v.starts_with('/')), "{at}: each server row needs method and an absolute path");
                if let Some(status) = row.get("status") { assert!(status.as_u64().is_some_and(|s| (100..=599).contains(&s)), "{at}: server status must be 100–599"); }
                if let Some(headers)=row.get("headers"){assert!(headers.as_object().is_some_and(|h|h.iter().all(|(k,v)|!k.is_empty()&&k.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-')&&v.as_str().is_some_and(|s|!s.contains(['\r','\n'])))),"{at}: headers must be safe HTTP names and single-line string values");}
                if let Some(hold) = row.get("hold") { assert!(hold.is_boolean(), "{at}: server hold must be true or false"); }
            }
        }
        if let Some(size) = fixture.get("size") {
            assert!(size.as_array().is_some_and(|s| s.len() == 2 && s.iter().all(|n| n.as_f64().is_some_and(|n| n > 0.))), "{at}: size must hold two positive numbers");
        }
        if let Some(upgrade) = fixture.get("upgrade_from") {
            assert!(upgrade.is_object() && upgrade["manifest"].is_object(), "{at}: upgrade_from needs an old manifest object");
            if let Some(data) = upgrade.get("data") {
                let data=data.as_object().unwrap_or_else(||panic!("{at}: upgrade_from data must be an object of strings"));
                for (key,value) in data {
                    assert!(value.is_string(),"{at}: upgrade_from data values must be strings");
                    crate::settings::extensions::upgrade_preservation_tests::fixture_data_path(Path::new("fixture-data"),key);
                }
            }
            if let Some(permissions)=upgrade.get("permissions") {assert!(permissions.as_array().is_some_and(|p|p.iter().all(|p|p.as_str().is_some_and(|p|!p.is_empty()))),"{at}: upgrade_from permissions must be names");}
            if let Some(shot)=upgrade.get("shot") {assert!(shot.as_str().is_some_and(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_-".contains(&b))),"{at}: upgrade_from shot must use letters, digits, underscore or hyphen");}
        }
        let steps = fixture["steps"].as_array().filter(|s| !s.is_empty()).unwrap_or_else(|| panic!("{at}: steps must be a nonempty array"));
        for step in steps {
            assert!(step["see"].as_array().is_some_and(|v| !v.is_empty() && v.iter().all(Value::is_string)), "{at}: each step needs nonempty see strings");
            if let Some(click) = step.get("click") { assert!(click.is_string(), "{at}: click must be a node path"); }
            if let Some(env) = step.get("agentEnv") {
                assert!(env.as_object().is_some_and(|v| !v.is_empty() && v.iter().all(|(k,v)| !k.is_empty() && v.is_string())), "{at}: agentEnv must be a nonempty object of expected strings");
            }
            if let Some(status) = step.get("status") { assert!(status.as_str().is_some_and(|s| ["off", "on", "needs setup", "connecting", "connected", "signed out", "stopped", "error"].iter().any(|v| s.eq_ignore_ascii_case(v))), "{at}: status must name a host connection state"); }
            if let Some(shot) = step.get("shot") { assert!(shot.as_str().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))), "{at}: shot must use letters, digits, underscore or hyphen"); }
        }
    }
    expanded
}

fn run_case(dir: &Path, fixture: &Value) {
    let mut manifest: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("extension.json")).unwrap()).unwrap();
    let id = manifest["id"].as_str().unwrap().to_string();
    for key in fixture["without"].as_object().into_iter().flat_map(|o| o.keys()) {
        manifest.as_object_mut().unwrap().remove(key);
    }
    let setup = fixture["setup"].as_bool().unwrap_or(false);
    let tile_id = fixture["tile"].as_str().unwrap_or_default().to_string();
    let fake = Fake::start(fixture["server"].as_array().cloned().unwrap_or_default());
    let shots = std::env::var("PITWALL_TILE_SHOTS").ok().map(PathBuf::from);
    if let Some(s) = &shots {
        std::fs::create_dir_all(s).unwrap();
    }

    // Its folder as shipped, but for what the fixture leaves out, in the
    // extensions folder (as installed).
    let t = TempDir::new("shipped-tiles");
    let root = t.path().join("data");
    let src = pitwall_core::paths::Paths::new(root.clone()).extensions_dir().join(&id);
    let upgrade = fixture.get("upgrade_from").map(|from| crate::settings::extensions::upgrade_preservation_tests::prepare_upgrade_from(&manifest,from,dir,&root,t.path()));
    if upgrade.is_none() {
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("extension.json"),serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
        for tile in manifest["contributes"]["tiles"].as_array().into_iter().flatten() {
            let wasm=tile["wasm"].as_str().unwrap();
            std::fs::copy(dir.join(wasm),src.join(wasm)).unwrap_or_else(|e|panic!("{id}: its {wasm}: {e}"));
        }
    }

    let agents = fixture["steps"].as_array().into_iter().flatten().any(|s| s.get("agentEnv").is_some()).then(|| {
        assert!(["adapter", "service", "actions"].iter().all(|k| manifest.get(k).is_none()), "{id}: agentEnv assertions require a component-only fixture");
        FakeAgents::new(&root, t.path())
    });
    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    let r2 = root.clone();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::extensions::init(Some(r2), cx);
        catalog::set_bundle(None, cx);
        if let Some(offer)=&upgrade {
            crate::extensions::index::set_setup(None,cx);
            crate::extensions::set_test_secret_store(Arc::new(crate::platform::secrets::Memory::default()),cx);
            catalog::set_bundle(offer.folder.parent().map(Path::to_path_buf),cx);
        }
        cx.set_global(super::DataDir(root.clone()));
        let paths = pitwall_core::paths::Paths::new(root.clone());
        crate::accounts::model(cx).update(cx, |m, _| m.set_paths(paths));
        crate::settings::data::set_page(cx, Page::Extensions);
        if let Some(agents) = &agents {
            crate::extensions::set_engine(agents.engine.clone(), cx);
            crate::extensions::follow(cx);
        }
    });
    let settle = |cx: &mut HeadlessAppContext, what: &str, done: &mut dyn FnMut(&mut gpui::App) -> bool| {
        let end = Instant::now() + WAIT;
        loop {
            cx.run_until_parked();
            if cx.update(|cx| done(cx)) {
                return;
            }
            assert!(Instant::now() < end, "{what}: timed out");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let shot = |cx: &mut HeadlessAppContext, w: AnyWindowHandle, name: &str| {
        let Some(out) = &shots else { return };
        for (theme, light) in [("dark", false), ("light", true)] {
            cx.update(|cx| cx.set_global(if light { crate::theme::Theme::light() } else { crate::theme::Theme::dark() }));
            cx.run_until_parked();
            let _ = cx.update_window(w, |_, window, _| window.refresh());
            cx.run_until_parked();
            let img = cx.capture_screenshot(w).expect("rendered");
            img.save(out.join(format!("{id}-{name}-{theme}.png"))).expect("saved");
        }
        cx.update(|cx| cx.set_global(crate::theme::Theme::dark()));
    };

    // Set up, and turned on.
    let sv = std::rc::Rc::new(std::cell::RefCell::new(None));
    let sv2 = sv.clone();
    let (shell_w, shell_h) = if setup {
        (fixture["size"][0].as_f64().unwrap_or(1040.) as f32, fixture["size"][1].as_f64().unwrap_or(900.) as f32)
    } else { (900., 730.) };
    let shell = cx
        .open_window(size(px(shell_w), px(shell_h)), move |_, cx| {
            let v = if setup { cx.new(SettingsView::extensions_surface) } else { cx.new(|cx| SettingsView::new(true, cx)) };
            *sv2.borrow_mut() = Some(v.clone());
            cx.new(|_| super::tests::Shell(v.into(), false))
        })
        .unwrap();
    let settings: Entity<SettingsView> = sv.borrow().clone().unwrap();
    let found = cx.update(|cx| crate::extensions::found(cx).iter().map(|f| f.manifest.as_ref().map(|m| m.id.clone()).map_err(Clone::clone)).collect::<Vec<_>>());
    assert!(found.iter().any(|f| f.as_deref() == Ok(id.as_str())), "{id}: not found: {found:?}");
    let errors = Arc::new(Mutex::new(Vec::new()));
    cx.update(|cx| {
        for (k, v) in fixture["settings"].as_object().into_iter().flatten() {
            crate::extensions::connections::set_setting_value(&id, k, with_url(v, &fake.url), cx).unwrap();
        }
        for (k, v) in fixture["secrets"].as_object().into_iter().flatten() {
            let e = errors.clone();
            crate::extensions::set_secret(&id, k, with_url(v, &fake.url).unwrap(), cx, move |err, _| e.lock().unwrap().extend(err));
        }
    });
    cx.run_until_parked();
    if let Some(offer)=&upgrade {
        settle(&mut cx,"old fixture secret metadata",&mut |cx|fixture["secrets"].as_object().into_iter().flat_map(|s|s.keys()).all(|key|crate::extensions::connections::settings_secrets_set(&id,cx).contains(key)));
        assert!(errors.lock().unwrap().is_empty(),"{id}: old secret storage failed");
        let snapshot=cx.update(|cx|crate::settings::extensions::upgrade_preservation_tests::UpgradeSnapshot::capture(&root,&id,&fixture["upgrade_from"],cx));
        cx.update(|cx|settings.update(cx,|v,cx| {
            v.show_extension_detail(Some(&id),cx);
            v.fixture_review_upgrade(&id,offer.clone(),cx);
        }));
        settle(&mut cx,"native upgrade review",&mut |cx|settings.read(cx).fixture_upgrade_review(&id).is_some());
        snapshot.assert_review(&cx.update(|cx|settings.read(cx).fixture_upgrade_review(&id).unwrap()));
        if let Some(name)=fixture["upgrade_from"]["shot"].as_str() {shot(&mut cx,shell.into(),name);}
        cx.update(|cx|settings.update(cx,|v,cx|v.fixture_apply_upgrade(&id,cx)));
        settle(&mut cx,"native update completed",&mut |cx| {
            assert!(settings.read(cx).fixture_upgrade_error(&id).is_none(),"{id}: native update failed: {:?}",settings.read(cx).fixture_upgrade_error(&id));
            crate::extensions::manifest_of(&id,cx).and_then(|m|m.version)==offer.manifest.version
        });
        cx.update(|cx|snapshot.assert_kept(cx));
    }
    assert!(errors.lock().unwrap().is_empty(), "{id}: {:?}", errors.lock().unwrap());
    let i2 = id.clone();
    cx.update(|cx| {
        // An explicit fake-launch assertion opts this fixture into the
        // off-by-default environment permission; product defaults stay intact.
        if agents.is_some() {
            crate::ui_state::update(cx, |u| *u = u.clone().with_extension(&i2, |e| {
                e.grants.insert("agents.env".into(), pitwall_core::extensions::permissions::Decision {granted:true, at:1});
            }));
        }
        settings.update(cx, |v, cx| v.debug_permissions(&i2, cx));
    });
    cx.run_until_parked();
    cx.update(|cx| {
        settings.update(cx, |v, cx| v.debug_permissions_on(cx));
        // Register status targets before a frame can start a component,
        // as the real app's follower does, without starting an adapter.
        if manifest.get("adapter").is_none() {
            crate::extensions::hub::hub(cx).update(cx, |hub, cx| hub.reconcile(cx));
        }
    });
    cx.run_until_parked();
    settle(&mut cx, "turned on", &mut |cx| crate::ui_state::get(cx).extension_on(&id));

    // Its Setup view in the host-owned page, or its ordinary tile.
    let (win, tile) = if setup {
        assert!(manifest["contributes"]["setup"]["view"].is_string(), "{id}: fixture asks for Setup but its manifest names none");
        cx.update(|cx| settings.update(cx, |v, cx| v.show_extension_detail(Some(&id), cx)));
        settle(&mut cx, "its Setup view", &mut |cx| settings.read(cx).setup_view_shown().is_some());
        let tile = cx.update(|cx| settings.read(cx).setup_view_shown().unwrap().1);
        (shell.into(), tile)
    } else {
        let (w, h) = (fixture["size"][0].as_f64().unwrap_or(900.) as f32, fixture["size"][1].as_f64().unwrap_or(560.) as f32);
        let vt = std::rc::Rc::new(std::cell::RefCell::new(None));
        let vt2 = vt.clone();
        let key = format!("{id}/{tile_id}");
        let win = cx
            .open_window(size(px(w), px(h)), move |_, cx| {
                let v = crate::main_screen::view_tile::view(&key, cx);
                *vt2.borrow_mut() = Some(v.clone());
                cx.new(|_| super::tests::Shell(v.into(), true))
            })
            .unwrap();
        let vtile: Entity<crate::main_screen::view_tile::ViewTile> = vt.borrow().clone().unwrap();
        settle(&mut cx, "the tile", &mut |cx| vtile.read(cx).tile().is_some());
        let tile = cx.update(|cx| vtile.read(cx).tile().cloned()).unwrap();
        (win.into(), tile)
    };
    for (n, step) in fixture["steps"].as_array().into_iter().flatten().enumerate() {
        if let Some(path) = step["click"].as_str() {
            let ok = cx.update(|cx| tile.read(cx).click(path, ui::MouseButton::Left, ui::Modifiers::empty(), 1, ui::Point { x: 1., y: 1. }, cx));
            assert!(ok, "{id}, step {}: no node {path} to click; it shows {:?}", n + 1, cx.update(|cx| tile.read(cx).texts()));
        }
        let want: Vec<String> = step["see"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect();
        let status = step["status"].as_str();
        let what = format!("{id}, step {}: {want:?}, host status {status:?} (requests: {:?})", n + 1, fake.seen.lock().unwrap());
        let deadline = Instant::now() + WAIT;
        settle(&mut cx, &what, &mut |cx| {
            let texts = tile.read(cx).texts();
            let status_matches = status.is_none_or(|expected| {
                let m = crate::extensions::manifest_of(&id, cx).expect("its manifest");
                let connection = crate::extensions::connections::settings_target(&id, cx);
                crate::settings::extensions::card_status(&m, connection.as_ref(), cx).0.eq_ignore_ascii_case(expected)
            });
            let found = status_matches && want.iter().all(|w| texts.iter().any(|t| t.contains(w.as_str())));
            assert!(found || Instant::now() < deadline, "{what}: current texts {texts:?}; live requests {:?}", fake.seen.lock().unwrap());
            found
        });
        if let Some(expected) = step["agentEnv"].as_object() {
            settle(&mut cx, "component agent variables published", &mut |cx| {
                let vars = crate::ui_state::get(cx).extension(&id).agent_vars;
                expected.keys().all(|key| vars.iter().any(|v| &v.name == key))
            });
            cx.run_until_parked();
            agents.as_ref().expect("fake agents enabled").assert_env(&id, expected, fixture, &fake.url);
        }
        if let Some(name) = step["shot"].as_str() {
            shot(&mut cx, win, name);
        }
    }
    let _ = cx.update_window(win, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

/// Launch through the ordinary engine lifecycle, with all machine execution
/// handled by FakeExec/FakeProvider. Constructed only for agentEnv assertions.
struct FakeAgents {
    engine: pitwall_core::Shared,
    provider: Arc<pitwall_core::testing::FakeProvider>,
    project: String,
}
impl FakeAgents {
    fn new(root: &Path, temp: &Path) -> Self {
        use pitwall_core::testing::{FakeExec, FakeProvider, ManualClock, MemStore, RecordingSink};
        let project = temp.join("fixture-project");
        std::fs::create_dir_all(&project).unwrap();
        let project = project.to_string_lossy().into_owned();
        let exec = FakeExec::new();
        exec.dir(&project);
        let provider = FakeProvider::named("local", "this-mac", exec);
        let engine = pitwall_core::Engine::open(pitwall_core::Deps {
            paths: pitwall_core::paths::Paths::new(root), events: RecordingSink::new(),
            clock: ManualClock::new(1), store: MemStore::with(vec![]), providers: vec![provider.clone()],
        });
        Self {engine, provider, project}
    }
    fn assert_env(&self, id: &str, expected: &serde_json::Map<String, Value>, fixture: &Value, url: &str) {
        use pitwall_core::{engine::lifecycle, model::CreateAgentRequest};
        let agent = lifecycle::create(&self.engine, CreateAgentRequest {kind:"shell".into(), project_path:self.project.clone(), ..Default::default()}).expect("fake agent starts");
        let launches = self.provider.launched();
        let launch = launches.last().expect("fake provider recorded its launch");
        let facts = pitwall_core::extensions::Facts {project:&self.project, agent:&agent.name, agent_id:&agent.id, settings:None};
        for (key, value) in expected {
            let value = pitwall_core::extensions::expand(&value.as_str().unwrap().replace("{url}", url), &facts).expect("fixture name facts");
            let actual = launch.env.iter().rev().find(|(k,_)| k == key).map(|(_,v)| v);
            assert_eq!(actual, Some(&value), "{id}: fake agent launch variable {key}");
        }
        for secret in fixture["secrets"].as_object().into_iter().flat_map(|s| s.values()).filter_map(Value::as_str).filter(|s| !s.is_empty()) {
            let secret = secret.replace("{url}", url);
            assert!(!launch.env.iter().any(|(_,v)| v.contains(&secret)) && !launch.command_line.contains(&secret), "{id}: fixture secret leaked to a fake agent launch");
        }
        lifecycle::stop(&self.engine, &agent.id).expect("fake agent stops");
    }
}

#[test]
fn shipped_fixture_agent_env_reaches_a_fake_agent_without_plaintext_secrets() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/questions");
    let fixture = serde_json::json!({
        "tile":"main", "settings":{"server":"{url}"}, "secrets":{"token":"fixture-private-token"},
        "steps":[{"see":["Release 0.9"]}, {"click":"env/set", "see":["Variables set: 3"],
            "agentEnv":{"RELEASE_URL":"{url}", "RELEASE_AGENT":"{project}", "RELEASE_SESSION":"{agent_id}"}}]
    });
    let fixtures = cases(&fixture, Path::new("fixture/app.json"));
    run_case(&dir, &fixtures[0]);
}

#[test]
#[should_panic(expected = "agentEnv must be a nonempty object of expected strings")]
fn malformed_agent_env_expectation_has_a_clear_error() {
    cases(&serde_json::json!({"tile":"main","steps":[{"see":["Ready"],"agentEnv":{"EXAMPLE":5}}]}), Path::new("app.json"));
}

#[test]
fn fixture_cases_are_independent_and_keep_the_original_single_case_shape() {
    let base = serde_json::json!({"tile":"main","settings":{"server":"{url}"},"steps":[{"see":["Ready"]}]});
    assert_eq!(cases(&base, Path::new("app.json")), vec![base.clone()]);
    let mut multiple = base.clone();
    multiple["cases"] = serde_json::json!([{"secrets":{}},{"secrets":{"token":"fixture-key"}}]);
    let expanded = cases(&multiple, Path::new("app.json"));
    assert_eq!(expanded.len(), 2);
    assert_eq!(expanded[0]["settings"], base["settings"]);
    assert_eq!(expanded[0]["secrets"], serde_json::json!({}));
    assert_eq!(expanded[1]["secrets"]["token"], "fixture-key");
}

#[test]
#[should_panic(expected = "cases must be a nonempty array")]
fn empty_fixture_cases_have_a_clear_error() {
    cases(&serde_json::json!({"cases":[]}), Path::new("app.json"));
}

#[test]
#[should_panic(expected="upgrade_from data path must be relative without traversal")]
fn upgrade_fixture_cases_reject_data_traversal() {
    cases(&serde_json::json!({"tile":"main","upgrade_from":{"manifest":{},"data":{"../outside":"x"}},"steps":[{"see":["Ready"]}]}),Path::new("app.json"));
}

#[test]
fn shipped_fixture_upgrade_keeps_old_key_data_and_new_permission_review() {
    let source=Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/questions");
    let t=TempDir::new("upgrade-fixture-source");
    let mut fresh:Value=serde_json::from_slice(&std::fs::read(source.join("extension.json")).unwrap()).unwrap();
    fresh["version"]=serde_json::json!("3.0.0");
    fresh["permissions"]["programs"]=serde_json::json!({"reason":"Manage a fixture server","commands":[{"command":"fixture-never-run","args":["--version"]}]});
    let mut old=fresh.clone();
    old["version"]=serde_json::json!("2.0.0");
    old["permissions"].as_object_mut().unwrap().remove("programs");
    old["permissions"].as_object_mut().unwrap().remove("agents.env");
    old["service"]=serde_json::json!({"label":"Fixture server","run":["fixture-never-run","--data","{data}"],"ready":{"line":"fixture-ready"}});
    std::fs::write(t.path().join("extension.json"),serde_json::to_vec_pretty(&fresh).unwrap()).unwrap();
    std::fs::copy(source.join("tile.wasm"),t.path().join("tile.wasm")).unwrap();
    let fixture=serde_json::json!({"tile":"main","settings":{"server":"{url}"},"secrets":{"token":"fixture-upgrade-private-key"},
        "upgrade_from":{"manifest":old,"data":{"state/queue.db":"fixture-old-queue\n"},"permissions":["programs","agents.env"]},
        "steps":[{"see":["Release 0.9"]},{"click":"env/set","see":["Variables set: 3"],
            "agentEnv":{"RELEASE_URL":"{url}","RELEASE_AGENT":"{project}","RELEASE_SESSION":"{agent_id}"}}]});
    run_case(t.path(),&cases(&fixture,Path::new("app.json"))[0]);
}

#[test]
fn fixture_http_headers_are_optional_and_preserved(){
    for headers in [None,Some(serde_json::json!({"Agention-API":"10"}))] {
        let mut row=serde_json::json!({"method":"GET","path":"/example","body":{}});
        if let Some(value)=&headers{row["headers"]=value.clone();}
        let fake=Fake::start(vec![row]);
        let mut stream=TcpStream::connect(fake.url.trim_start_matches("http://")).unwrap();
        stream.write_all(b"GET /example HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").unwrap();
        let mut response=String::new();stream.read_to_string(&mut response).unwrap();
        assert_eq!(response.contains("Agention-API: 10\r\n"),headers.is_some());
    }
}
