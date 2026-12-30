//! Opening the Race Engineer (docs/spec/engineer.md): the top bar's headset
//! button and "Race Engineer" in ⌘K. There is one: a running one is shown,
//! a stopped one is started again (resuming its conversation), and a new one
//! is made when there is none, in the current space. It works in its own
//! folder (`pitwall_core::engineer`) and is shown under the selected
//! project (else home). A new one gets the first prompt queued
//! (`engineer.greeting`).

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{Context, Window};
use pitwall_core::engine::lifecycle;
use pitwall_core::engineer;
use pitwall_core::model::CreateAgentRequest;
use pitwall_proto::settings::find;
use pitwall_proto::AgentView;

use super::{strip::Toast, workspace, MainScreen};

/// A deliberate click asks for a plan only. Never interpolate a provider's
/// output, a workspace path, or credentials into the prompt.
const AGW_SETUP: &str = "Help me set up an Agentworks VM in Pitwall. Start with \
    `pitwall machine preflight` and the installed Pitwall skill. Report the CLI version, \
    missing prerequisites and any migration steps before suggesting a new VM or an existing one. \
    Ask which VM and site to use. This request is read-only. Do not install or upgrade software, \
    change configuration, or provision or change a VM. Wait for my approval of the plan. \
    Use Pitwall's approval flow for machine changes and never ask me to paste secrets.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Goal {
    Open,
    Agentworks,
}

/// A setup request replaces the introductory greeting. Reopening a running
/// engineer must not duplicate an item that is still in Next up.
fn prompt_for(goal: Goal, view: &AgentView, created: bool, greeting: &str) -> Option<String> {
    let text = match goal {
        Goal::Agentworks => AGW_SETUP,
        Goal::Open if created => greeting,
        Goal::Open => return None,
    };
    let prompt = engineer::first_prompt(&view.kind, text);
    (!prompt.is_empty() && !view.queue.iter().any(|item| item.text == prompt)).then_some(prompt)
}

/// An open is under way (any window): more clicks meanwhile do nothing,
/// or each would make an engineer before the first one is listed.
static OPENING: AtomicBool = AtomicBool::new(false);

/// Ends the open however it ends (done, failed, its window closed).
pub(crate) struct Opening;

impl Opening {
    pub(crate) fn acquire() -> Option<Self> {
        (!OPENING.swap(true, Ordering::SeqCst)).then(|| Opening)
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        OPENING.store(false, Ordering::SeqCst);
    }
}

/// A running engineer keeps its current kind until the user stops it.
struct Opened {
    view: AgentView,
    created: bool,
    switch_hint: Option<String>,
}

/// `engineer.*` as `ui.json` has them now.
struct Settings {
    agent: String,
    command: String,
    greeting: String,
}

fn text(state: &crate::ui_state::UiState, key: &str) -> String {
    find(key).and_then(|def| crate::settings::data::value(state, def)).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

impl MainScreen {
    /// The project the engineer is shown under: the focused agent's, else
    /// the project space's, else home.
    fn engineer_project(&self, cx: &gpui::App) -> String {
        if let Some(a) = self.selected(cx).filter(|a| !a.engineer && !a.project.is_empty()) {
            return a.project;
        }
        self.active_space()
            .filter(|s| s.kind == workspace::SpaceKind::Project)
            .and_then(|s| s.project.clone())
            .unwrap_or_else(|| "~".into())
    }

    /// Open the Race Engineer, or show the one there is.
    pub fn open_engineer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_engineer_for(Goal::Open, window, cx);
    }

    pub fn setup_agentworks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_engineer_for(Goal::Agentworks, window, cx);
    }

    fn open_engineer_for(&mut self, goal: Goal, window: &mut Window, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.clone() else {
            self.failed("open the Race Engineer", "Pitwall's engine isn't running".into(), cx);
            return;
        };
        let state = crate::ui_state::get(cx);
        let set = Settings {
            agent: text(&state, "engineer.agent"),
            command: text(&state, "engineer.command"),
            greeting: text(&state, "engineer.greeting"),
        };
        let Some(opening) = Opening::acquire() else {
            if goal == Goal::Agentworks {
                self.toast(Toast::info("Race Engineer is opening", Some("Try Agentworks setup again once it opens.".into())), cx);
            }
            return;
        };
        let project = self.engineer_project(cx);
        let (cols, rows) = self.new_agent_size(cx);
        let task = cx.background_executor().spawn(async move {
            let kinds = engine.list_kinds()?;
            let current = engine.views().into_iter().find(|a| a.engineer);
            let choice = crate::engineer::target(&kinds, &set.agent, &set.command);
            // A broken preference must not lock the user out of their running session.
            if let Some(view) = current.as_ref().filter(|a| a.running) {
                if let Err(e) = &choice {
                    return Ok(Opened { view: view.clone(), created: false, switch_hint: Some(e.clone()) });
                }
            }
            let (kind, custom_command) = choice?;
            let same = current.as_ref().is_some_and(|a| {
                a.kind == kind
                    && (kind != pitwall_core::kind::CUSTOM
                        || engine.records().iter().any(|r| r.id == a.id && r.custom_command == custom_command))
            });
            let mut opened = match current {
                Some(view) if view.running => {
                    let switch_hint = (!same).then(|| {
                        let name = kinds.iter().find(|k| k.id == kind).map(|k| k.name.as_str()).unwrap_or(&kind);
                        format!("Use Switch now in Settings → Agents → Race Engineer to switch to {name}.")
                    });
                    Opened { view, created: false, switch_hint }
                }
                Some(a) if same => {
                    let view = lifecycle::restart(&engine, &a.id, cols.zip(rows))?;
                    Opened { view, created: false, switch_hint: None }
                }
                previous => {
                    let request = CreateAgentRequest {
                        kind,
                        custom_command,
                        display_project: Some(project),
                        cols,
                        rows,
                        engineer: true,
                        ..Default::default()
                    };
                    let (view, created) = if let Some(a) = previous {
                        let existing = engine.records();
                        let view = lifecycle::switch_engineer(&engine, &a.id, request)?;
                        let created = !existing.iter().any(|r| r.id == view.id);
                        (view, created)
                    } else {
                        (lifecycle::create(&engine, request)?, true)
                    };
                    Opened { view, created, switch_hint: None }
                }
            };
            if opened.switch_hint.is_none() {
                if let Some(prompt) = prompt_for(goal, &opened.view, opened.created, &set.greeting) {
                    opened.view = engine.queue_add(&opened.view.id, prompt)?;
                }
            }
            Ok::<_, String>(opened)
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            drop(opening);
            let _ = this.update_in(cx, |s, window, cx| match res {
                Ok(Opened { view, created, switch_hint }) => {
                    let notice = if let Some(next) = switch_hint {
                        let prefix = if goal == Goal::Agentworks { "Setup wasn’t queued. " } else { "" };
                        Some(Toast::info(&format!("Race Engineer is running on {}", view.kind_name), Some(format!("{prefix}{next}"))))
                    } else if goal == Goal::Agentworks {
                        let detail = if view.auto_send {
                            "Race Engineer will check prerequisites before proposing any changes."
                        } else {
                            "Auto-send is off. Send the request from Next up to check prerequisites."
                        };
                        Some(Toast::info("Agentworks setup queued", Some(detail.into())))
                    } else {
                        None
                    };
                    if created {
                        s.created(view, window, cx);
                    } else {
                        s.show_agent(&view.id, window, cx);
                    }
                    if let Some(t) = notice {
                        s.toast(t, cx);
                    }
                }
                Err(e) => s.failed("open the Race Engineer", e, cx),
            });
        })
        .detach();
    }

    /// Debug builds: `PITWALL_DEBUG_OPEN=engineer` opens the Race Engineer
    /// once the window is up, as the top bar button does (checks and
    /// screenshots without synthetic clicks).
    pub(super) fn debug_open_engineer(window: &mut Window, cx: &mut Context<Self>) {
        if !cfg!(debug_assertions) || std::env::var("PITWALL_DEBUG_OPEN").as_deref() != Ok("engineer") {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
            let _ = this.update_in(cx, |s, window, cx| s.open_engineer(window, cx));
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agentworks_setup_replaces_the_greeting_and_does_not_repeat_pending_requests() {
        let mut view = crate::agents::tests::agent("engineer", "/tmp", "idle", 1, true);
        view.kind = "codex".into();
        assert_eq!(prompt_for(Goal::Open, &view, true, "Hello").as_deref(), Some("Hello"));
        assert_eq!(prompt_for(Goal::Open, &view, false, "Hello"), None);
        for created in [true, false] {
            assert_eq!(prompt_for(Goal::Agentworks, &view, created, "Hello").as_deref(), Some(AGW_SETUP));
        }
        view.queue.push(pitwall_proto::QueueItem { id: "q".into(), text: AGW_SETUP.into(), origin: None });
        assert_eq!(prompt_for(Goal::Agentworks, &view, false, "Hello"), None);
    }
}
