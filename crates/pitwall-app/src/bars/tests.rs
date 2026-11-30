use super::*;
use gpui::{Context, Render, Window, TestAppContext, Modifiers};
#[cfg(target_os = "macos")]
use gpui::AppContext;
fn usage() -> Item { Item::Usage { provider: "claude".into(), account: None } }
struct Editor;
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<crate::theme::Theme>().clone();
        div().size_full().bg(t.bg).text_color(t.text).font_family(crate::kit::UI_FONT).text_size(px(13.)).p(px(16.)).child(editor_with_choices(&t, vec![usage(), Item::Usage {provider:"codex".into(), account:None}], cx))
    }
}
#[gpui::test]
fn bars_native_editor_adds_moves_hides_and_removes_usage(cx: &mut TestAppContext) {
    cx.update(|cx| {crate::kit::init(cx); crate::ui_state::init(None, cx);});
    let (_, cx) = cx.add_window_view(|_, _| Editor);
    let click = |cx: &mut gpui::VisualTestContext, id: &'static str| {
        cx.run_until_parked();
        let b = cx.debug_bounds(id).unwrap_or_else(|| panic!("missing {id}"));
        cx.simulate_click(b.center(), Modifiers::none());
        cx.run_until_parked();
    };
    click(cx, "bar-add-0");
    cx.update(|_, cx| assert_eq!(crate::ui_state::get(cx).bars.place(&usage(), Place::Hidden), Place::Bottom));
    // The seven built-ins precede this newly added item.
    click(cx, "bar-place-7-0");
    cx.update(|_, cx| assert_eq!(crate::ui_state::get(cx).bars.place(&usage(), Place::Hidden), Place::Top));
    click(cx, "bar-order-7-0");
    cx.update(|_, cx| assert_eq!(crate::ui_state::get(cx).bars.0[5].item, usage()));
    click(cx, "bar-place-5-2");
    cx.update(|_, cx| assert_eq!(crate::ui_state::get(cx).bars.place(&usage(), Place::Bottom), Place::Hidden));
    click(cx, "bar-remove-5");
    cx.update(|_, cx| assert!(!crate::ui_state::get(cx).bars.0.iter().any(|e| e.item == usage())));
}
#[test]
fn bars_layout_survives_save_reload_and_keeps_legacy_defaults() {
    use crate::main_screen::workspace::{load, save, UiState};
    let t = pitwall_core::testing::TempDir::new("bars-layout");
    std::fs::write(t.path().join("ui.json"), r#"{"v":1,"extensions":{"example":{"toolbar":false}}}"#).unwrap();
    let mut s = load(t.path());
    assert_eq!(s.bars, Layout::default());
    assert_eq!(s.bars.place(&Item::Search, Place::Top), Place::Top);
    assert_eq!(s.extension("example").toolbar, Some(false));
    s.bars.set(usage(), Place::Bottom);
    s.bars.set(Item::Review, Place::Hidden);
    save(t.path(), &s).unwrap();
    let reopened = load(t.path());
    assert_eq!(reopened.bars, s.bars);
    assert_eq!(reopened.extension("example").toolbar, Some(false));
    let corrupt: UiState = serde_json::from_str(r#"{"bars":"bad"}"#).unwrap();
    assert_eq!(corrupt.bars, Layout::default());
}
#[test]
fn bars_usage_preserves_actual_windows_and_never_infers_a_limit() {
    use pitwall_core::usage::{Usage, Limit};
    let mut u = Usage::default();
    u.last_5h.input = 123;
    let (text, _) = usage_text(Some(&u), false, 5_000_000);
    assert!(text.contains("123 tokens / 5h")); assert!(!text.contains('%'));
    u.limits.push(Limit {used_percent: 42., window_minutes: 300, resets_at: Some(5_120_000)});
    u.limits.push(Limit {used_percent: 80., window_minutes: 10080, resets_at: None});
    u.limits_at = Some(4_999_000);
    let (text, _) = usage_text(Some(&u), false, 5_000_000);
    assert!(text.contains("5h 42% used · resets in 2m")); assert!(text.contains("7d 80% used")); assert!(!text.contains("stale"));
    u.limits_at = Some(1);
    assert!(usage_text(Some(&u), false, 5_000_000).0.contains("stale"));
    assert_eq!(usage_text(None, true, 0).0, "Loading usage…");
    assert_eq!(usage_text(None, false, 0).0, "Usage unavailable");
}

/// Actual main-screen bars, rendered through GPUI's headless renderer with
/// synthetic account telemetry; no engine, account files or visible window.
#[cfg(target_os = "macos")]
#[test]
#[ignore]
fn bars_screenshots() {
    use std::sync::Arc;
    use gpui::{HeadlessAppContext, size};
    let Ok(out) = std::env::var("PITWALL_BAR_SHOTS") else {return};
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::main_screen::init(cx);
        set(cx, usage(), Place::Bottom);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let u = pitwall_core::usage::Usage {
            limits: vec![pitwall_core::usage::Limit {used_percent: 24., window_minutes: 300, resets_at: Some(now+7_200_000)}, pitwall_core::usage::Limit {used_percent: 62., window_minutes: 10080, resets_at: Some(now+172_800_000)}],
            limits_at: Some(now), ..Default::default()
        };
        crate::accounts::model(cx).update(cx, |m, _| m.fixture_usage("claude", u));
    });
    let win = cx.open_window(size(px(1440.), px(800.)), |window, cx| {
        let agents = cx.new(|_| crate::agents::AgentStore::new(vec![crate::agents::tests::agent("worker", "/work/example", "working", 1, true)]));
        cx.new(|cx| crate::main_screen::MainScreen::new(agents, window, cx))
    }).unwrap();
    for (name, light) in [("dark", false), ("light", true)] {
        cx.update(|cx| cx.set_global(if light {crate::theme::Theme::light()} else {crate::theme::Theme::dark()}));
        for _ in 0..5 {cx.run_until_parked(); cx.update_window(win.into(), |_, w, _| w.refresh()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(60));}
        cx.run_until_parked();
        cx.capture_screenshot(win.into()).unwrap().save(out.join(format!("bars-{name}.png"))).unwrap();
    }
}

#[gpui::test]
fn bars_preserve_extension_defaults_saved_hidden_and_new_placement(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::ui_state::init(None, cx);
        let manifest = pitwall_core::extensions::parse(r#"{"v":2,"id":"example","name":"Example","contributes":{"toolbar":{"icon":"grid","tooltip":"Open example","action":{"kind":"tile","tile":"main"},"visibleByDefault":true},"tiles":[{"id":"main","title":"Example","wasm":"tile.wasm"}]}}"#).unwrap();
        cx.set_global(crate::extensions::Installed {found: std::rc::Rc::new(vec![pitwall_core::extensions::Found {folder:"example".into(),manifest:Ok(manifest.clone())}]), ..Default::default()});
        let item = Item::Extension {id:"example".into()};
        assert_eq!(entries(cx).iter().find(|e| e.item == item).unwrap().place, Place::Top);
        crate::ui_state::update(cx, |s| *s = std::mem::take(s).with_extension("example", |e| e.toolbar = Some(false)));
        assert_eq!(entries(cx).iter().find(|e| e.item == item).unwrap().place, Place::Hidden);
        assert!(!crate::main_screen::toolbar_items::visible(&manifest, cx));
        set(cx, item.clone(), Place::Bottom);
        assert!(crate::main_screen::toolbar_items::visible(&manifest, cx));
        let mut update = manifest.clone(); update.contributes.toolbar.as_mut().unwrap().visible_by_default = false;
        cx.set_global(crate::extensions::Installed {found: std::rc::Rc::new(vec![pitwall_core::extensions::Found {folder:"example".into(),manifest:Ok(update)}]), ..Default::default()});
        assert_eq!(entries(cx).iter().find(|e| e.item == item).unwrap().place, Place::Bottom);
        set_extension_shown(cx, "example", false);
        assert!(!crate::main_screen::toolbar_items::visible(&manifest, cx));
        assert_eq!(crate::ui_state::get(cx).extension("example").toolbar, Some(false));
        set_extension_shown(cx, "example", true);
        assert!(crate::main_screen::toolbar_items::visible(&manifest, cx));
    });
}


/// The same native controls that Settings → Appearance embeds, on a
/// neutral account fixture with no engine or external account reads.
#[cfg(target_os = "macos")]
#[test]
#[ignore]
fn bars_editor_screenshots() {
    use std::sync::Arc;
    use gpui::{HeadlessAppContext, size};
    let Ok(out) = std::env::var("PITWALL_BAR_SHOTS") else {return};
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        set(cx, usage(), Place::Bottom);
    });
    let win = cx.open_window(size(px(900.), px(700.)), |_,cx| cx.new(|_| Editor)).unwrap();
    for (name, light) in [("dark", false), ("light", true)] {
        cx.update(|cx| cx.set_global(if light {crate::theme::Theme::light()} else {crate::theme::Theme::dark()}));
        for _ in 0..3 {cx.run_until_parked(); cx.update_window(win.into(), |_,w,_| w.refresh()).unwrap();}
        cx.run_until_parked();
        cx.capture_screenshot(win.into()).unwrap().save(out.join(format!("bars-editor-{name}.png"))).unwrap();
    }
}

#[test]
fn account_usage_placements_persist_without_crossing_isolated_profiles() {
    use crate::main_screen::workspace::{load, save};
    let first = pitwall_core::testing::TempDir::new("bars-profile-first");
    let second = pitwall_core::testing::TempDir::new("bars-profile-second");
    let work = Item::Usage { provider: "claude".into(), account: Some("fixture-work".into()) };
    let personal = Item::Usage { provider: "claude".into(), account: Some("fixture-personal".into()) };
    let mut original = load(first.path());
    original.bars.set(work.clone(), Place::Bottom);
    original.bars.set(personal.clone(), Place::Top);
    original.bars.set(Item::Review, Place::Hidden);
    original.bars.set(Item::Wall, Place::Bottom);
    save(first.path(), &original).unwrap();
    let reopened = load(first.path());
    assert_eq!(reopened.bars.place(&work, Place::Hidden), Place::Bottom);
    assert_eq!(reopened.bars.place(&personal, Place::Hidden), Place::Top);
    assert_eq!(reopened.bars.place(&Item::Review, Place::Top), Place::Hidden);
    assert_eq!(reopened.bars.place(&Item::Wall, Place::Top), Place::Bottom);
    let mut other = load(second.path());
    assert_eq!(other.bars.place(&work, Place::Hidden), Place::Hidden);
    other.bars.set(work, Place::Top);
    save(second.path(), &other).unwrap();
    assert_eq!(load(first.path()).bars, reopened.bars, "another data profile cannot overwrite these choices");
}

#[cfg(not(windows))]
#[gpui::test]
fn capture_opt_in_updates_the_engine_with_its_usage_widget_hidden(cx: &mut TestAppContext) {
    let h = pitwall_core::testing::Harness::new(vec![]);
    cx.update(|cx| {
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        cx.set_global(crate::main_screen::EngineHandle(h.engine.clone()));
        set(cx, usage(), Place::Hidden);
    });
    let (_, cx) = cx.add_window_view(|_, _| Editor);
    cx.run_until_parked();
    assert!(!h.engine.claude_plan_limits());
    for wanted in [true, false] {
        let control = cx.debug_bounds("bar-capture").expect("capture control is drawn");
        cx.simulate_click(control.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(h.engine.claude_plan_limits(), wanted);
        cx.update(|_, cx| {
            assert_eq!(crate::ui_state::get(cx).claude_plan_limits, wanted);
            assert_eq!(crate::ui_state::get(cx).bars.place(&usage(), Place::Top), Place::Hidden);
        });
    }
}
