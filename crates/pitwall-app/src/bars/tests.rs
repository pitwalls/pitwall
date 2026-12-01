use super::*;
use gpui::{Context, Render, Window, TestAppContext, Modifiers};
#[cfg(target_os = "macos")]
use gpui::AppContext;
fn usage() -> Item { Item::Usage { provider: "claude".into(), account: None } }
struct Editor;
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<crate::theme::Theme>().clone();
        let choices = if crate::accounts::model(cx).read(cx).list.profiles.is_empty() { vec![usage(), Item::Usage {provider:"codex".into(), account:None}] } else { usage_choices(cx) };
        div().size_full().bg(t.bg).text_color(t.text).font_family(crate::kit::UI_FONT).text_size(px(13.)).p(px(16.)).child(editor_with_choices(&t, choices, cx))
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
    let Ok(out) = std::env::var("PITWALL_BAR_SHOTS") else { return };
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    for width in [480., 700., 1100., 1440.] {
        for (name, light) in [("dark", false), ("light", true)] {
            let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
            let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
            cx.allow_parking();
            cx.update(|cx| {
                profile_fixture(cx);
                profile_toolbar_fixture(cx);
                cx.set_global(if light { crate::theme::Theme::light() } else { crate::theme::Theme::dark() });
                crate::accounts::model(cx).update(cx, |m, _| {
                    m.list.profiles[0].name = "Company".into();
                    m.list.profiles[1].name = "My".into();
                });
                set(cx, Item::ProfileUsage {profile:Some("work".into())}, Place::Bottom);
                set(cx, Item::ProfileUsage {profile:Some("personal".into())}, Place::Bottom);
            });
            let win = cx.open_window(size(px(width), px(800.)), |window, cx| {
                let agents = cx.new(|_| crate::agents::AgentStore::new(vec![crate::agents::tests::agent("worker", "/work/example", "working", 1, true)]));
                cx.new(|cx| crate::main_screen::MainScreen::new(agents, window, cx))
            }).unwrap();
            for _ in 0..8 { cx.run_until_parked(); cx.update_window(win.into(), |_, w, _| w.refresh()).unwrap(); }
            cx.run_until_parked();
            let img = cx.capture_screenshot(win.into()).unwrap();
            img.save(out.join(format!("bars-{width}-{name}.png"))).unwrap();
            let scale = img.width() as f32 / width;
            let top = (44. * scale).round() as u32;
            let footer = (28. * scale).round() as u32;
            image::imageops::crop_imm(&img, 0, 0, img.width(), top).to_image().save(out.join(format!("bars-top-{width}-{name}.png"))).unwrap();
            image::imageops::crop_imm(&img, 0, img.height()-footer, img.width(), footer).to_image().save(out.join(format!("bars-bottom-{width}-{name}.png"))).unwrap();
        }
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
        profile_fixture(cx);
        set(cx, Item::ProfileUsage {profile:Some("work".into())}, Place::Bottom);
        set(cx, Item::ProfileUsage {profile:Some("personal".into())}, Place::Top);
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

fn profile_fixture(cx: &mut gpui::App) {
    use pitwall_core::{accounts::{Account, Profile}, usage::{Limit, Usage}};
    crate::kit::init(cx);
    crate::ui_state::init(None, cx);
    crate::main_screen::init(cx);
    cx.set_global(crate::theme::Theme::dark());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    crate::accounts::model(cx).update(cx, |m, _| {
        m.list.accounts = vec![Account { id:"work-claude".into(), kind:"claude".into(), name:"Work login".into(), dir:"/fixture/work".into(), ..Default::default() }];
        m.list.profiles = vec![
            Profile {id:"work".into(), name:"Work profile with a long name".into(), picks:[("claude".into(), "work-claude".into())].into(), ..Default::default()},
            Profile {id:"personal".into(), name:"Personal profile with a long name".into(), ..Default::default()},
        ];
        let observed = |a, b| Usage { limits:vec![Limit{used_percent:a,window_minutes:300,resets_at:Some(now+7200000)},Limit{used_percent:b,window_minutes:10080,resets_at:Some(now+172800000)}], limits_at:Some(now), ..Default::default() };
        m.fixture_account_usage("claude",Some("work-claude"),observed(42.,81.));
        let mut token_only = Usage::default(); token_only.last_24h.input=12345;
        m.fixture_account_usage("claude",None,token_only);
        let mut stale = observed(22.,63.); stale.limits_at=Some(now-7200000);
        m.fixture_account_usage("codex",None,stale);
    });
}

fn profile_toolbar_fixture(cx: &mut gpui::App) {
    let manifest = pitwall_core::extensions::parse(r#"{"v":2,"id":"diagram-tool","name":"Diagrams","contributes":{"toolbar":{"icon":"grid","tooltip":"Open diagrams","action":{"kind":"tile","tile":"main"},"visibleByDefault":true},"tiles":[{"id":"main","title":"Diagrams","wasm":"tile.wasm"}]}}"#).unwrap();
    cx.set_global(crate::extensions::Installed {found:std::rc::Rc::new(vec![pitwall_core::extensions::Found {folder:"diagram-tool".into(),manifest:Ok(manifest)}]),..Default::default()});
    crate::ui_state::update(cx, |s| *s = s.clone().with_extension("diagram-tool", |e| e.enabled = true));
}

#[test]
fn profile_meters_keep_real_windows_stale_values_and_neutral_fallbacks() {
    use pitwall_core::usage::{Limit, Usage};
    use super::usage::{meters, selected_account};
    let mut usage = Usage::default(); usage.last_24h.input = 12345;
    let fallback = meters(Some(&usage),false,5000000);
    assert_eq!((fallback[0].value.as_str(),fallback[0].window.as_str(),fallback[0].percent),("12k","24h tok",None));
    usage.limits = vec![Limit{used_percent:42.,window_minutes:300,resets_at:Some(4999999)},Limit{used_percent:81.,window_minutes:10080,resets_at:None},Limit{used_percent:f64::NAN,window_minutes:300,resets_at:None}];
    usage.limits_at=Some(4999000);
    let real=meters(Some(&usage),false,5000000);
    assert_eq!(real.len(),2);
    assert_eq!(real.iter().map(|m|m.value.as_str()).collect::<Vec<_>>(),["—","81%"]);
    assert_eq!(real[0].percent,None,"a reset window waits for telemetry rather than replaying the old fill");
    assert!(real[0].stale,"an expired observation stays marked until new telemetry arrives");
    assert!(!real[1].stale);
    usage.limits_at=Some(1);
    assert!(meters(Some(&usage),false,5000000).iter().all(|m|m.stale));
    usage.limits[0].used_percent = -3.; usage.limits[1].used_percent=f64::INFINITY;
    assert!(meters(Some(&usage),false,5000000).iter().all(|m|m.percent.is_none()),"invalid observations cannot become a made-up zero-percent meter");
    assert_eq!(meters(None,false,0)[0].value,"—");
    let mut accounts=pitwall_core::accounts::Accounts::default();
    accounts.profiles.push(pitwall_core::accounts::Profile{id:"work".into(),name:"Work".into(),..Default::default()});
    assert_eq!(selected_account(&accounts,Some("work"),"codex"),None);
    accounts.profiles[0].picks.insert("codex".into(),"removed".into());
    assert_eq!(selected_account(&accounts,Some("work"),"codex"),None,"invalid picks resolve to Default");
}

#[gpui::test]
fn profile_choices_shared_sources_and_editor_preserve_legacy_placements(cx:&mut TestAppContext) {
    cx.update(|cx| {
        profile_fixture(cx);
        let model=crate::accounts::model(cx);
        assert_eq!(super::usage::source_profiles(model.read(cx),"codex",None).len(),2,"omitted Codex picks share the same default account limit");
        assert_eq!(super::usage::legacy_group(model.read(cx),"claude",Some("work-claude")),"Work profile with a long name");
        assert!(matches!(usage_choices(cx)[0],Item::ProfileUsage{..}));
        set(cx,Item::Usage{provider:"codex".into(),account:None},Place::Hidden);
    });
    let (_,cx)=cx.add_window_view(|_,_|Editor);
    cx.run_until_parked();
    let add=cx.debug_bounds("bar-add-0").unwrap();
    cx.simulate_click(add.center(),Modifiers::none());cx.run_until_parked();
    cx.update(|_,cx| {
        let entries=crate::ui_state::get(cx).bars;
        assert_eq!(entries.place(&Item::ProfileUsage{profile:Some("work".into())},Place::Hidden),Place::Bottom);
        assert_eq!(entries.place(&Item::Usage{provider:"codex".into(),account:None},Place::Top),Place::Hidden);
        let roundtrip:Layout=serde_json::from_value(serde_json::to_value(&entries).unwrap()).unwrap();
        assert_eq!(roundtrip,entries);
    });
}

#[gpui::test]
fn profile_widgets_fit_real_top_and_bottom_bars_and_open_details(cx:&mut TestAppContext) {
    cx.update(|cx| {
        profile_fixture(cx);
        profile_toolbar_fixture(cx);
        set(cx,Item::ProfileUsage{profile:Some("work".into())},Place::Top);
        set(cx,Item::ProfileUsage{profile:Some("personal".into())},Place::Top);
        set(cx,Item::ProfileUsage{profile:None},Place::Bottom);
        set(cx,Item::Usage{provider:"claude".into(),account:Some("work-claude".into())},Place::Bottom);
    });
    let (_,cx)=cx.add_window_view(|window,cx| {
        let store=cx.new(|_|crate::agents::AgentStore::new(vec![crate::agents::tests::agent("worker","/work/example","working",1,true)]));
        crate::main_screen::MainScreen::new(store,window,cx)
    });
    for width in [1440.,480.,700.,1100.,1440.] {
        cx.simulate_resize(gpui::size(px(width),px(800.)));
        for _ in 0..6 {cx.run_until_parked();}
        let top=cx.debug_bounds("usage-topbar").unwrap(); let bottom=cx.debug_bounds("usage-bottom-bar").unwrap();
        assert_eq!(top.size.height,px(44.));assert_eq!(bottom.size.height,px(28.));
        for (selector,bar) in [("bar-usage-profile-work",top),("bar-usage-profile-personal",top),("bar-usage-profile-default",bottom),("bar-usage-claude-work-claude",bottom),("tb-settings",top),("customize-bars",bottom)] {
            let bounds=cx.debug_bounds(selector).unwrap_or_else(||panic!("missing {selector} at {width}"));
            assert!(bounds.left()>=bar.left()-px(1.) && bounds.right()<=bar.right()+px(1.),"{selector} outside {width}px bar: {bounds:?}, bar {bar:?}");
            assert!(bounds.top()>=bar.top()-px(1.) && bounds.bottom()<=bar.bottom()+px(1.),"{selector} breaks fixed bar height");
        }
        assert!(cx.debug_bounds("usage-tabs").unwrap().size.width>px(10.),"space tabs remain reachable at {width}");
        let search = cx.debug_bounds("bar-item-Search").unwrap();
        if width < 1100. {
            // This bound is independent of shortcut text. Ctrl+Shift+K is
            // considerably wider than ⌘K and used to push Linux's usage
            // items beyond the right edge despite the compact breakpoint.
            assert!(search.size.width <= px(32.),"compact Search must reserve only its icon at {width}: {search:?}");
        } else {
            assert!(search.size.width > px(32.),"wide Search keeps its label and shortcut hint");
        }
        let selectors = ["usage-tabs","bar-item-Search","bar-item-Counts",r#"bar-item-Extension { id: "diagram-tool" }"#,"bar-item-Engineer","bar-item-Review","bar-item-Wall","bar-item-Settings","bar-usage-profile-work","bar-usage-profile-personal"];
        let bounds: Vec<_> = selectors.iter().map(|selector| cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector} at {width}"))).collect();
        for (i, pair) in bounds.windows(2).enumerate() {
            assert!(pair[0].right() <= pair[1].left()+px(1.),"{} overlaps {} at {width}: {:?}",selectors[i],selectors[i+1],pair);
        }
    }
    let usage=cx.debug_bounds("bar-usage-profile-work").unwrap();
    cx.simulate_click(usage.center(),Modifiers::none());cx.run_until_parked();
    cx.update(|_,cx|assert_eq!(crate::settings::data::page(cx),pitwall_proto::settings::Page::Accounts));
}

#[gpui::test]
fn short_profile_titles_and_widgets_have_content_sized_spacing_after_resize(cx: &mut TestAppContext) {
    cx.update(|cx| {
        profile_fixture(cx);
        profile_toolbar_fixture(cx);
        crate::accounts::model(cx).update(cx, |model, _| {
            model.list.profiles[0].name = "Company".into();
            model.list.profiles[1].name = "My".into();
        });
        set(cx, Item::ProfileUsage { profile: Some("work".into()) }, Place::Bottom);
        set(cx, Item::ProfileUsage { profile: Some("personal".into()) }, Place::Bottom);
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let store = cx.new(|_| crate::agents::AgentStore::new(vec![crate::agents::tests::agent("worker", "/work/example", "working", 1, true)]));
        crate::main_screen::MainScreen::new(store, window, cx)
    });
    for windows in [1, 2] {
        cx.update(|_, cx| crate::accounts::model(cx).update(cx, |model, cx| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
            let mut usage = pitwall_core::usage::Usage { limits_at: Some(now), ..Default::default() };
            usage.limits.push(pitwall_core::usage::Limit { used_percent: 31., window_minutes: 300, resets_at: Some(now + 3_600_000) });
            if windows == 2 { usage.limits.push(pitwall_core::usage::Limit { used_percent: 64., window_minutes: 10080, resets_at: None }); }
            model.fixture_account_usage("codex", None, usage);
            cx.notify();
        }));
        for width in [1440., 480., 700., 1440.] {
            cx.simulate_resize(gpui::size(px(width), px(800.)));
            for _ in 0..8 { cx.run_until_parked(); }
            let company = cx.debug_bounds("bar-usage-profile-work").unwrap();
            let mine = cx.debug_bounds("bar-usage-profile-personal").unwrap();
            let bar = cx.debug_bounds("usage-bottom-bar").unwrap();
            assert!(company.left() >= bar.left() && mine.right() <= bar.right(), "both bottom widgets stay in the bar at {width}");
            if width == 1440. {
                let title = cx.debug_bounds("bar-usage-title-profile-personal").unwrap();
                let logo = cx.debug_bounds("bar-logo-profile-personal-claude").unwrap();
                assert!((logo.left() - title.right() - px(5.)).abs() <= px(1.), "My's title must not stretch into a blank column: {title:?}, {logo:?}");
                assert!((mine.left() - company.right() - px(8.)).abs() <= px(1.), "adjacent profile widgets use the normal footer gap");
                let last = if windows == 2 { "bar-meter-profile-personal-codex-1" } else { "bar-meter-profile-personal-codex-0" };
                let last_meter = cx.debug_bounds(last).expect("resizing back up restores all full-mode windows");
                assert!(mine.right() - last_meter.right() <= px(4.), "no reserved empty width after the final meter: {mine:?}, {last_meter:?}");
                assert!(mine.size.width < px(230.), "short title and one/two windows determine preferred width, not a 300px reservation: {mine:?}");
            }
        }
    }
}
