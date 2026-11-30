//! Host-owned fields in the extension's actual Setup view, rendered by
//! GPUI's headless platform. No window is shown on the user's desktop.
#![cfg(target_os = "macos")]
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration,Instant};
use gpui::{AppContext,HeadlessAppContext};
use pitwall_core::testing::TempDir;
use crate::settings::view::SettingsView;

struct Shell(gpui::AnyView);
impl gpui::Render for Shell {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::prelude::*;
        let t=crate::theme::theme(cx);
        gpui::div().size_full().flex().flex_col().bg(t.bg).text_color(t.text).child(self.0.clone())
    }
}

#[test]
#[ignore]
fn setting_field_shots() {
    let Ok(out)=std::env::var("PITWALL_SETTING_SHOTS") else {return};
    let out=PathBuf::from(out);std::fs::create_dir_all(&out).unwrap();
    let t=TempDir::new("setting-field-shots");let root=t.path().join("data");
    super::setting_field_tests::put(&root);
    let text:Arc<dyn gpui::PlatformTextSystem>=Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx=HeadlessAppContext::with_platform(text,Arc::new(crate::kit::Assets),gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());crate::kit::init(cx);crate::ui_state::init(None,cx);
        crate::extensions::init(Some(root.clone()),cx);crate::extensions::catalog::set_bundle(None,cx);
        cx.set_global(super::DataDir(root.clone()));
        crate::accounts::model(cx).update(cx,|m,_|m.set_paths(pitwall_core::paths::Paths::new(root.clone())));
        crate::ui_state::update(cx,|u|*u=std::mem::take(u).set_extension("settings-test",true));
    });
    let view=std::rc::Rc::new(std::cell::RefCell::new(None));let hold=view.clone();
    let w=cx.open_window(gpui::size(gpui::px(1000.),gpui::px(920.)),move |_,cx| {
        let v=cx.new(SettingsView::extensions_surface);*hold.borrow_mut()=Some(v.clone());cx.new(|_|Shell(v.into()))
    }).unwrap();
    let settings=view.borrow().clone().unwrap();
    cx.update(|cx|settings.update(cx,|v,cx|v.show_extension_detail(Some("settings-test"),cx)));
    for (name,light) in [("dark",false),("light",true)] {
        cx.update(|cx|cx.set_global(if light{crate::theme::Theme::light()}else{crate::theme::Theme::dark()}));
        let end=Instant::now()+Duration::from_secs(60);
        loop {
            cx.run_until_parked();
            cx.update_window(w.into(),|_,window,cx|{window.refresh();window.draw(cx).clear(cx);}).unwrap();
            let drawn=cx.update(|cx|settings.read(cx).setup_view_shown().is_some_and(|(_,t)|t.read(cx).setting_editor("server-field").is_some()));
            if drawn {break;}
            assert!(Instant::now()<end,"Setup field did not render");std::thread::sleep(Duration::from_millis(10));
        }
        for _ in 0..3 {cx.run_until_parked();cx.update_window(w.into(),|_,window,cx|{window.refresh();window.draw(cx).clear(cx);}).unwrap();}
        cx.capture_screenshot(w.into()).expect("rendered").save(out.join(format!("setting-field-{name}.png"))).unwrap();
    }
}
