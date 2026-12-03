//! Headless host-owned setting fields: edits never become component input
//! events, schema errors remain local, and a new URL updates live grants.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};
use pitwall_core::testing::TempDir;
use super::{TileView, setting_field};

fn fixture() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/settings") }

pub(super) fn put(root: &Path) {
    let to = root.join("extensions/settings-test");
    std::fs::create_dir_all(&to).unwrap();
    for f in ["extension.json","tile.wasm"] { std::fs::copy(fixture().join(f),to.join(f)).unwrap(); }
}

fn until(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut(&mut VisualTestContext)->bool) {
    let end=Instant::now()+Duration::from_secs(60);
    loop {
        cx.update(|w,_|w.refresh());cx.run_until_parked();
        if done(cx) { return; }
        assert!(Instant::now()<end,"setting field did not settle: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn editor(tile: &Entity<TileView>, path: &str, cx: &mut VisualTestContext) -> Entity<setting_field::SettingEditor> {
    tile.read_with(cx,|t,_|t.setting_editor(path)).unwrap()
}

#[gpui::test]
fn only_the_host_field_changes_a_grant_bearing_value(cx: &mut TestAppContext) {
    let t=TempDir::new("setting-field");let root=t.path().join("data");put(&root);
    super::tests::init(&root,cx);
    cx.update(|cx| {
        crate::accounts::model(cx).update(cx,|m,_|m.set_paths(pitwall_core::paths::Paths::new(root.clone())));
        crate::extensions::follow(cx);
    });
    cx.update(|cx|crate::ui_state::update(cx,|u|*u=std::mem::take(u).set_extension("settings-test",true)));
    let (tile,cx)=cx.add_window_view(|_,cx|TileView::new("settings-test","main",cx));
    cx.simulate_resize(gpui::size(gpui::px(700.),gpui::px(1000.)));
    until(cx,"initial host field",|cx|tile.read_with(cx,|t,_|t.setting_editor("server-field").is_some()));
    assert!(tile.read_with(cx,|t,_|t.field_of("server-field")).is_none(),"not an input owned by the component");
    for key in ["secret-as-setting","missing-field"] {
        assert!(editor(&tile,key,cx).read_with(cx,|e,_|e.input()).is_none(),"a bad schema key is an error, never an editable field");
    }
    cx.update(|_,cx|crate::ui_state::update(cx,|u|*u=std::mem::take(u).with_extension("settings-test",|e|{
        e.grants.insert("net".into(),pitwall_core::extensions::permissions::Decision::now(false));
    })));
    let edit=editor(&tile,"server-field",cx);
    let input=edit.read_with(cx,|e,_|e.input()).unwrap();
    let tile_focus=tile.read_with(cx,|t,cx|t.focus_handle(cx));
    cx.update(|window,cx|window.focus(&tile_focus,cx));
    cx.simulate_keystrokes("ctrl-j");
    until(cx,"component shortcut before field focus",|cx|tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Shortcuts: 1"));
    cx.update(|window,cx|window.focus(&input.read(cx).focus_handle(cx),cx));
    cx.simulate_keystrokes("ctrl-j");
    cx.run_until_parked();
    assert!(!tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Shortcuts: 2"),"the host editor owns its keys");
    input.update(cx,|i,cx|{i.replace_text("https://new.example.com",cx);cx.emit(crate::kit::InputEvent::Blur);});
    until(cx,"server saved",|cx|tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Server: https://new.example.com/"));
    assert_eq!(cx.update(|_,cx|crate::extensions::connections::settings_values("settings-test",cx).get("server").cloned()).as_deref(),Some("https://new.example.com/"));
    assert!(!cx.update(|_,cx|crate::ui_state::get(cx).extension("settings-test").grants["net"].granted),"editing the field keeps a refusal");
    let error=cx.update(|_,cx|setting_field::save("settings-test","server","http://remote.example.com",cx)).unwrap_err();
    assert!(error.contains("plain http"),"{error}");
    assert!(cx.update(|_,cx|setting_field::save("settings-test","token","never",cx)).is_err());
    assert!(cx.update(|_,cx|setting_field::save("settings-test","missing","never",cx)).is_err());
    // Re-rendering the component cannot overwrite text while the user edits.
    input.update(cx,|i,cx|i.replace_text("https://pending.example.com",cx));
    tile.read_with(cx,|t,cx|t.click("set-greeting",pitwall_tile_host::ui::MouseButton::Left,pitwall_tile_host::ui::Modifiers::empty(),1,pitwall_tile_host::ui::Point{x:0.,y:0.},cx));
    until(cx,"ordinary greeting mirrored",|cx|tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Greeting: Hi"));
    assert_eq!(input.read_with(cx,|i,_|i.text().to_string()),"https://pending.example.com");
    assert!(tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Shortcuts: 1"),"the host edit never reached a component shortcut");
    assert_eq!(cx.update(|_,cx|crate::extensions::connections::settings_values("settings-test",cx).get("greeting").cloned()).as_deref(),Some("Hi"));
    assert_eq!(cx.update(|_,cx|crate::ui_state::get(cx).extension("settings-test").values.get("greeting").cloned()).as_deref(),Some("Hi"),"mirrored in ui.json state too");
}

#[gpui::test]
fn clicking_a_tile_button_commits_the_focused_setting_field(cx: &mut TestAppContext) {
    let temp=TempDir::new("setting-click");let root=temp.path().join("data");put(&root);
    super::tests::init(&root,cx);
    cx.update(|cx| {
        crate::accounts::model(cx).update(cx,|m,_|m.set_paths(pitwall_core::paths::Paths::new(root.clone())));
        crate::extensions::follow(cx);
        crate::extensions::connections::set_setting_value("settings-test","server",Some("https://old.example.com/".into()),cx).unwrap();
        crate::ui_state::update(cx,|u|*u=std::mem::take(u).set_extension("settings-test",true));
    });
    let (tile,cx)=cx.add_window_view(|_,cx|TileView::new("settings-test","main",cx));
    cx.simulate_resize(gpui::size(gpui::px(700.),gpui::px(1500.)));
    until(cx,"address field and button",|cx|tile.read_with(cx,|t,_|t.setting_editor("server-field").is_some())&&cx.debug_bounds("tile-node-set-greeting").is_some());
    let edit=editor(&tile,"server-field",cx);
    let input=edit.read_with(cx,|e,_|e.input()).unwrap();
    cx.update(|window,cx|window.focus(&input.read(cx).focus_handle(cx),cx));
    input.update(cx,|i,cx|i.replace_text("https://localhost:8443",cx));
    cx.run_until_parked();
    let button=cx.debug_bounds("tile-node-set-greeting").unwrap();
    cx.simulate_click(button.center(),gpui::Modifiers::none());
    until(cx,"button action",|cx|tile.read_with(cx,|t,_|t.texts()).iter().any(|s|s=="Greeting: Hi"));
    assert_eq!(cx.update(|_,cx|crate::extensions::connections::settings_values("settings-test",cx).get("server").cloned()).as_deref(),Some("https://localhost:8443/"),"clicking Continue must not leave the previous server saved");
}
