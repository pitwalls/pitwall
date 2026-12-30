//! Settings → Agents → Race Engineer (docs/spec/engineer.md): what it runs
//! on (`engineer.agent`: automatic, any agent New agent offers, or a custom
//! command, `engineer.command`) and its first prompt (`engineer.greeting`).

use std::rc::Rc;

use gpui::{div, prelude::*, px, App, Context, Div, Entity, SharedString, Subscription};
use pitwall_core::engineer::AUTO;
use pitwall_core::kind::CUSTOM;
use pitwall_core::model::{CreateAgentRequest, KindView};
use pitwall_proto::settings::find;
use serde_json::Value;

use super::view::SettingsView;
use super::widgets::Ui;
use super::{data, SettingsHost};
use crate::engineer::target;
use crate::kit::{text_button, BtnKind, InputEvent, TextInput};
use crate::main_screen::engineer::Opening;

#[derive(Clone, Eq, PartialEq)]
struct Switch {
    previous: String,
    kind: String,
    command: Option<String>,
}

#[derive(Default)]
enum SwitchState {
    #[default]
    Idle,
    Confirm(Switch),
    Switching,
    Failed(String),
}

/// The section's own state.
#[derive(Default)]
pub struct Section {
    /// What New agent offers (refreshed in the background).
    kinds: Option<Vec<KindView>>,
    reading: bool,
    pub(super) reveal: bool,
    switch: SwitchState,
    custom: Option<(String, String)>,
    running: Option<Subscription>,
    open: bool,
    command: Option<Entity<TextInput>>,
    greeting: Option<Entity<TextInput>>,
    _subs: Vec<Subscription>,
}

fn value(cx: &App, key: &str) -> String {
    find(key).and_then(|def| data::value(&crate::ui_state::get(cx), def)).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// Set `key` in `ui.json` when the registry allows the value.
fn save(cx: &mut App, key: &str, v: &str) {
    let Some(def) = find(key) else { return };
    let Ok(v) = def.validate(&Value::String(v.trim().to_string())) else { return };
    if data::value(&crate::ui_state::get(cx), def).as_ref() != Some(&v) {
        crate::ui_state::update(cx, |s| *s = data::with(s, def, &v));
    }
}

/// The agents it can run on, in New agent's order (no terminals; custom last).
fn choices(kinds: &[KindView]) -> Vec<&KindView> {
    let mut v: Vec<&KindView> = kinds.iter().filter(|k| k.id != CUSTOM && k.id != "shell").collect();
    v.extend(kinds.iter().filter(|k| k.id == CUSTOM));
    v
}

fn label(k: &KindView) -> String {
    if k.installed || k.id == CUSTOM {
        k.name.clone()
    } else {
        format!("{} (not installed)", k.name)
    }
}

impl SettingsView {
    pub(crate) fn open_engineer_settings(&mut self, cx: &mut Context<Self>) {
        data::set_page(cx, pitwall_proto::settings::Page::Agents);
        self.engineer.reveal = true;
        self.engineer.kinds = None;
        cx.notify();
    }

    fn switch_engineer(&mut self, plan: Switch, cx: &mut Context<Self>) {
        if !matches!(&self.engineer.switch, SwitchState::Confirm(p) if *p == plan) {
            self.engineer.switch = SwitchState::Confirm(plan);
            cx.notify();
            return;
        }
        let Some(engine) = cx.try_global::<SettingsHost>().and_then(|h| h.engine.clone()) else {
            self.engineer.switch = SwitchState::Failed("Pitwall’s engine isn’t running.".into());
            cx.notify();
            return;
        };
        let Some(opening) = Opening::acquire() else {
            self.engineer.switch = SwitchState::Failed("Race Engineer is opening. Try again once it opens.".into());
            cx.notify();
            return;
        };
        self.engineer.switch = SwitchState::Switching;
        cx.notify();
        let (cols, rows) = crate::terminal::last_fitted().unzip();
        let agent = value(cx, "engineer.agent");
        let command = value(cx, "engineer.command");
        let greeting = value(cx, "engineer.greeting");
        let work = cx.background_executor().spawn(async move {
            let _guard = opening;
            let (kind, custom_command) = target(&engine.list_kinds()?, &agent, &command)?;
            let current = engine.views().into_iter().find(|a| a.engineer && a.running && a.id == plan.previous);
            let Some(a) = current.filter(|_| kind == plan.kind && custom_command == plan.command) else {
                return Err("Race Engineer changed. Review your selection and try again.".to_string());
            };
            let request = CreateAgentRequest {
                kind,
                custom_command,
                cols,
                rows,
                engineer: true,
                display_project: Some(a.project),
                ..Default::default()
            };
            let existing = engine.records();
            let view = pitwall_core::engine::lifecycle::switch_engineer(&engine, &plan.previous, request)?;
            if !existing.iter().any(|r| r.id == view.id) {
                let prompt = pitwall_core::engineer::first_prompt(&view.kind, &greeting);
                if !prompt.is_empty() {
                    return engine.queue_add(&view.id, prompt);
                }
            }
            Ok(view)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |v, cx| {
                match result {
                    Ok(view) => {
                        v.engineer.switch = SwitchState::Idle;
                        v.engineer.kinds = None;
                        crate::windows::show_agent(&view.id, cx);
                    }
                    Err(e) => v.engineer.switch = SwitchState::Failed(format!("Couldn’t switch Race Engineer. {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn engineer_input(&mut self, key: &'static str, placeholder: &str, cx: &mut Context<Self>) -> Entity<TextInput> {
        let text = value(cx, key);
        let input = cx.new(|cx| TextInput::new(cx, &text, placeholder));
        let sub = cx.subscribe(&input, move |v, input, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Changed | InputEvent::Blur | InputEvent::Submit) {
                let text = input.read(cx).text().to_string();
                save(cx, key, &text);
                if key == "engineer.command" && matches!(e, InputEvent::Changed) && !matches!(v.engineer.switch, SwitchState::Switching) {
                    v.engineer.switch = SwitchState::Idle;
                    cx.notify();
                }
            }
        });
        self.engineer._subs.push(sub);
        input
    }

    fn read_engineer_kinds(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = cx.try_global::<SettingsHost>().and_then(|h| h.engine.clone()) else { return };
        self.engineer.reading = true;
        let read = cx.background_executor().spawn(async move {
            let custom = engine
                .records()
                .into_iter()
                .find(|a| a.engineer && !a.engineer_parked && a.kind == CUSTOM)
                .and_then(|a| a.custom_command.map(|c| (a.id, c)));
            (engine.list_kinds(), custom)
        });
        cx.spawn(async move |this, cx| {
            let (kinds, custom) = read.await;
            let _ = this.update(cx, |v, cx| {
                v.engineer.reading = false;
                v.engineer.custom = custom;
                v.engineer.kinds = Some(kinds.unwrap_or_default());
                cx.notify();
            });
        })
        .detach();
    }

    /// The Race Engineer section.
    pub(super) fn engineer(&mut self, ui: &Ui, head: Div, row: impl Fn(&str) -> Div, cx: &mut Context<Self>) -> Div {
        if self.engineer.running.is_none() {
            if let Some(store) = cx.try_global::<crate::agents::StoreHandle>().map(|h| h.0.clone()) {
                let running = |store: &crate::agents::AgentStore| store.local().find(|a| a.engineer && a.running).map(|a| a.id.clone());
                let mut id = running(store.read(cx));
                self.engineer.running = Some(cx.observe(&store, move |v, store, cx| {
                    let next = running(store.read(cx));
                    if next != id {
                        id = next;
                        if matches!(v.engineer.switch, SwitchState::Confirm(_)) {
                            v.engineer.switch = SwitchState::Idle;
                        }
                        v.engineer.kinds = None;
                        cx.notify();
                    }
                }));
            }
        }
        if self.engineer.kinds.is_none() && !self.engineer.reading {
            self.read_engineer_kinds(cx);
        }
        let agent = value(cx, "engineer.agent");
        let kinds = self.engineer.kinds.clone().unwrap_or_default();
        let list = choices(&kinds);
        let auto_label = match list.iter().find(|k| k.id == "claude" && k.installed).or(list.iter().find(|k| k.installed && k.id != CUSTOM))
        {
            Some(k) => format!("Automatic ({})", k.name),
            None => "Automatic".to_string(),
        };
        let mut items: Vec<(SharedString, bool)> = vec![(auto_label.clone().into(), agent == AUTO || agent.is_empty())];
        items.extend(list.iter().map(|k| (label(k).into(), k.id == agent)));
        let ids: Vec<String> = std::iter::once(AUTO.to_string()).chain(list.iter().map(|k| k.id.clone())).collect();
        let current: SharedString = match items.iter().find(|(_, on)| *on) {
            Some((l, _)) => l.clone(),
            None => agent.clone().into(),
        };
        let this = cx.entity().downgrade();
        let (t1, t2, t3) = (this.clone(), this.clone(), this);
        let select = crate::kit::select(
            "engineer-agent",
            current,
            26.,
            12.,
            false,
            self.engineer.open,
            items,
            &ui.t,
            move |_, cx| {
                let _ = t1.update(cx, |v, cx| {
                    v.engineer.open = !v.engineer.open;
                    if v.engineer.open && !v.engineer.reading {
                        v.read_engineer_kinds(cx);
                    }
                    cx.notify();
                });
            },
            Rc::new(move |i, _, cx| {
                if let Some(id) = ids.get(i) {
                    save(cx, "engineer.agent", id);
                }
                let _ = t2.update(cx, |v, cx| {
                    if !matches!(v.engineer.switch, SwitchState::Switching) {
                        v.engineer.switch = SwitchState::Idle;
                    }
                    v.engineer.open = false;
                    cx.notify();
                });
            }),
            Rc::new(move |_, cx| {
                let _ = t3.update(cx, |v, cx| {
                    v.engineer.open = false;
                    cx.notify();
                });
            }),
        );
        if self.engineer.greeting.is_none() {
            let g = self.engineer_input("engineer.greeting", "None", cx);
            self.engineer.greeting = Some(g);
        }
        let mut sec = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head.child(crate::kit::chip_tone("optional", crate::kit::Tone::Subtle, &ui.t)))
            .child(crate::kit::muted(
                format!(
                    "Choose the agent that helps with spaces, projects, rules and settings. For VM setup, press {} and search for “Set up Agentworks”.",
                    crate::kit::keys("⌘K", false),
                ),
                &ui.t,
            ))
            .child(row("Runs on").child(select));
        if agent == CUSTOM {
            if self.engineer.command.is_none() {
                let c = self.engineer_input("engineer.command", "my-agent --flag", cx);
                self.engineer.command = Some(c);
            }
            if let Some(c) = &self.engineer.command {
                sec = sec.child(row("Command").child(div().w(px(300.)).font_family(crate::kit::MONO_FONT).child(c.clone())));
            }
        }
        if let Some(g) = &self.engineer.greeting {
            sec = sec.child(row("First prompt").child(div().w(px(380.)).child(g.clone())));
        }
        if matches!(self.engineer.switch, SwitchState::Switching) {
            return sec.child(crate::kit::hint("Switching Race Engineer…", &ui.t));
        }
        if let SwitchState::Failed(e) = &self.engineer.switch {
            sec = sec.child(crate::kit::muted(e.clone(), &ui.t));
        }
        let running =
            cx.try_global::<crate::agents::StoreHandle>().and_then(|store| store.0.read(cx).local().find(|a| a.engineer && a.running));
        if let Some(a) = running {
            sec = sec.child(crate::kit::hint(format!("Running on {}.", a.kind_name), &ui.t));
        } else {
            sec = sec.child(crate::kit::hint("The selected provider starts when you open Race Engineer.", &ui.t));
        }
        if self.engineer.kinds.is_none() {
            return sec;
        }
        let (kind, command) = match target(&kinds, &agent, &value(cx, "engineer.command")) {
            Ok(choice) => choice,
            Err(e) => return sec.child(crate::kit::muted(e, &ui.t)),
        };
        let Some(a) = running else { return sec };
        if kind == a.kind
            && (kind != CUSTOM || self.engineer.custom.as_ref().is_some_and(|(id, c)| id == &a.id && Some(c) == command.as_ref()))
        {
            return sec;
        }
        let name = kinds.iter().find(|k| k.id == kind).map(|k| k.name.as_str()).unwrap_or(&kind);
        let plan = Switch { previous: a.id.clone(), kind: kind.clone(), command };
        let confirming = matches!(&self.engineer.switch, SwitchState::Confirm(p) if *p == plan);
        let mut actions = div().flex().flex_wrap().gap(px(6.));
        if confirming {
            sec = sec.child(crate::kit::muted(
                format!(
                    "Switch from {} to {name}? This interrupts any work in progress. Each provider keeps its own session and queue.",
                    a.kind_name
                ),
                &ui.t,
            ));
            actions = actions.child(text_button("engineer-cancel", "Cancel", BtnKind::Small, false, &ui.t).on_click(cx.listener(
                |v, _, _, cx| {
                    v.engineer.switch = SwitchState::Idle;
                    cx.notify();
                },
            )));
        } else {
            sec = sec.child(crate::kit::hint(format!("Saved for next start. Switch now to use {name} immediately."), &ui.t));
        }
        let label = if confirming { "Confirm switch" } else { "Switch now" };
        sec.child(
            actions.child(
                text_button(if confirming { "engineer-confirm" } else { "engineer-switch" }, label, BtnKind::Small, false, &ui.t)
                    .on_click(cx.listener(move |v, _, _, cx| v.switch_engineer(plan.clone(), cx))),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwall_core::model::KindCaps;

    fn k(id: &str, installed: bool) -> KindView {
        KindView { id: id.into(), name: id.to_uppercase(), installed, path: None, worktree: false, caps: KindCaps::default() }
    }

    #[gpui::test]
    fn changing_the_selection_invalidates_the_previous_confirmation(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            cx.set_global(crate::theme::Theme::dark());
            crate::kit::init(cx);
            crate::ui_state::init(None, cx);
            crate::extensions::init(None, cx);
            let view = cx.new(|cx| SettingsView::new(false, cx));
            view.update(cx, |v, cx| {
                v.open_engineer_settings(cx);
                assert_eq!(data::page(cx), pitwall_proto::settings::Page::Agents);
                assert!(v.engineer.reveal);
                for kind in ["codex", "gemini"] {
                    let plan = Switch { previous: "current".into(), kind: kind.into(), command: None };
                    v.switch_engineer(plan.clone(), cx);
                    assert!(matches!(&v.engineer.switch, SwitchState::Confirm(p) if *p == plan));
                }
                // Only a second explicit click on the same provider reaches the engine.
                v.switch_engineer(Switch { previous: "current".into(), kind: "gemini".into(), command: None }, cx);
                assert!(matches!(v.engineer.switch, SwitchState::Failed(_)));
            });
        });
    }

    #[test]
    fn switching_requires_an_available_agent_or_nonempty_command() {
        let kinds = vec![k("codex", true), k("gemini", false), k("shell", true), k("custom", false)];
        assert_eq!(target(&kinds, AUTO, "").unwrap(), ("codex".into(), None));
        assert!(target(&kinds, "gemini", "").is_err());
        assert!(target(&kinds, "shell", "").is_err());
        assert!(target(&kinds, CUSTOM, "").is_err());
        assert_eq!(target(&kinds, CUSTOM, "other").unwrap(), ("custom".into(), Some("other".into())));
    }

    #[test]
    fn every_agent_but_terminals_custom_last() {
        let kinds = vec![k("claude", true), k("custom", true), k("shell", true), k("gemini", false), k("codex", true)];
        let ids: Vec<&str> = choices(&kinds).iter().map(|k| k.id.as_str()).collect();
        assert_eq!(ids, ["claude", "gemini", "codex", "custom"]);
        assert_eq!(label(&kinds[3]), "GEMINI (not installed)");
        assert_eq!(label(&kinds[1]), "CUSTOM");
    }
}
