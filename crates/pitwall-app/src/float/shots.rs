//! Neutral headless captures of the actual floating control, without an engine.
#![cfg(target_os = "macos")]
use super::*;
use gpui::{AppContext, HeadlessAppContext};

#[test]
#[ignore]
fn attention_shots() {
    let Ok(out) = std::env::var("PITWALL_ATTENTION_SHOTS") else {return};
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::ui_state::update(cx, |s| s.reduce_motion = true);
        cx.set_global(InFront(false));
        let store = cx.new(|_| AgentStore::new(vec![]));
        init(&store, Arc::new(|_,_,_| Ok(())), Arc::new(|_,_| Ok(())), Arc::new(|_,_| {}), Arc::new(|_,_,_| {}), cx);
    });
    for (name, scenario, expanded) in [("collapsed", "two", false), ("approval", "one", true), ("question", "question", true)] {
        cx.update(|cx| {
            let demos = demo::scenario(scenario).unwrap();
            let f = cx.global_mut::<Float>();
            f.demo_screens = demos.iter().map(|(a,s)| (a.id.clone(), s.clone())).collect();
            f.demo = Some(demos.into_iter().map(|(a,_)| a).collect());
            f.expanded = expanded;
            f.current = None;
            f.anchor = Some(point(px(-20000.), px(2000.)));
            sync(cx);
        });
        cx.run_until_parked();
        let (w,h) = cx.update(|cx| cx.global::<Float>().size);
        let win = cx.open_window(size(px(w),px(h)), |w,cx| cx.new(|cx| Preview::new(w,cx))).unwrap();
        for (theme, light) in [("dark", false), ("light", true)] {
            cx.update(|cx| cx.set_global(if light {Theme::light()} else {Theme::dark()}));
            for _ in 0..4 {cx.run_until_parked(); cx.update_window(win.into(), |_, w, _| w.refresh()).unwrap(); std::thread::sleep(Duration::from_millis(50));}
            cx.run_until_parked();
            cx.capture_screenshot(win.into()).unwrap().save(out.join(format!("attention-{name}-{theme}.png"))).unwrap();
        }
        cx.update_window(win.into(), |_, w, _| w.remove_window()).unwrap();
    }
}
