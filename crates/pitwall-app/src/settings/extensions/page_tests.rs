//! Settings → Extensions as a page, headless (GPUI's test platform): the
//! Installed tab's search, filters, order, rows and keys, an extension's
//! detail page, and Browse with a fixture index (its states, search,
//! categories, Verified only, a listing's page, Report a problem) and an
//! install from the index that stops at the package's trust screen.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};
use pitwall_core::testing::TempDir;
use pitwall_proto::settings::Page;

use super::super::view::SettingsView;
use super::page::{Filters, OnOff, Sort, Tab};
use crate::extensions::catalog;
use crate::extensions::index;
use pitwall_core::testing::index::IndexFixture;

const WAIT: Duration = Duration::from_secs(60);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// Folder `from` put in `exts` as `id`, with only `files` (and `dirs`).
fn put(exts: &Path, id: &str, from: &Path, files: &[&str], dirs: &[&str]) -> PathBuf {
    let to = exts.join(id);
    std::fs::create_dir_all(&to).unwrap();
    for f in files {
        if from.join(f).exists() {
            std::fs::copy(from.join(f), to.join(f)).unwrap();
        }
    }
    for d in dirs {
        if from.join(d).is_dir() {
            copy_dir(&from.join(d), &to.join(d));
        }
    }
    to
}

/// A png of `w`×`h` in two tones, for screenshots.
pub(crate) fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| if (x / 24 + y / 24) % 2 == 0 { image::Rgba([70, 90, 140, 255]) } else { image::Rgba([40, 50, 80, 255]) });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Three extensions put in `exts` by hand: C4 diagrams (tiles, agent
/// tools, a README), Demo inbox (an inbox, settings) and Hello (tiles,
/// agent tools, a README, licence, changelog and a screenshot). Their
/// folders' times: C4 newest, then Hello, then Demo inbox.
pub(crate) fn installed(exts: &Path, shot: Option<&Path>) {
    let c4 = put(exts, "c4", &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/extensions/c4"), &["extension.json", "tile.wasm", "input.schema.json", "README.md"], &["assets"]);
    let demo = put(exts, "demo-inbox", &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/extensions/demo-inbox"), &["extension.json", "adapter.mjs"], &[]);
    let hello = put(exts, "hello", &repo().join("crates/pitwall-tile-host/tests/fixtures/hello"), &["extension.json", "tile.wasm", "input.schema.json"], &["assets"]);
    std::fs::write(hello.join("README.md"), "# Hello\n\nA counter, a greeting and a text field: the tile host's own test fixture.\n\n- Open it from the palette\n- Agents can show a message in it\n").unwrap();
    std::fs::write(hello.join("LICENSE"), "Apache License\nVersion 2.0\n").unwrap();
    std::fs::write(hello.join("CHANGELOG.md"), "## 0.1.0\n\nThe first version.\n").unwrap();
    std::fs::create_dir_all(hello.join("screenshots")).unwrap();
    match shot {
        Some(s) => std::fs::copy(s, hello.join("screenshots/main.png")).map(|_| ()).unwrap(),
        None => std::fs::write(hello.join("screenshots/main.png"), png(96, 60)).unwrap(),
    }
    let now = SystemTime::now();
    for (dir, ago) in [(&c4, 10), (&hello, 3_600), (&demo, 86_400)] {
        std::fs::File::open(dir).unwrap().set_modified(now - Duration::from_secs(ago)).unwrap();
    }
}

/// A fixture index (built long ago, so stale): CI status (1.0.0
/// Verified, 1.1.0 not yet reviewed), DB browser (never reviewed, in
/// Databases), Old thing (needs a newer Pitwall). Its screenshots served.
pub(crate) fn fixture_index() -> IndexFixture {
    let f = IndexFixture::new();
    f.release("ci-status", "1.0.0", index::tests::CI_PERMS);
    f.release("ci-status", "1.1.0", index::tests::CI_PERMS);
    f.review("ci-status", "1.0.0");
    f.release("db-browser", "0.3.0", r#""files.read": {"reason": "Open the SQLite files in your project"}"#);
    f.edit("db-browser", |e| e.categories = vec!["databases".into()]);
    f.release("old-thing", "2.0.0", "");
    f.edit("old-thing", |e| e.categories = vec!["fun".into()]);
    publish(&f, "2026-01-02T10:00:00Z");
    f
}

/// Built at `now`, its screenshots served too.
pub(crate) fn publish(f: &IndexFixture, now: &str) {
    let b = f.publish(now);
    for (path, bytes) in b.screens {
        f.http.put(&format!("{}{path}", pitwall_core::testing::index::BASE), bytes);
    }
}

/// Now, as the index writes it.
pub(crate) fn recent() -> String {
    pitwall_core::extensions::index::format_time(index::now())
}

/// Browse reading `f`.
pub(crate) fn setup_of(f: &IndexFixture) -> index::Setup {
    use pitwall_core::extensions::index::IndexSource as _;
    let got = index::tests::needs_newer(f.source().fetch().unwrap());
    index::Setup::new(Arc::new(index::FixtureSource::new(got.index, got.blocked)), f.config(), f.http.clone(), "the test index")
}

pub(crate) fn init(root: &Path, cx: &mut TestAppContext) {
    let root = root.to_path_buf();
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        cx.bind_keys(super::page::bindings());
        cx.bind_keys(super::super::view::bindings());
        crate::ui_state::init(None, cx);
        crate::extensions::init(Some(root.clone()), cx);
        catalog::set_bundle(None, cx);
        index::set_setup(None, cx);
        cx.set_global(crate::tiles::DataDir(root.clone()));
        crate::settings::data::set_page(cx, Page::Extensions);
    });
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn until(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let end = Instant::now() + WAIT;
    loop {
        frame(cx);
        if done(cx) {
            return;
        }
        assert!(Instant::now() < end, "no {what} within {WAIT:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A selector as `debug_bounds` takes it (tests only: leaked).
fn sel(id: &str) -> &'static str {
    Box::leak(id.to_string().into_boxed_str())
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let id = sel(id);
    frame(cx);
    let b = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} isn't drawn"));
    cx.simulate_mouse_move(b.center(), None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_click(b.center(), Modifiers::none());
    cx.run_until_parked();
    frame(cx);
}

fn drawn(cx: &mut VisualTestContext, id: &str) -> bool {
    frame(cx);
    cx.debug_bounds(sel(id)).is_some()
}

fn state(view: &Entity<SettingsView>, cx: &mut VisualTestContext) -> (Tab, Option<String>, Vec<String>, Option<String>) {
    view.update(cx, |v, cx| v.extensions_page_state(cx))
}

fn ids(view: &Entity<SettingsView>, cx: &mut VisualTestContext) -> Vec<String> {
    state(view, cx).2
}

fn open_settings(view: &Entity<SettingsView>, cx: &mut VisualTestContext) {
    // The page at the window's full height (as in a tile), so a test sees
    // every card without scrolling.
    view.update(cx, |v, cx| v.set_tiled(true, cx));
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(2400.)));
    frame(cx);
}

/// A file install from the fixture publisher, without catalog enrollment.
fn file_install(root: &Path, f: &IndexFixture) -> PathBuf {
    use pitwall_core::extensions::{install, package};
    let bytes = pitwall_core::testing::index::tile_package("ci-status", "1.0.0", index::tests::CI_PERMS, &pitwall_core::testing::index::COMPONENT);
    let (_, files) = package::open_bytes(&bytes).unwrap();
    let folder = root.join("extensions/ci-status");
    std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
    package::unpack(&files, &folder).unwrap();
    let signer = f.author.signer();
    std::fs::write(folder.join(install::MARKER), serde_json::to_vec(&serde_json::json!({
        "source": { "package": "ci-status-1.0.0.pwtile" }, "sha256": package::sha256(&bytes),
        "signer": { "key": signer.key_id, "public": signer.public_key }
    })).unwrap()).unwrap();
    folder
}

#[gpui::test]
fn signed_file_updates_appear_on_installed_without_opening_browse(cx: &mut TestAppContext) {
    let temp = TempDir::new("file-catalog-update");
    let root = temp.path().join("data");
    let f = fixture_index();
    f.review("ci-status", "1.1.0");
    publish(&f, &recent());
    let folder = file_install(&root, &f);
    init(&root, cx);
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.show_extension_detail(Some("ci-status"), cx));
    until(cx, "catalog update on Installed", |cx| cx.debug_bounds("extension-catalog-review-ci-status").is_some());
    assert_eq!(state(&view, cx).0, Tab::Installed);
    click(cx, "extension-catalog-review-ci-status");
    until(cx, "signed update review", |cx| view.read_with(cx, |v, _| v.listing_trust_shown("ci-status")));
    assert_eq!(pitwall_core::extensions::install::local(&folder).version.as_deref(), Some("1.0.0"), "review never installs automatically");
    assert!(matches!(pitwall_core::extensions::install::origin(&folder), Some(pitwall_core::extensions::install::Origin::Package { index: None, .. })), "review never enrolls a file install automatically");
}

#[gpui::test]
fn newer_incompatible_release_remains_visible_and_untrusted_files_get_no_catalog_updates(cx: &mut TestAppContext) {
    use pitwall_core::extensions::index::IndexSource as _;
    let temp = TempDir::new("incompatible-update");
    let root = temp.path().join("data");
    let f = fixture_index();
    let folder = file_install(&root, &f);
    let mut got = f.source().fetch().unwrap();
    got.index.extensions.iter_mut().find(|l| l.id == "ci-status").unwrap().versions.iter_mut().find(|r| r.version == "1.1.0").unwrap().pitwall = Some(">=99.0.0".into());
    init(&root, cx);
    cx.update(|cx| index::set_setup(Some(index::Setup::new(Arc::new(index::FixtureSource::new(got.index, got.blocked)), f.config(), f.http.clone(), "test index")), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.show_extension_detail(Some("ci-status"), cx));
    until(cx, "visible host requirement", |cx| cx.debug_bounds("extension-update-host-ci-status").is_some());
    let offered = view.read_with(cx, |v, cx| v.offer_of(&v.listing_of("ci-status").unwrap(), cx));
    assert!(matches!(offered, super::browse::Offer::UnavailableUpdate { version, why } if version == "1.1.0" && why.contains("99.0.0")));
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    assert!(drawn(cx, "extension-update-requirement-ci-status"));
    // The ID alone must not enroll a file from another publisher or an
    // unsigned preview. Reading metadata never changes the installed copy.
    for marker in [serde_json::json!({"source":{"package":"foreign.pwtile"},"signer":{"key":"other","public":"other"}}), serde_json::json!({"source":{"package":"unsigned.pwtile"}}), serde_json::json!({"source":{"folder":"preview"}})] {
        std::fs::write(folder.join(pitwall_core::extensions::install::MARKER), serde_json::to_vec(&marker).unwrap()).unwrap();
        assert!(view.update(cx, |v, cx| v.index_update(&crate::extensions::manifest_of("ci-status", cx).unwrap(), cx)).is_none());
    }
}

#[gpui::test]
fn opening_installed_revalidates_cached_catalog_once(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use pitwall_core::extensions::index::IndexSource;
    struct Counted {
        got: index::Fetched,
        calls: Arc<AtomicUsize>,
    }
    impl IndexSource for Counted {
        fn fetch(&self) -> Result<index::Fetched, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.got.clone())
        }
    }
    let temp = TempDir::new("cached-catalog-update");
    let root = temp.path().join("data");
    let f = fixture_index();
    file_install(&root, &f);
    let cached = f.source().fetch().unwrap();
    f.review("ci-status", "1.1.0");
    publish(&f, &recent());
    let fresh = f.source().fetch().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    init(&root, cx);
    cx.update(|cx| {
        index::set_setup(Some(index::Setup::new(Arc::new(Counted { got: fresh, calls: calls.clone() }), f.config(), f.http.clone(), "test index")), cx);
        index::apply(index::Read { setup: index::setup(cx).unwrap(), fetched: Arc::new(cached) }, cx);
    });
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.show_extension_detail(Some("ci-status"), cx));
    until(cx, "new publication after cached read", |cx| cx.debug_bounds("extension-catalog-review-ci-status").is_some());
    for _ in 0..5 { frame(cx); }
    assert_eq!(calls.load(Ordering::SeqCst), 1, "cached data must revalidate, without fetching on each render");
}

#[gpui::test]
fn installed_search_filters_order_and_keys(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-installed");
    let root = t.path().join("data");
    let exts = root.join("extensions");
    installed(&exts, None);
    init(&root, cx);
    cx.update(|cx| crate::ui_state::update(cx, |s| *s = s.clone().set_extension("hello", true)));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    assert!(drawn(cx, "extensions-tabs"));

    // By name; the cards as always, each with its switch.
    assert_eq!(ids(&view, cx), ["c4", "demo-inbox", "hello"]);
    assert!(drawn(cx, "extension-switch-c4") && drawn(cx, "extension-details-hello"));
    // Recently updated: the newest folder first.
    view.update(cx, |v, cx| v.set_extension_filters(Filters::default(), Sort::Updated, false, cx));
    assert_eq!(ids(&view, cx), ["c4", "hello", "demo-inbox"]);

    // The search: words in any order, in its name, line or tiles.
    view.update(cx, |v, cx| v.set_extension_filters(Filters::default(), Sort::Name, false, cx));
    view.update_in(cx, |v, w, cx| v.search_extensions("diagrams agents", w, cx));
    assert_eq!(ids(&view, cx), ["c4"]);
    view.update_in(cx, |v, w, cx| v.search_extensions("nothing like this", w, cx));
    assert!(ids(&view, cx).is_empty());
    assert!(drawn(cx, "extensions-empty"));
    click(cx, "extensions-clear");
    assert_eq!(ids(&view, cx).len(), 3, "Clear brings them all back");

    // The filters.
    let only = |f: Filters| f;
    view.update(cx, |v, cx| v.set_extension_filters(only(Filters { on: OnOff::On, ..Default::default() }), Sort::Name, false, cx));
    assert_eq!(ids(&view, cx), ["hello"]);
    view.update(cx, |v, cx| v.set_extension_filters(only(Filters { on: OnOff::Off, ..Default::default() }), Sort::Name, false, cx));
    assert_eq!(ids(&view, cx), ["c4", "demo-inbox"]);
    view.update(cx, |v, cx| v.set_extension_filters(only(Filters { tools: true, ..Default::default() }), Sort::Name, false, cx));
    assert_eq!(ids(&view, cx), ["c4", "hello"]);
    view.update(cx, |v, cx| v.set_extension_filters(only(Filters { tiles: true, on: OnOff::Off, ..Default::default() }), Sort::Name, false, cx));
    assert_eq!(ids(&view, cx), ["c4"]);
    view.update(cx, |v, cx| v.set_extension_filters(only(Filters { updates: true, ..Default::default() }), Sort::Name, false, cx));
    assert!(ids(&view, cx).is_empty(), "no update offered");
    view.update(cx, |v, cx| v.set_extension_filters(Filters::default(), Sort::Name, false, cx));
    click(cx, "extensions-filter-services");
    assert!(ids(&view, cx).is_empty(), "none keeps a service");
    click(cx, "extensions-filter-services");
    assert_eq!(ids(&view, cx).len(), 3);

    // Rows: a compact row each, with its switch; a click opens its page.
    view.update(cx, |v, cx| v.set_extension_filters(Filters::default(), Sort::Name, true, cx));
    assert!(drawn(cx, "extension-row-c4") && drawn(cx, "extension-switch-demo-inbox"));
    assert!(!drawn(cx, "extension-details-c4"), "no cards in rows");

    // The keys: ⌘F focuses the search, ↓ moves the selection, Enter opens it.
    view.update_in(cx, |v, w, cx| w.focus(&v.focus, cx));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-f" } else { "ctrl-f" });
    frame(cx);
    let focused = view.update_in(cx, |v, w, cx| v.exts.page.search.as_ref().is_some_and(|i| i.read(cx).focus_handle(cx).is_focused(w)));
    assert!(focused, "⌘F focuses the search");
    cx.simulate_keystrokes("down down");
    assert_eq!(state(&view, cx).3.as_deref(), Some("demo-inbox"));
    cx.simulate_keystrokes("up up");
    assert_eq!(state(&view, cx).3.as_deref(), Some("hello"), "↑ wraps");
    cx.simulate_keystrokes("enter");
    frame(cx);
    assert_eq!(state(&view, cx).1.as_deref(), Some("hello"), "Enter opens the selected one");
}

#[gpui::test]
fn the_detail_page_has_everything_about_it(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-detail");
    let root = t.path().join("data");
    installed(&root.join("extensions"), None);
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    click(cx, "extension-details-hello");
    assert_eq!(state(&view, cx).1.as_deref(), Some("hello"));
    assert!(!drawn(cx, "extension-readme"), "setup starts without long metadata");
    click(cx, "extension-about-hello");
    // Details remain available with its switch and its footer (Remove …).
    for id in ["extension-card-hello", "extension-switch-hello", "extension-remove-hello", "extension-trust-hello", "extension-readme", "extension-screenshots", "extension-detail-permissions", "extension-adds-hello", "extension-detail-versions", "extension-detail-licence", "extension-licence-open-hello"] {
        assert!(drawn(cx, id), "{id} isn't drawn");
    }
    assert!(!drawn(cx, "extension-card-c4"), "only its own card");
    // Turned on, its permissions have switches on the card.
    click(cx, "extension-switch-hello");
    click(cx, "extension-permissions-on-hello");
    assert!(drawn(cx, "extension-open-hello-main"), "the extension has a direct Open action");
    assert!(!drawn(cx, "extension-agents-hello"), "optional agent controls start collapsed");
    click(cx, "extension-manage-hello");
    assert!(drawn(cx, "extension-agents-hello"), "agent tools and their switches remain available");
    assert!(!drawn(cx, "extension-detail-permissions"), "on: the card has them");
    click(cx, "extension-detail-back");
    assert_eq!(state(&view, cx).1, None);
    assert!(drawn(cx, "extension-card-c4"));
    // An agent's show_settings naming it opens its page.
    view.update(cx, |v, cx| v.open_extension("c4", cx));
    assert_eq!(state(&view, cx).1.as_deref(), Some("c4"));
    assert!(!drawn(cx, "extension-readme"));
    click(cx, "extension-about-c4");
    assert!(drawn(cx, "extension-readme"), "C4's README stays available");
}

#[gpui::test]
fn browse_reads_the_index_and_says_how_it_stands(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-browse");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);

    // No index set up: it says so.
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    assert!(drawn(cx, "extensions-browse-none"));

    // Offline, then an index that didn't check: each with Try again.
    let f = fixture_index();
    let failing = |why: &str| index::Setup::new(Arc::new(index::FixtureSource::failing(why)), f.config(), f.http.clone(), "the test index");
    cx.update(|_, cx| index::set_setup(Some(failing("Couldn't reach the extensions index: this computer seems to be offline.")), cx));
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "offline", |cx| cx.debug_bounds("extensions-browse-offline").is_some());
    cx.update(|_, cx| index::set_setup(Some(failing("index.json didn't check: not signed by the index key.")), cx));
    click(cx, "extensions-browse-again");
    until(cx, "the error", |cx| cx.debug_bounds("extensions-browse-error").is_some());
    cx.update(|_, cx| index::set_setup(Some(setup_of(&f)), cx));
    click(cx, "extensions-browse-again");
    until(cx, "the index", |cx| cx.debug_bounds("extensions-browse-ready").is_some());
    assert!(drawn(cx, "extensions-browse-stale"), "built long ago: it says it may be out of date");

    // Verified only, at first.
    let shown = |view: &Entity<SettingsView>, cx: &mut VisualTestContext| view.update(cx, |v, cx| v.browse_state_now(cx).1);
    assert_eq!(shown(&view, cx), ["ci-status"]);
    assert!(drawn(cx, "extension-listing-ci-status") && drawn(cx, "extension-verified-ci-status"));
    click(cx, "extensions-browse-verified");
    assert_eq!(shown(&view, cx), ["ci-status", "db-browser", "old-thing"]);
    click(cx, "extensions-browse-works");
    assert_eq!(shown(&view, cx), ["ci-status", "db-browser"]);
    click(cx, "extensions-category-databases");
    assert_eq!(shown(&view, cx), ["db-browser"]);
    click(cx, "extensions-category-all");
    view.update_in(cx, |v, w, cx| v.search_extensions("octo ci", w, cx));
    assert_eq!(shown(&view, cx), ["ci-status"]);
    view.update_in(cx, |v, w, cx| v.search_extensions("zzz", w, cx));
    assert!(drawn(cx, "extensions-browse-nothing"));
    click(cx, "extensions-browse-clear");
    assert_eq!(shown(&view, cx), ["ci-status"], "Clear: Verified only again");

    // A listing's page: screenshots, what it does, permissions with their
    // reasons and risk notes, versions and how each stands, licence,
    // Report a problem.
    click(cx, "extension-listing-ci-status");
    assert_eq!(state(&view, cx).1.as_deref(), Some("ci-status"));
    until(cx, "its README and screenshots", |cx| cx.debug_bounds("md-image").is_some() && cx.debug_bounds("extension-shot-0").is_some());
    assert!(f.http.requests().iter().any(|(u, _)| u.contains("/media/ci-status/")));
    // Its own icon, its README's own image shown, the network's a link
    // (never fetched).
    assert!(drawn(cx, "extension-listing-icon-ci-status") && drawn(cx, "md-image-link"));
    assert!(!f.http.requests().iter().any(|(u, _)| u.contains("shields.io")), "a README's network image isn't fetched");
    // A screenshot shown large, and closed.
    click(cx, "extension-shot-0");
    assert!(drawn(cx, "extension-shot-large"));
    assert_eq!(view.read_with(cx, |v, _| v.enlarged_screenshot()), Some(("listing/ci-status".into(), 0)));
    click(cx, "extension-shot-close");
    assert!(!drawn(cx, "extension-shot-large"));
    for id in ["extension-listing-page-ci-status", "extension-listing-about", "extension-listing-permissions", "extension-permission-risk-agents.queue", "extension-listing-versions", "extension-listing-licence", "extension-listing-report", "extension-report-ci-status"] {
        assert!(drawn(cx, id), "{id} isn't drawn");
    }
    let url = view.read_with(cx, |v, _| v.report_url_of("ci-status")).unwrap();
    assert!(url.starts_with("https://github.com/pitwalls/pitwall-extensions/issues/new?") && url.contains("ci-status") && url.contains("broken"), "{url}");
    click(cx, "extension-detail-back");
    assert_eq!(state(&view, cx).1, None);
    // The newest isn't reviewed yet: Install offers the Verified one.
    assert_eq!(view.read_with(cx, |v, cx| v.offer_of(&v.listing_of("ci-status").unwrap(), cx)), super::browse::Offer::Install("1.0.0".into()));
}

#[gpui::test]
fn browse_refresh_retries_failed_images_and_readme_but_keeps_valid_immutable_media(cx: &mut TestAppContext) {
    use pitwall_core::testing::index::BASE;
    let t = TempDir::new("ext-page-media-retry");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    let built = f.build(&recent(), None).unwrap();
    let listing = built.index.listing("ci-status").unwrap();
    let shot = &listing.media.screenshots[0];
    let failed = [shot.light.clone(), shot.dark.clone(), listing.readme.clone().unwrap()];
    let valid = [listing.media.icon.clone().unwrap(), listing.media.images.values().next().unwrap().clone()];
    for path in &failed {
        f.http.remove(&format!("{BASE}{path}"));
    }
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "the index", |cx| drawn(cx, "extensions-browse-ready"));
    click(cx, "extension-listing-ci-status");
    until(cx, "failed screenshots/README and valid icon/README image", |cx| {
        view.read_with(cx, |v, _| failed.iter().all(|p| v.browse_media_cached(p) == Some(false))
            && valid.iter().all(|p| v.browse_media_cached(p) == Some(true)))
    });
    assert!(!drawn(cx, "extension-shot-0") && !drawn(cx, "extension-readme"));
    let before = f.http.requests().len();
    for _ in 0..3 { frame(cx); }
    assert_eq!(f.http.requests().len(), before, "a failed media cache must not retry on every render");

    // The publisher repairs the immutable URLs. The operator uses the actual
    // Browse Refresh button and opens the listing again, without restarting.
    for path in &failed {
        let bytes = &built.screens.iter().find(|(p, _)| p == path).unwrap().1;
        f.http.put(&format!("{BASE}{path}"), bytes.clone());
    }
    click(cx, "extension-detail-back");
    click(cx, "extensions-browse-reload");
    until(cx, "refreshed index", |cx| drawn(cx, "extensions-browse-ready"));
    click(cx, "extension-listing-ci-status");
    until(cx, "recovered screenshots and README", |cx| {
        drawn(cx, "extension-shot-0") && drawn(cx, "md-image")
            && view.read_with(cx, |v, _| failed.iter().all(|p| v.browse_media_cached(p) == Some(true)))
    });
    let requests = f.http.requests();
    for path in &failed {
        assert_eq!(requests.iter().filter(|(url, _)| url == &format!("{BASE}{path}")).count(), 2, "failed {path} retries exactly on Refresh");
    }
    for path in &valid {
        assert_eq!(requests.iter().filter(|(url, _)| url == &format!("{BASE}{path}")).count(), 1, "valid {path} stays cached");
    }
    // A further explicit refresh while the detail is open retains all successful
    // content-addressed results, even if the server temporarily loses them again.
    for path in failed.iter().chain(&valid) { f.http.remove(&format!("{BASE}{path}")); }
    let before = f.http.requests().len();
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "ready detail after another refresh", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    assert!(drawn(cx, "extension-shot-0") && drawn(cx, "md-image"));
    assert_eq!(f.http.requests().len(), before, "valid immutable screenshots, icon and text are not discarded");
}

#[gpui::test]
fn browse_refresh_rebuilds_readme_mapping_when_image_count_stays_the_same(cx: &mut TestAppContext) {
    use pitwall_core::testing::index::BASE;
    use pitwall_core::extensions::index::{FixtureSource, IndexSource as _};
    let t = TempDir::new("ext-page-readme-mapping-refresh");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "the index", |cx| drawn(cx, "extensions-browse-ready"));
    click(cx, "extension-listing-ci-status");
    until(cx, "the original README image", |cx| drawn(cx, "md-image"));
    assert_eq!(view.read_with(cx, |v, _| v.browse_readme_images("ci-status")), ["media/flow.png"]);

    // A new README refers to the same immutable image under a new relative
    // name. Its bytes are already cached, so the loaded image count stays one
    // throughout Refresh; a count-only mapping cache would retain the old key.
    let mut got = index::tests::needs_newer(f.source().fetch().unwrap());
    let listing = got.index.extensions.iter_mut().find(|l| l.id == "ci-status").unwrap();
    let image = listing.media.images.remove("media/flow.png").unwrap();
    listing.media.images.insert("media/updated-flow.png".into(), image.clone());
    let readme = b"# Updated README\n\n![Updated flow](media/updated-flow.png)\n";
    let previous = listing.readme.as_ref().unwrap();
    let path = format!("{}/{}.md", previous.rsplit_once('/').unwrap().0, pitwall_core::extensions::package::sha256(readme));
    listing.readme = Some(path.clone());
    f.http.put(&format!("{BASE}{path}"), readme.to_vec());
    let setup = index::Setup::new(Arc::new(FixtureSource::new(got.index, got.blocked)), f.config(), f.http.clone(), "the refreshed test index");
    cx.update(|_, cx| index::set_setup(Some(setup), cx));
    let before = f.http.requests().iter().filter(|(url, _)| url == &format!("{BASE}{image}")).count();
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "updated README content", |cx| view.read_with(cx, |v, _| v.browse_media_cached(&path) == Some(true)));
    assert!(drawn(cx, "md-image"), "the refreshed README resolves its new relative image path");
    assert_eq!(view.read_with(cx, |v, _| v.browse_readme_images("ci-status")), ["media/updated-flow.png"]);
    assert_eq!(f.http.requests().iter().filter(|(url, _)| url == &format!("{BASE}{image}")).count(), before, "successful immutable image bytes remain cached");
}

#[gpui::test]
fn listing_permission_summary_wraps_within_the_detail_header(cx: &mut TestAppContext) {
    let t = TempDir::new("listing-summary-wrap");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::extensions_surface(cx));
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "catalog", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    view.update(cx, |v, cx| v.show_listing(Some("ci-status"), cx));
    for width in [980., 720., 420.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(800.)));
        frame(cx);
        let header = cx.debug_bounds("extension-listing-page-ci-status").unwrap();
        let row = cx.debug_bounds("extension-listing-summary").unwrap();
        let text = cx.debug_bounds("extension-listing-summary-text").unwrap();
        assert!(row.right() <= header.right() && text.right() <= row.right(), "summary overflows at {width}: {text:?}, {row:?}, {header:?}");
        if width == 420. {
            assert!(text.size.height > gpui::px(20.), "the long summary must wrap, not run off the header");
        }
    }
}

/// Hello with listing media: its own icon, a dark and light screenshot
/// with a caption, a README with its own image, one from the network and
/// one that goes out of its folder.
pub(crate) fn with_media(exts: &Path) {
    let hello = exts.join("hello");
    let m = std::fs::read_to_string(hello.join("extension.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&m).unwrap();
    v["icon"] = "assets/icon.png".into();
    v["tagline"] = "A counter and a greeting".into();
    v["categories"] = serde_json::json!(["fun"]);
    v["homepage"] = "https://example.com/hello".into();
    v["screenshots"] = serde_json::json!([{"path": "screenshots/main.png", "caption": "The counter, in your theme"}]);
    std::fs::write(hello.join("extension.json"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    std::fs::create_dir_all(hello.join("assets")).unwrap();
    std::fs::create_dir_all(hello.join("media")).unwrap();
    std::fs::write(hello.join("assets/icon.png"), pitwall_core::testing::png::art::notes(128)).unwrap();
    std::fs::remove_file(hello.join("screenshots/main.png")).unwrap();
    std::fs::write(hello.join("screenshots/main-dark.png"), png(160, 100)).unwrap();
    std::fs::write(hello.join("screenshots/main-light.png"), png(160, 100)).unwrap();
    std::fs::write(hello.join("media/flow.png"), png(240, 80)).unwrap();
    std::fs::write(exts.join("secret.png"), png(20, 20)).unwrap();
    std::fs::write(hello.join("README.md"), "# Hello\n\nA counter and a greeting.\n\n![How it flows](media/flow.png)\n\n![Build](https://img.shields.io/badge/build-passing-green.png)\n\n![Outside](../secret.png)\n").unwrap();
}

/// The detail page shows its own icon, the theme's screenshot with its
/// caption (larger on a click), its tagline and homepage, and its README
/// with its own image; one from the network is a link, one with `..`
/// isn't shown.
#[gpui::test]
fn the_detail_page_shows_its_listing_media(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-media");
    let root = t.path().join("data");
    installed(&root.join("extensions"), None);
    with_media(&root.join("extensions"));
    init(&root, cx);
    assert_eq!(cx.update(|cx| crate::extensions::manifest_of("hello", cx).map(|m| crate::extensions::icon_of(&m).to_string())).as_deref(), Some("ext-icon/hello"), "its own icon is what it is drawn with");
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    click(cx, "extension-details-hello");
    click(cx, "extension-about-hello");
    until(cx, "its README", |cx| cx.debug_bounds("md-image").is_some());
    for id in ["extension-detail-facts", "extension-screenshots", "extension-shot-0", "md-image", "md-image-link", "md-image-refused", "extension-homepage-hello"] {
        assert!(drawn(cx, id), "{id} isn't drawn");
    }
    assert!(!drawn(cx, "extension-shot-1"), "a dark and light pair is one screenshot");
    click(cx, "extension-shot-0");
    assert!(drawn(cx, "extension-shot-large"));
    click(cx, "extension-shot-large");
    assert!(!drawn(cx, "extension-shot-large"), "a click on it closes it");
    // An icon that isn't square isn't drawn: the extension icon is.
    std::fs::write(root.join("extensions/hello/assets/icon.png"), png(128, 64)).unwrap();
    cx.update(|_, cx| crate::extensions::rescan(cx));
    assert_eq!(cx.update(|_, cx| crate::extensions::manifest_of("hello", cx).map(|m| crate::extensions::icon_of(&m).to_string())).as_deref(), Some("extension"));
}

#[gpui::test]
fn installing_from_the_index_goes_through_the_trust_screen(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-install");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "the index", |cx| cx.debug_bounds("extensions-browse-ready").is_some());

    // Install on the card: downloaded, checked, then its trust screen on
    // its page; nothing is installed yet.
    click(cx, "extension-browse-install-ci-status");
    until(cx, "the trust screen", |cx| view.read_with(cx, |v, _| v.listing_trust_shown("ci-status")) && cx.debug_bounds("extension-add-file-install").is_some());
    assert_eq!(state(&view, cx).1.as_deref(), Some("ci-status"));
    assert!(drawn(cx, "extension-listing-key"));
    assert!(drawn(cx, "extension-listing-install-review"), "the download must transition to a dedicated review screen");
    assert!(!drawn(cx, "extension-listing-page-ci-status"), "the original Install header must not compete with confirmation");
    assert!(!root.join("extensions/ci-status").exists(), "not installed before Install");
    click(cx, "extension-add-file-install");
    until(cx, "the install", |cx| view.read_with(cx, |v, _| v.add_file_state().is_none()));
    assert!(root.join("extensions/ci-status/extension.json").exists());
    assert_eq!(state(&view, cx).0, Tab::Installed, "successful confirmation opens the installed extension");
    assert_eq!(state(&view, cx).1.as_deref(), Some("ci-status"));
    assert_eq!(view.read_with(cx, |v, cx| v.offer_of(&v.listing_of("ci-status").unwrap(), cx)), super::browse::Offer::Installed);
    // Recorded as from the index: its updates come from there.
    match pitwall_core::extensions::install::origin(&root.join("extensions/ci-status")) {
        Some(pitwall_core::extensions::install::Origin::Package { index, .. }) => assert_eq!(index.as_deref(), Some("pitwalls/pitwall-extensions")),
        o => panic!("{o:?}"),
    }

    // The daily check: the block list now covers it, so it is turned off
    // and its card says why.
    cx.update(|_, cx| crate::ui_state::update(cx, |s| *s = s.clone().set_extension("ci-status", true)));
    f.block(pitwall_core::extensions::index::Block { id: "ci-status".into(), versions: vec!["1.0.0".into()], sha256: vec![], reason: "sends tokens away".into(), date: "2026-11-27".into() });
    publish(&f, &recent());
    cx.update(|_, cx| index::set_setup(Some(setup_of(&f)), cx));
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "the block applied", |cx| cx.update(|_, cx| !crate::ui_state::get(cx).extension_on("ci-status")));
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Installed, cx));
    assert!(drawn(cx, "extension-index-note-ci-status"), "the turned-off line on its card");

    // A download that isn't what the index lists is refused.
    let url = format!("{}/releases/download/v0.3.0/db-browser-0.3.0.pwtile", IndexFixture::repository("db-browser"));
    f.http.put(&url, b"not it".to_vec());
    view.update(cx, |v, cx| v.show_listing(None, cx));
    click(cx, "extensions-browse-verified");
    click(cx, "extension-browse-install-db-browser");
    until(cx, "the refusal", |cx| cx.debug_bounds("extension-listing-note").is_some());
    assert!(!root.join("extensions/db-browser").exists());
}

#[gpui::test]
fn install_review_can_be_reopened_and_cancelled_without_restarting_download(cx: &mut TestAppContext) {
    let t = TempDir::new("browse-review-reopen");
    let root = t.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::extensions_surface(cx));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(900.)));
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "catalog", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    click(cx, "extension-browse-install-ci-status");
    until(cx, "prepared review", |cx| view.read_with(cx, |v, _| v.add_file_state().is_some_and(|(busy, _, id)| !busy && id.as_deref() == Some("ci-status"))));
    assert!(drawn(cx, "extension-listing-install-review"));
    assert!(!drawn(cx, "extension-listing-page-ci-status"));
    // The list's Review button reopens this exact checked package. A new
    // download would now fail its catalog hash check.
    let url = format!("{}/releases/download/v1.0.0/ci-status-1.0.0.pwtile", IndexFixture::repository("ci-status"));
    f.http.put(&url, b"changed download".to_vec());
    click(cx, "extension-browse-install-ci-status");
    assert!(view.read_with(cx, |v, _| v.add_file_state().is_some_and(|(busy, note, id)| !busy && note.is_none() && id.as_deref() == Some("ci-status"))));
    assert!(drawn(cx, "extension-listing-install-review"));
    assert!(!root.join("extensions/ci-status").exists());
    // The confirmation footer is reached by scrolling the review itself,
    // without passing screenshots, README or other listing sections.
    view.update(cx, |v, _| v.scroll_to_end());
    frame(cx);
    // Cancelling restores the listing and leaves nothing installed.
    click(cx, "extension-add-file-cancel");
    assert!(view.read_with(cx, |v, _| v.add_file_state().is_none()));
    assert!(drawn(cx, "extension-listing-page-ci-status"));
    assert!(!drawn(cx, "extension-listing-install-review"));
    assert!(!root.join("extensions/ci-status").exists());
}

#[gpui::test]
fn the_extensions_surface_is_two_columns_when_wide(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-surface");
    let root = t.path().join("data");
    installed(&root.join("extensions"), None);
    init(&root, cx);
    // The surface shows Extensions whatever page Settings shows.
    cx.update(|cx| crate::settings::data::set_page(cx, Page::General));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::extensions_surface(cx));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(900.)));
    until(cx, "the wide surface", |cx| cx.debug_bounds("extensions-list").is_some());
    assert!(drawn(cx, "extensions-surface") && !drawn(cx, "settings-nav"), "no page list");
    // The list beside the page, rows there; a row opens its page beside.
    assert!(drawn(cx, "extension-row-hello") && !drawn(cx, "extensions-layout"));
    click(cx, "extension-row-hello");
    assert_eq!(state(&view, cx).1.as_deref(), Some("hello"));
    assert!(drawn(cx, "extension-row-c4"), "the list stays");
    assert!(!drawn(cx, "extension-detail-permissions"), "details start collapsed");
    click(cx, "extension-about-hello");
    assert!(drawn(cx, "extension-detail-permissions"));

    // Narrow: one column, the page alone as in Settings.
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(900.)));
    until(cx, "one column", |cx| cx.debug_bounds("extensions-list").is_none());
    assert!(drawn(cx, "extension-detail-back"));
    click(cx, "extension-detail-back");
    assert!(drawn(cx, "extensions-tabs"));
}

#[gpui::test]
fn the_dialogs_page_is_compact(cx: &mut TestAppContext) {
    let t = TempDir::new("ext-page-compact");
    let root = t.path().join("data");
    installed(&root.join("extensions"), None);
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut v = SettingsView::new(true, cx);
        v.set_compact_extensions(true, cx);
        v
    });
    open_settings(&view, cx);
    assert!(drawn(cx, "extensions-compact") && drawn(cx, "extensions-open-surface"));
    assert!(!drawn(cx, "extensions-tabs"), "Browse is in the Extensions tile");
    assert!(drawn(cx, "extension-row-c4") && !drawn(cx, "extension-details-c4"), "rows, not cards");
    // The search still narrows it.
    view.update_in(cx, |v, w, cx| v.search_extensions("diagrams", w, cx));
    assert_eq!(ids(&view, cx), ["c4"]);
    // A row's page is the tile's: this page stays the list.
    click(cx, "extension-row-c4");
    assert_eq!(state(&view, cx).1, None);
    assert!(drawn(cx, "extensions-compact"));
}

#[test]
fn the_dialog_is_sized_to_the_window() {
    use super::super::view::{fit_size, MIN_HEIGHT, MIN_WIDTH};
    assert_eq!(fit_size((100., 100.), (2000., 1400.)), (MIN_WIDTH, MIN_HEIGHT));
    assert_eq!(fit_size((5000., 5000.), (2000., 1400.)), (1952., 1352.));
    assert_eq!(fit_size((1000., 700.), (2000., 1400.)), (1000., 700.));
    // A window smaller than the smallest dialog: the smallest.
    assert_eq!(fit_size((1000., 700.), (600., 400.)), (MIN_WIDTH, MIN_HEIGHT));
}

#[gpui::test]
fn installed_extension_starts_with_enable_and_open_then_optional_controls(cx: &mut TestAppContext) {
    let temp = TempDir::new("extension-onboarding");
    let root = temp.path().join("data");
    installed(&root.join("extensions"), None);
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    click(cx, "extension-details-hello");
    assert!(drawn(cx, "extension-enable-hello"));
    assert!(!drawn(cx, "extension-readme"));
    click(cx, "extension-about-hello");
    assert!(drawn(cx, "extension-readme"));
    click(cx, "extension-about-hello");
    assert!(!drawn(cx, "extension-readme"));
    assert!(!drawn(cx, "extension-setup-hello"), "disabled extensions do not show a loading setup frame");
    assert!(!drawn(cx, "extension-open-hello-main"));
    click(cx, "extension-enable-hello");
    assert!(drawn(cx, "extension-permissions-on-hello"), "Enable still requires the host permission review");
    assert!(!cx.update(|_, cx| crate::ui_state::get(cx).extension_on("hello")));
    click(cx, "extension-permissions-on-hello");
    assert!(drawn(cx, "extension-open-hello-main"));
    assert!(drawn(cx, "extension-manage-hello"));
    assert!(!drawn(cx, "extension-agents-hello"));
    let prefs = cx.update(|_, cx| serde_json::to_value(crate::ui_state::get(cx).extension("hello")).unwrap());
    click(cx, "extension-manage-hello");
    assert!(drawn(cx, "extension-agents-hello"));
    click(cx, "extension-manage-hello");
    assert!(!drawn(cx, "extension-agents-hello"));
    assert!(drawn(cx, "extension-open-hello-main"));
    assert_eq!(prefs, cx.update(|_, cx| serde_json::to_value(crate::ui_state::get(cx).extension("hello")).unwrap()), "opening management changes no permission or agent preference");
    for width in [640., 900., 1280.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(900.)));
        frame(cx);
        let card = cx.debug_bounds("extension-card-hello").unwrap();
        for key in ["extension-open-hello-main", "extension-open-hello-second", "extension-open-hello-gallery"] {
            let button = cx.debug_bounds(key).unwrap();
            assert!(button.left() >= card.left() && button.right() <= card.right(), "{key} stays inside the card at {width}px: {button:?} {card:?}");
        }
    }
}

#[gpui::test]
fn unanswered_extension_permissions_stay_visible_without_opening_management(cx: &mut TestAppContext) {
    let temp = TempDir::new("extension-pending-permission");
    let root = temp.path().join("data");
    installed(&root.join("extensions"), None);
    let file = root.join("extensions/hello/extension.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["permissions"]["notify"] = serde_json::json!({"reason":"Notify when the example finishes"});
    std::fs::write(file, serde_json::to_vec(&manifest).unwrap()).unwrap();
    init(&root, cx);
    cx.update(|cx| crate::ui_state::update(cx, |u| *u = u.clone().set_extension("hello", true)));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    click(cx, "extension-details-hello");
    assert!(drawn(cx, "extension-permissions"), "unanswered access is not hidden as optional settings");
    assert!(drawn(cx, "extension-permission-allow-hello-notify"));
    assert!(!drawn(cx, "extension-agents-hello"));
    assert!(drawn(cx, "extension-open-hello-main"));
}

#[gpui::test]
fn requested_permission_is_focused_but_only_operator_changes_the_grant(cx:&mut TestAppContext){
    let temp=TempDir::new("permission-focus");let root=temp.path().join("data");installed(&root.join("extensions"),None);
    let file=root.join("extensions/hello/extension.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["permissions"]["programs"]=serde_json::json!({"reason":"Run a local fixture server","commands":[{"command":"fixture-never-run","args":["--version"]}]});
    std::fs::write(file,serde_json::to_vec(&manifest).unwrap()).unwrap();init(&root,cx);
    let (view,cx)=cx.add_window_view(|_,cx|SettingsView::new(true,cx));open_settings(&view,cx);click(cx,"extension-details-hello");click(cx,"extension-enable-hello");click(cx,"extension-permissions-on-hello");
    let before=cx.update(|_,cx|crate::ui_state::get(cx).extension("hello").grants);
    view.update(cx,|v,cx|v.open_extension_permission("hello","undeclared",cx));frame(cx);assert!(!drawn(cx,"extension-permission-review"));
    view.update(cx,|v,cx|v.open_extension_permission("hello","programs",cx));frame(cx);assert!(drawn(cx,"extension-permission-review"));
    assert_eq!(before,cx.update(|_,cx|crate::ui_state::get(cx).extension("hello").grants));
    click(cx,"extension-permission-review-cancel-hello");assert!(!drawn(cx,"extension-permission-review"));
    assert_eq!(before,cx.update(|_,cx|crate::ui_state::get(cx).extension("hello").grants));
    view.update(cx,|v,cx|v.open_extension_permission("hello","programs",cx));frame(cx);click(cx,"extension-permission-review-allow-hello");
    assert!(cx.update(|_,cx|crate::ui_state::get(cx).extension("hello").grants["programs"].granted));
    view.update(cx,|v,cx|v.open_extension_permission("hello","programs",cx));frame(cx);click(cx,"extension-permission-review-refuse-hello");
    assert!(!cx.update(|_,cx|crate::ui_state::get(cx).extension("hello").grants["programs"].granted));
}

#[gpui::test]
fn restart_policy_stays_in_management_during_initial_setup(cx:&mut TestAppContext){
    let temp=TempDir::new("restart-policy-placement");let root=temp.path().join("data");installed(&root.join("extensions"),None);
    let file=root.join("extensions/hello/extension.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["permissions"]["agents.env"]=serde_json::json!({"reason":"Connect newly started fixture agents","names":["FIXTURE_URL"]});
    std::fs::write(file,serde_json::to_vec(&manifest).unwrap()).unwrap();init(&root,cx);
    let (view,cx)=cx.add_window_view(|_,cx|SettingsView::new(true,cx));open_settings(&view,cx);click(cx,"extension-details-hello");click(cx,"extension-enable-hello");click(cx,"extension-permissions-on-hello");
    assert!(!drawn(cx,"extension-restart-hello-default"));click(cx,"extension-manage-hello");assert!(drawn(cx,"extension-restart-hello-default"));
    click(cx,"extension-manage-hello");assert!(!drawn(cx,"extension-restart-hello-default"));
}

#[gpui::test]
fn connection_setup_is_primary_until_the_author_reports_ready(cx:&mut TestAppContext){
    use pitwall_core::extensions::protocol::ConnState;
    let temp=TempDir::new("connection-setup-primary");let root=temp.path().join("data");installed(&root.join("extensions"),None);
    let file=root.join("extensions/hello/extension.json");let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["contributes"]["status"]=serde_json::json!(true);manifest["contributes"]["setup"]=serde_json::json!({"view":"setup"});std::fs::write(file,serde_json::to_vec(&manifest).unwrap()).unwrap();
    init(&root,cx);let(view,cx)=cx.add_window_view(|_,cx|SettingsView::new(true,cx));open_settings(&view,cx);click(cx,"extension-details-hello");click(cx,"extension-enable-hello");click(cx,"extension-permissions-on-hello");
    cx.update(|_,cx|crate::extensions::hub::hub(cx).update(cx,|h,cx|{h.reconcile(cx);h.tile_reported("hello",ConnState::SignedOut,"Add the server key".into(),cx);}));frame(cx);
    assert!(drawn(cx,"extension-setup-hello"));assert!(!drawn(cx,"extension-open-hello-main"),"author Setup owns the signed-out next step");
    cx.update(|_,cx|crate::extensions::hub::hub(cx).update(cx,|h,cx|h.tile_reported("hello",ConnState::Ready,"Connected".into(),cx)));frame(cx);
    assert!(drawn(cx,"extension-open-hello-main"),"connected extensions retain their direct Open action");
}

#[gpui::test]
fn an_error_in_custom_setup_has_a_native_retry_that_resets_the_component_without_new_grants(cx: &mut TestAppContext) {
    use gpui::AppContext as _;
    use pitwall_core::extensions::protocol::ConnState;
    let temp = TempDir::new("custom-setup-native-retry");
    let root = temp.path().join("data");
    installed(&root.join("extensions"), None);
    let file = root.join("extensions/hello/extension.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["contributes"]["status"] = serde_json::json!(true);
    manifest["permissions"]["files.write"] = serde_json::json!({"reason": "Save fixture output"});
    std::fs::write(file, serde_json::to_vec(&manifest).unwrap()).unwrap();
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::extensions_surface(cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.show_extension_detail(Some("hello"), cx));
    click(cx, "extension-enable-hello");
    click(cx, "extension-permissions-on-hello");
    let tiles = cx.update(|_, cx| crate::tiles::tiles(cx));
    until(cx, "running custom Setup", |cx| tiles.read_with(cx, |t, _| t.get("hello").is_some_and(|run| run.state == crate::tiles::State::Running)));
    for state in [ConnState::Connecting, ConnState::Ready, ConnState::SignedOut] {
        cx.update(|_, cx| crate::extensions::hub::hub(cx).update(cx, |hub, cx| { hub.reconcile(cx); hub.tile_reported("hello", state, "Fixture status".into(), cx); }));
        assert!(!drawn(cx, "extension-restart-hello"), "native recovery is only for a running component's connection error");
    }
    let before = tiles.read_with(cx, |t, _| t.generation("hello")).unwrap();
    let grants = cx.update(|_, cx| crate::ui_state::get(cx).extension("hello").grants);
    assert!(!grants.get("files.write").is_some_and(|grant| grant.granted));
    cx.update(|_, cx| crate::extensions::hub::hub(cx).update(cx, |hub, cx| hub.tile_reported("hello", ConnState::Error, "Fixture secure-store error".into(), cx)));
    assert!(drawn(cx, "extension-restart-hello"));
    assert!(!drawn(cx, "extension-open-hello-main"), "the author Setup keeps the primary next step");
    click(cx, "extension-restart-hello");
    until(cx, "new component generation", |cx| tiles.read_with(cx, |t, _| t.generation("hello").is_some_and(|generation| generation > before) && t.get("hello").is_some_and(|run| run.state == crate::tiles::State::Running)));
    assert_eq!(grants, cx.update(|_, cx| crate::ui_state::get(cx).extension("hello").grants));
    assert!(!drawn(cx, "extension-restart-hello"), "a restart clears the previous error rather than leaving another retry action");
    let main = cx.update(|_, cx| cx.new(|cx| crate::tiles::TileView::new("hello", "main", cx)));
    until(cx, "fixture main frame", |cx| main.read_with(cx, |tile, _| tile.texts().iter().any(|text| text.contains("Clicked 0 times"))));
    main.read_with(cx, |tile, cx| tile.click("test/panic", pitwall_tile_host::ui::MouseButton::Left, pitwall_tile_host::ui::Modifiers::empty(), 1, pitwall_tile_host::ui::Point { x: 0., y: 0. }, cx));
    until(cx, "existing stopped Setup recovery", |cx| cx.debug_bounds("extension-setup-restart-hello").is_some());
    cx.update(|_, cx| crate::extensions::hub::hub(cx).update(cx, |hub, cx| hub.tile_reported("hello", ConnState::Error, "Late fixture error".into(), cx)));
    assert!(!drawn(cx, "extension-restart-hello"), "stopped Setup keeps its existing Restart without a duplicate Try again");
}

#[gpui::test]
fn catalog_refresh_replaces_an_obsolete_review_and_installs_the_new_release(cx: &mut TestAppContext) {
    let temp = TempDir::new("catalog-new-review");
    let root = temp.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "initial catalog", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    click(cx, "extension-browse-install-ci-status");
    until(cx, "old package review", |cx| view.read_with(cx, |v, _| v.exts.add_file.as_ref().and_then(|a| a.prepared.as_ref()).is_some_and(|p| p.offer.manifest.version.as_deref() == Some("1.0.0"))));
    // An unchanged refresh preserves the exact review and its trust choices.
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "unchanged refresh", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    assert!(drawn(cx, "extension-listing-install-review"));
    f.review("ci-status", "1.1.0");
    publish(&f, &recent());
    cx.update(|_, cx| index::set_setup(Some(setup_of(&f)), cx));
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "new catalog", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    assert!(view.read_with(cx, |v, _| v.add_file_state().is_none()), "old approval must be discarded");
    assert!(!drawn(cx, "extension-add-file-install"));
    assert!(drawn(cx, "extension-listing-page-ci-status"));
    assert!(!root.join("extensions/ci-status").exists());
    click(cx, "extension-browse-install-ci-status");
    until(cx, "new package review", |cx| view.read_with(cx, |v, _| v.exts.add_file.as_ref().and_then(|a| a.prepared.as_ref()).is_some_and(|p| p.offer.manifest.version.as_deref() == Some("1.1.0"))));
    assert!(!root.join("extensions/ci-status").exists(), "the new release still needs confirmation");
    click(cx, "extension-add-file-install");
    until(cx, "confirmed new release", |cx| view.read_with(cx, |v, _| v.add_file_state().is_none()));
    assert_eq!(pitwall_core::extensions::install::local(&root.join("extensions/ci-status")).version.as_deref(), Some("1.1.0"));
}

#[gpui::test]
fn catalog_refresh_withdraws_a_blocked_review(cx: &mut TestAppContext) {
    let temp = TempDir::new("catalog-blocked-review");
    let root = temp.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let f = fixture_index();
    cx.update(|cx| index::set_setup(Some(setup_of(&f)), cx));
    let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
    open_settings(&view, cx);
    view.update(cx, |v, cx| v.set_extensions_tab(Tab::Browse, cx));
    until(cx, "catalog", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    click(cx, "extension-browse-install-ci-status");
    until(cx, "prepared review", |cx| view.read_with(cx, |v, _| v.exts.add_file.as_ref().is_some_and(|a| a.prepared.is_some())));
    f.block(pitwall_core::extensions::index::Block { id: "ci-status".into(), versions: vec!["1.0.0".into()], sha256: vec![], reason: "withdrawn for tests".into(), date: "2026-12-03".into() });
    publish(&f, &recent());
    cx.update(|_, cx| index::set_setup(Some(setup_of(&f)), cx));
    view.update(cx, |v, cx| v.load_index(true, cx));
    until(cx, "updated block list", |cx| view.update(cx, |v, cx| v.browse_state_now(cx).0 == "ready"));
    assert!(view.read_with(cx, |v, _| v.add_file_state().is_none()));
    assert!(!drawn(cx, "extension-add-file-install"));
    assert!(!root.join("extensions/ci-status").exists());
}

#[gpui::test]
fn folder_actions_fit_a_narrow_extensions_tile(cx: &mut TestAppContext) {
    let temp = TempDir::new("extension-folder-actions-wrap");
    let root = temp.path().join("data");
    std::fs::create_dir_all(root.join("extensions")).unwrap();
    init(&root, cx);
    let (_view, cx) = cx.add_window_view(|_, cx| SettingsView::extensions_surface(cx));
    for width in [360., 640.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(900.)));
        frame(cx);
        let actions = cx.debug_bounds("extension-folder-actions").expect("folder actions");
        assert!(actions.right() <= gpui::px(width), "toolbar overflows at {width}: {actions:?}");
        for name in ["extensions-open-folder", "extensions-rescan"] {
            let button = cx.debug_bounds(name).expect(name);
            assert!(button.left() >= actions.left() && button.right() <= actions.right(), "{name} overflows at {width}: {button:?}, {actions:?}");
        }
    }
}

#[gpui::test]
fn a_narrow_extension_detail_prioritizes_setup_and_keeps_global_actions_on_the_list(cx: &mut TestAppContext) {
    let temp = TempDir::new("extension-detail-focus");
    let root = temp.path().join("data");
    installed(&root.join("extensions"), None);
    init(&root, cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = SettingsView::extensions_surface(cx);
        view.show_extension_detail(Some("hello"), cx);
        view
    });
    cx.simulate_resize(gpui::size(gpui::px(360.), gpui::px(720.)));
    frame(cx);
    for global in ["extension-folder-actions", "extensions-open-folder", "extensions-rescan", "extensions-restart-ask"] {
        assert!(!drawn(cx, global), "{global} belongs on the list, not before the selected extension's setup");
    }
    assert!(view.read_with(cx, |v, _| v.exts.watching), "opening a detail directly must still subscribe to live status/approval/update changes");
    let back = cx.debug_bounds("extension-detail-back").expect("Back to Installed");
    let card = cx.debug_bounds("extension-card-hello").expect("selected extension card");
    assert!(back.top() < gpui::px(100.) && card.top() < gpui::px(150.), "detail starts below unnecessary chrome: {back:?}, {card:?}");
    assert!(drawn(cx, "extension-enable-hello"));
    let enable = cx.debug_bounds("extension-enable-hello").expect("Enable action");
    assert!(enable.bottom() < gpui::px(400.), "setup's next action should be visible immediately: {enable:?}");
    click(cx, "extension-enable-hello");
    assert!(drawn(cx, "extension-permissions-on-hello"), "turning it on still requires the existing permission review");
    assert!(!cx.update(|_, cx| crate::ui_state::get(cx).extension_on("hello")), "opening the review grants nothing");
    click(cx, "extension-detail-back");
    for global in ["extension-folder-actions", "extensions-open-folder", "extensions-rescan", "extensions-restart-ask"] {
        assert!(drawn(cx, global), "{global} remains available after returning to the list");
    }
}
