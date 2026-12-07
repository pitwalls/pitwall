//! A short path into an installed extension. Optional integration controls
//! stay available behind a disclosure; unanswered permissions stay visible.
use super::super::view::SettingsView;
use super::super::widgets::Ui;
use crate::kit::BtnKind;
use gpui::{div, prelude::*, px, Context, Div, SharedString};
use pitwall_core::extensions::Manifest;

impl SettingsView {
    pub(super) fn onboarding_actions(
        &mut self,
        ui: &Ui,
        m: &Manifest,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .pt(px(8.));
        if !on {
            let m = m.clone();
            let selector = format!("extension-enable-{}", m.id);
            return Some(
                row.child(
                    crate::kit::text_button(
                        SharedString::from(selector.clone()),
                        "Enable extension",
                        BtnKind::Primary,
                        false,
                        &ui.t,
                    )
                    .debug_selector(move || selector)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.ask_to_turn_on(&m, cx);
                        cx.notify();
                    })),
                ),
            );
        }
        if m.contributes.tiles.is_empty() {
            return None;
        }
        // A connection extension's author Setup owns its next action until it
        // reports ready. A second primary Open button distracts from that step.
        if m.contributes.setup.is_some() && m.reports_status() {
            let connection=crate::extensions::connections::settings_target(&m.id,cx);
            let (word, _, _, connected) = super::card_status(m, connection.as_ref(), cx);
            if !connected {
                // A guest's Retry can only reset its own state. A native
                // restart also renews the host's credential context after a
                // refused Keychain attempt; stopped components have their own
                // Restart in Setup and must not receive a second action here.
                let running = crate::tiles::try_tiles(cx).is_some_and(|tiles| {
                    tiles.read(cx).get(&m.id).is_some_and(|run| run.state == crate::tiles::State::Running)
                });
                if m.tile_status() && word == "Error" && running {
                    let id = m.id.clone();
                    let selector = format!("extension-restart-{}", m.id);
                    return Some(row.child(
                        crate::kit::text_button(SharedString::from(selector.clone()), "Try again", BtnKind::GhostSm, false, &ui.t)
                            .debug_selector(move || selector)
                            .tooltip(crate::kit::tooltip("Restart this extension to retry its connection. Saved settings and permission choices are kept."))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                crate::extensions::hub::hub(cx).update(cx, |hub, cx| hub.restart(&id, cx));
                                cx.notify();
                            })),
                    ));
                }
                return None;
            }
        }
        for tile in &m.contributes.tiles {
            let (ext, view) = (m.id.clone(), tile.id.clone());
            let selector = format!("extension-open-{ext}-{view}");
            row = row.child(
                crate::kit::text_button(
                    SharedString::from(selector.clone()),
                    format!("Open {}", tile.title),
                    BtnKind::Primary,
                    false,
                    &ui.t,
                )
                .debug_selector(move || selector)
                .max_w_full()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .tooltip(crate::kit::tooltip(format!("Open {}", tile.title)))
                .on_click(move |_, _, cx| crate::windows::open_extension_view(&ext, &view, cx)),
            );
        }
        Some(row)
    }

    pub(super) fn management_toggle(
        &self,
        ui: &Ui,
        m: &Manifest,
        open: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = m.id.clone();
        let selector = format!("extension-manage-{id}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .flex()
            .items_center()
            .gap(px(7.))
            .py(px(10.))
            .border_t_1()
            .border_color(ui.t.line)
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(ui.t.text_2)
            .hover(|d| d.text_color(ui.t.text))
            .child(crate::kit::chevron_at(open, 11., ui.t.text_3))
            .child("Permissions and agent settings")
            .on_click(cx.listener(move |s, _, _, cx| {
                if !s.exts.manage.remove(&id) {
                    s.exts.manage.insert(id.clone());
                }
                cx.notify();
            }))
    }
}

impl SettingsView {
    pub(super) fn about_toggle(
        &self,
        ui: &Ui,
        m: &Manifest,
        open: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = m.id.clone();
        let selector = format!("extension-about-{id}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .flex()
            .items_center()
            .gap(px(7.))
            .py(px(8.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(ui.t.text_2)
            .hover(|d| d.text_color(ui.t.text))
            .child(crate::kit::chevron_at(open, 11., ui.t.text_3))
            .child("About this extension")
            .on_click(cx.listener(move |s, _, _, cx| {
                if !s.exts.about.remove(&id) {
                    s.exts.about.insert(id.clone());
                }
                cx.notify();
            }))
    }
}
