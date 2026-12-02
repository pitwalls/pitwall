//! Host-owned Programs and exact Always lines, below the extension's own
//! Setup view. Nothing on this surface grants a different command.

use gpui::{div, prelude::*, px, Context, Div, SharedString};
use pitwall_core::extensions::{programs::supervisor::State, Manifest};

use super::super::{view::SettingsView, widgets::Ui};
use crate::extensions::programs;
use crate::kit::{self, BtnKind};

fn button(ui: &Ui, id: String, label: &'static str, disabled: bool) -> gpui::Stateful<Div> {
    let selector = id.clone();
    kit::text_button(SharedString::from(id), label, BtnKind::GhostSm, disabled, &ui.t).debug_selector(move || selector)
}

impl SettingsView {
    pub(super) fn programs_view(&mut self, ui: &Ui, m: &Manifest, cx: &mut Context<Self>) -> Option<Div> {
        m.programs.as_ref()?;
        let mut col = div().debug_selector(|| "extension-programs".into()).flex().flex_col().gap(px(10.)).pt(px(10.)).border_t_1().border_color(ui.t.line)
            .child(super::page::title(ui, "Programs"))
            .child(kit::hint("Every exact command asks before it runs. Programs keep working while this page and its tiles are hidden. Turning off Programs or this extension stops them.", &ui.t));
        let model = programs::model(cx);
        let statuses = model.read(cx).statuses(&m.id);
        if statuses.is_empty() { col = col.child(kit::hint("No programs have been requested.", &ui.t)); }
        for (name, status) in statuses {
            let active = matches!(status.state, State::Asking | State::Starting | State::Running);
            let word = match status.state { State::Asking => "Waiting for your approval", State::Starting => "Starting", State::Running => if status.pid.is_some() { "Running" } else { "Running elsewhere" }, State::Exited => "Finished", State::Failed => "Stopped with a problem", State::Stopped => "Stopped", State::Denied => "Denied" };
            let shown = if name.starts_with("task/") { "Run once".into() } else { name.clone() };
            let detail = status.why.clone().unwrap_or_else(|| status.exit.map(|n| format!("Exit code {n}")).unwrap_or_default());
            let (ext, n) = (m.id.clone(), name.clone());
            let stop = button(ui, format!("program-stop-{ext}-{n}"), "Stop", !active).on_click(cx.listener(move |_, _, _, cx| programs::model(cx).update(cx, |p, cx| p.stop(&ext, &n, cx))));
            let (ext, n) = (m.id.clone(), name.clone());
            let restart = button(ui, format!("program-restart-{ext}-{n}"), "Restart", active || n.starts_with("task/")).on_click(cx.listener(move |_, _, _, cx| programs::model(cx).update(cx, |p, cx| p.restart(&ext, &n, cx))));
            let key = (m.id.clone(), name.clone());
            let show = self.exts.program_logs.contains(&key);
            let toggle = button(ui, format!("program-log-{}-{name}", m.id), if show { "Hide Log" } else { "Log" }, false).on_click(cx.listener(move |s, _, _, cx| { if !s.exts.program_logs.remove(&key) { s.exts.program_logs.insert(key.clone()); } cx.notify(); }));
            let mut row = div().flex().flex_col().gap(px(4.)).child(div().flex().items_center().gap(px(8.))
                .child(div().flex_1().min_w_0().child(kit::mono_text(shown, &ui.t)))
                .child(kit::hint(word, &ui.t)).child(stop).child(restart).child(toggle));
            if !detail.is_empty() { row = row.child(kit::hint(detail, &ui.t)); }
            if show {
                let log = model.read(cx).log(&m.id, &name);
                let text = if log.is_empty() { "No output yet.".into() } else { log.join("\n") };
                row = row.child(div().id(SharedString::from(format!("program-log-lines-{}-{name}", m.id))).max_h(px(240.)).overflow_y_scroll().p(px(8.)).bg(ui.t.surface_2).child(kit::mono_text(text, &ui.t)));
            }
            col = col.child(row);
        }
        if crate::extensions::local_https::has_setup(&m.id,cx){
            let ext=m.id.clone();
            col=col.child(button(ui,format!("program-remove-local-trust-{ext}"),"Remove local HTTPS trust",false)
                .on_click(cx.listener(move|_,_,_,cx|crate::extensions::local_https::remove_setup(&ext,cx))));
        }
        let allowed = crate::ui_state::get(cx).extension(&m.id).program_grants;
        if !allowed.is_empty() { col = col.child(super::page::title(ui, "Allowed without asking")); }
        for g in allowed {
            let (id, key) = (m.id.clone(), g.key.clone());
            let remove = button(ui, format!("program-remove-always-{id}-{key}"), "Remove", false).on_click(cx.listener(move |_, _, _, cx| programs::remove_always(&id, &key, cx)));
            col = col.child(div().flex().items_start().gap(px(8.)).child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                .child(kit::mono_text(g.line, &ui.t)).child(kit::hint(format!("In {}", g.folder), &ui.t)).children((!g.scope.is_empty()).then(|| kit::hint(g.scope, &ui.t)))
                .children(g.variables.into_iter().map(|v| kit::mono_text(v, &ui.t)))).child(remove));
        }
        Some(col)
    }
}
