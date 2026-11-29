//! Secure fields belong to Pitwall. Their text never enters a frame,
//! input event, log or component state; only set/unset crosses the ABI.
use gpui::{div, prelude::*, px, Context, Entity, FocusHandle, Focusable, Render, SharedString, Subscription, Window};
use crate::kit::{self, BtnKind, InputEvent, TextInput};

pub struct SecretField {
    focus: FocusHandle,
    ext: String,
    key: String,
    path: String,
    input: Entity<TextInput>,
    editing: bool,
    seen_set: bool,
    busy: bool,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl SecretField {
    pub fn new(ext: &str, path: &str, spec: &pitwall_tile_host::ui::SecretField, cx: &mut Context<Self>) -> Self {
        let placeholder = spec.placeholder.clone().unwrap_or_else(|| "Paste or type a secret".into());
        let input = cx.new(|cx| TextInput::new(cx, "", &placeholder).secure().max_len(4096));
        let sub = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Submit | InputEvent::Blur) && this.editing && !this.busy {
                let text = this.input.read(cx).text().to_string();
                if !text.is_empty() { this.save(Some(text), cx); }
            }
        });
        Self { focus: cx.focus_handle().tab_stop(true), ext: ext.into(), key: spec.key.clone(), path: path.into(), input, editing: false, seen_set: crate::extensions::connections::settings_secrets_set(ext, cx).contains(&spec.key), busy: false, error: None, _subs: vec![sub] }
    }

    pub fn key(&self) -> &str { &self.key }

    pub(super) fn editing_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.editing && self.input.read(cx).is_focused(window)
    }

    pub(super) fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        if self.editing { self.input.read(cx).focus_handle(cx) } else { self.focus.clone() }
    }

    fn valid(&self, cx: &gpui::App) -> bool {
        crate::extensions::manifest_of(&self.ext, cx).is_some_and(|m| m.settings.iter().any(|s| s.key == self.key && s.kind == pitwall_core::extensions::SettingKind::Secret))
    }

    pub(super) fn save(&mut self, value: Option<String>, cx: &mut Context<Self>) {
        if self.busy || !self.valid(cx) { return; }
        if value.as_ref().is_some_and(|v| v.len() > 4096 || v.chars().any(char::is_control)) {
            self.error = Some("Use a secret of at most 4,096 bytes, without line breaks.".into());
            cx.notify();
            return;
        }
        let protection = crate::tiles::tiles(cx).update(cx, |t, cx| t.protect_secret(&self.ext, &self.key, cx));
        if let Err(error) = protection {
            self.error = Some(error);
            cx.notify();
            return;
        }
        let (ext, key) = (self.ext.clone(), self.key.clone());
        self.busy = true;
        self.error = None;
        self.input.update(cx, |i, cx| i.set_text("", cx));
        let weak = cx.entity().downgrade();
        crate::extensions::connections::set_settings_secret(&ext, &key, value, cx, move |error, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.busy = false;
                this.editing = error.is_some();
                this.error = error.map(|_| "The secret could not be saved. Try again.".into());
                cx.notify();
            });
        });
        cx.notify();
    }
}

impl Render for SecretField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::theme::theme(cx).clone();
        if !self.valid(cx) {
            return div().p(px(10.)).text_color(t.amber).child("This field must name a secret declared in the manifest.").into_any_element();
        }
        let set = crate::extensions::connections::settings_secrets_set(&self.ext, cx).contains(&self.key);
        if set != self.seen_set {
            self.seen_set = set;
            self.editing = false;
            self.input.update(cx, |i, cx| i.set_text("", cx));
        }
        let mut row = div().track_focus(&self.focus).on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
            if event.keystroke.key == "enter" && !this.editing && !this.busy {
                this.editing = true;
                this.input.update(cx, |i, cx| i.focus(window, cx));
                cx.notify();
            }
        })).flex().items_center().gap(px(8.)).p(px(10.)).rounded(px(6.)).border_1().border_color(t.line).bg(t.surface);
        row = row.child(kit::icon("lock", 13., t.text_3));
        if self.busy { row = row.child("Saving…"); }
        else if set && !self.editing { row = row.child(div().flex_1().text_size(px(12.)).text_color(t.text_2).child(crate::platform::secrets::saved_label())); }
        else { self.editing = true; row = row.child(div().flex_1().min_w_0().child(self.input.clone())); }
        let paste_id = SharedString::from(format!("secret-paste-{}", self.path));
        row = row.child(kit::text_button(paste_id, if set && !self.editing { "Replace" } else { "Paste" }, BtnKind::Small, self.busy, &t).on_click(cx.listener(move |this, _, window, cx| {
            if set && !this.editing {
                this.editing = true;
                this.input.update(cx, |i, cx| i.focus(window, cx));
                cx.notify();
            } else if let Some(text) = crate::platform::files::paste_text(cx).filter(|s| !s.is_empty()) { this.save(Some(text), cx); }
        })));
        if set {
            row = row.child(kit::text_button(SharedString::from(format!("secret-remove-{}", self.path)), "Remove", BtnKind::GhostSm, self.busy, &t).on_click(cx.listener(|this, _, _, cx| this.save(None, cx))));
        }
        div().debug_selector({ let path = self.path.clone(); move || format!("secret-field-{path}") }).flex().flex_col().gap(px(4.)).child(row).children(self.error.clone().map(|e| div().text_size(px(12.)).text_color(t.amber).child(e))).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use pitwall_core::testing::TempDir;
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn until(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            if done(cx) { return; }
            assert!(Instant::now() < end, "secure field did not settle");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    struct OrderingStore {
        root: std::path::PathBuf,
        values: crate::platform::secrets::Memory,
        writes: std::sync::atomic::AtomicUsize,
    }

    impl crate::platform::secrets::SecretStore for OrderingStore {
        fn get(&self, account: &str) -> Result<Option<String>, String> { self.values.get(account) }
        fn set(&self, account: &str, value: &str) -> Result<(), String> {
            // This runs inside the asynchronous secure-store write. A
            // fresh backend must already see the durable boundary.
            let reopened = pitwall_tile_host::ExtensionData::new(&self.root, "hello");
            assert!(reopened.secret_reference_only("token").unwrap());
            self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.values.set(account, value)
        }
        fn delete(&self, account: &str) -> Result<(), String> { self.values.delete(account) }
    }

    #[gpui::test]
    fn entering_a_secret_keeps_plaintext_out_of_the_component(cx: &mut TestAppContext) {
        let t = TempDir::new("secure-field");
        let root = t.path().to_path_buf();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/hello");
        let to = root.join("extensions/hello");
        std::fs::create_dir_all(to.join("assets")).unwrap();
        for f in ["extension.json", "tile.wasm", "input.schema.json", "assets/logo.svg"] {
            std::fs::copy(source.join(f), to.join(f)).unwrap();
        }
        let store = std::sync::Arc::new(OrderingStore { root: root.clone(), values: Default::default(), writes: Default::default() });
        cx.executor().allow_parking();
        cx.update(|cx| {
            crate::extensions::set_test_secret_store(store.clone(), cx);
            cx.set_global(crate::theme::Theme::dark());
            crate::kit::init(cx);
            crate::ui_state::init(None, cx);
            crate::extensions::init(Some(root.clone()), cx);
            crate::extensions::catalog::set_bundle(None, cx);
            crate::accounts::model(cx).update(cx, |m, _| m.set_paths(pitwall_core::paths::Paths::new(root.clone())));
            cx.set_global(crate::tiles::DataDir(root.clone()));
            crate::ui_state::update(cx, |u| *u = std::mem::take(u).set_extension("hello", true));
        });
        let (tile, cx) = cx.add_window_view(|_, cx| crate::tiles::TileView::new("hello", "setup", cx));
        cx.simulate_resize(gpui::size(px(640.), px(520.)));
        until(cx, |cx| tile.read_with(cx, |t, _| t.nodes.get("token-field").is_some_and(|s| s.secret.is_some())));
        let field = tile.read_with(cx, |t, _| t.nodes["token-field"].secret.clone().unwrap());
        let input = field.read_with(cx, |f, _| f.input.clone());
        cx.update(|window, cx| {
            input.update(cx, |i, cx| i.focus(window, cx));
            for key in ["ctrl-j", "j"] {
                tile.update(cx, |t, cx| t.key(&gpui::KeyDownEvent { keystroke: gpui::Keystroke::parse(key).unwrap(), is_held: false, prefer_character_input: false }, window, cx));
            }
        });
        cx.run_until_parked();
        assert!(tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secure page shortcuts: 0"))), "component keymaps cannot see secure-field editing keys");
        input.update(cx, |i, cx| { i.set_text("opaque-test-key-42", cx); cx.emit(InputEvent::Submit); });
        until(cx, |cx| tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secret set: true; changes: 1"))));
        assert!(tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Raw secret getter: denied"))));
        assert!(tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secure page shortcuts: 0"))), "save event is a barrier after the editing keys");
        assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "", "host field cleared after saving");
        assert_eq!(store.writes.load(std::sync::atomic::Ordering::SeqCst), 1, "only after durable protection was visible to a reopened backend");
        let texts = tile.read_with(cx, |t, _| t.texts());
        assert!(!texts.iter().any(|s| s.contains("opaque-test-key-42")));
        cx.update(|_, cx| {
            let c = crate::extensions::connections::settings_target("hello", cx).unwrap();
            let account = crate::extensions::account(c.secrets_name(), "token", cx);
            assert_eq!(crate::extensions::secret_store(cx).get(&account).unwrap().as_deref(), Some("opaque-test-key-42"));
            let running = crate::tiles::tiles(cx);
            assert!(!format!("{:?}", running.read(cx).get("hello").unwrap().log).contains("opaque-test-key-42"));
        });
        cx.update(|_, cx| crate::tiles::tiles(cx).update(cx, |t, cx| t.restart("hello", cx)));
        until(cx, |cx| tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secret set: true; changes: 0"))));
        assert!(tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Raw secret getter: denied"))), "a reopened host still refuses the raw getter");
        field.update(cx, |f, cx| f.save(None, cx));
        until(cx, |cx| tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secret set: false; changes: 1"))));
        // A failed protection write must never proceed to the keychain.
        let markers = root.join("extension-data/hello/secret-references");
        std::fs::remove_dir_all(&markers).unwrap();
        std::fs::write(&markers, b"broken folder").unwrap();
        field.update(cx, |f, cx| f.save(Some("must-not-be-stored".into()), cx));
        assert!(field.read_with(cx, |f, _| f.error.is_some()));
        assert_eq!(store.writes.load(std::sync::atomic::Ordering::SeqCst), 1);
        cx.update(|_, cx| crate::tiles::tiles(cx).update(cx, |t, cx| t.restart("hello", cx)));
        until(cx, |cx| tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Secret set: false; changes: 0"))));
        assert!(tile.read_with(cx, |t, _| t.texts().iter().any(|s| s.contains("Raw secret getter: denied"))), "an unreadable marker fails closed on fresh backend startup");

    }
}
