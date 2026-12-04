//! The setting editor is Pitwall's UI, not an input owned by a tile. Its
//! value comes from the manifest's schema and the user's saved settings;
//! the component only chooses which key to place (ui.md §3.12).

use gpui::{div, prelude::*, px, App, Context, Entity, FocusHandle, Focusable, Render, Subscription, Window};
use pitwall_core::extensions::{setting_fields, SettingKind};
use crate::kit::{InputEvent, TextInput};

pub struct SettingEditor {
    ext: String,
    key: String,
    input: Entity<TextInput>,
    error: Option<String>,
    dirty: bool,
    valid: bool,
    _subs: Vec<Subscription>,
}

impl SettingEditor {
    pub fn new(ext: &str, key: &str, placeholder: Option<&str>, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(cx, "", placeholder.unwrap_or("")));
        let sub = cx.subscribe(&input, |this, _, e: &InputEvent, cx| {
            match e {
                InputEvent::Changed => { this.dirty = true; cx.notify(); }
                InputEvent::Submit | InputEvent::Blur => this.save(cx),
                _ => {}
            }
        });
        let store = crate::ui_state::store(cx);
        let obs = cx.observe(&store, |this, _, cx| {
            if !this.dirty { this.refresh(cx); }
            cx.notify();
        });
        let mut this = Self { ext: ext.into(), key: key.into(), input, error: None, dirty: false, valid: false, _subs: vec![sub, obs] };
        this.refresh(cx);
        this
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let def = crate::extensions::manifest_of(&self.ext, cx).and_then(|m| m.settings.into_iter().find(|d| d.key == self.key));
        self.valid = def.as_ref().is_some_and(|d| d.kind != SettingKind::Secret);
        if let Some(def) = def.filter(|d| d.kind != SettingKind::Secret) {
            let value = crate::extensions::connections::settings_values(&self.ext, cx).get(&self.key).cloned().or(def.default).unwrap_or_default();
            self.input.update(cx, |i, cx| i.set_text(value, cx));
        } else {
            self.error = Some("This field needs a non-secret key in the settings schema.".into());
        }
        self.dirty = false;
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !self.dirty || !self.valid { return; }
        let text = self.input.read(cx).text().to_string();
        let result = save(&self.ext, &self.key, &text, cx);
        match result {
            Ok(()) => { self.error = None; self.refresh(cx); }
            Err(why) => self.error = Some(why),
        }
        cx.notify();
    }

    pub fn input(&self) -> Option<Entity<TextInput>> { self.valid.then(|| self.input.clone()) }
}

/// The same validation/save path used by the native field and headless
/// tests. It is never called by the component's event handlers.
pub fn save(ext: &str, key: &str, text: &str, cx: &mut App) -> Result<(), String> {
    let m = crate::extensions::manifest_of(ext, cx).ok_or("This extension is no longer installed.")?;
    let def = m.settings.iter().find(|d| d.key == key).ok_or("The settings schema has no such key.")?;
    let net = m.net_setting_hosts.iter().any(|k| k == key);
    let value = setting_fields::check_text(def, text, net)?;
    // Restoring a default must use the same host rules as a typed value.
    if value.is_none() && def.kind == SettingKind::Url {
        if let Some(default) = &def.default { setting_fields::check_url(default, net)?; }
    }
    crate::extensions::connections::set_setting_value(ext, key, value, cx)
}

impl Focusable for SettingEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle { self.input.read(cx).focus_handle(cx) }
}

impl Render for SettingEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::theme::theme(cx);
        let key = self.key.clone();
        let net = crate::extensions::manifest_of(&self.ext, cx).is_some_and(|m| setting_fields::grant_bearing(&m, &self.key));
        div().debug_selector(move || format!("setting-field-{key}"))
            .flex().flex_col().gap(px(5.)).p(px(10.)).rounded(px(7.))
            .border_1().border_color(t.line).bg(t.surface_2)
            .child(div().text_size(px(12.)).font_weight(gpui::FontWeight::MEDIUM).text_color(t.text).child(self.key.clone()))
            .when(self.valid, |d| d.child(self.input.clone()))
            .child(div().text_size(px(11.)).text_color(t.text_3).child(if self.dirty {
                "Unsaved change. Press Enter or leave this field to save."
            } else if net { "Saved by Pitwall. This address controls the extension's access." } else { "Saved by Pitwall." }))
            .when_some(self.error.clone(), |d, e| d.child(div().text_size(px(12.)).text_color(t.red).child(e)))
    }
}
