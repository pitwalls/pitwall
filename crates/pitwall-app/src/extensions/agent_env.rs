//! Extensions' variables on agents (`agents.env`; docs/spec/tile-sdk/
//! platform-services.md §14.6) and the projects each extension is on for.
//!
//! A component sets its whole set with `agents.set-env` (checked by the
//! tile host); Pitwall keeps it in `ui.json` (`extensions.<id>.agentVars`)
//! and tells the engine ([`sync`]) which extensions' sets apply: those
//! that are on and granted `agents.env`, with their plain settings and
//! the projects they are off for. The engine fills them in for each agent
//! it starts there; agents that started under another set use an old
//! setup (`stale.rs`), restarted as the "after its updates" setting says.
//!
//! The projects an extension is on for are every project but the ones
//! unticked on its card (`projectsOff`): its skill for agents follows the
//! same ticks.

use gpui::App;
use pitwall_core::extensions::env::{self, TileEnv, Var};
use pitwall_core::extensions::{permissions, Manifest};

/// The variables `m`'s component set that it may still set: those its
/// permission lists now (an update may have dropped a name or a setting).
fn kept(m: &Manifest, vars: &[Var]) -> Vec<Var> {
    vars.iter().filter(|v| env::check_set(&m.env_names, &m.settings, &[(v.name.clone(), v.value.clone())]).is_ok()).cloned().collect()
}

/// `m` is granted `agents.env`.
pub fn granted(m: &Manifest, cx: &App) -> bool {
    let grants = crate::ui_state::get(cx).extension(&m.id).grants;
    permissions::effective(m, &grants).iter().any(|p| p == permissions::AGENTS_ENV)
}

/// The variables extension `m` sets on agents now (values as written):
/// its component's set, while it is granted `agents.env`.
pub fn vars_of(m: &Manifest, cx: &App) -> Vec<Var> {
    if !granted(m, cx) {
        return vec![];
    }
    kept(m, &crate::ui_state::get(cx).extension(&m.id).agent_vars)
}

/// `m`'s plain settings as its variables use them: the user's values,
/// else the schema's defaults (never a secret).
fn settings_of(m: &Manifest, cx: &App) -> std::collections::BTreeMap<String, String> {
    let mut values = super::connections::settings_values(&m.id, cx);
    for d in &m.settings {
        if d.kind == pitwall_core::extensions::SettingKind::Secret {
            values.remove(&d.key);
        } else if let Some(def) = &d.default {
            values.entry(d.key.clone()).or_insert_with(|| def.clone());
        }
    }
    values
}

/// The extensions' sets as the engine applies them.
pub fn sources(cx: &App) -> Vec<TileEnv> {
    let ui = crate::ui_state::get(cx);
    super::enabled(&super::found(cx), &ui)
        .into_iter()
        .filter_map(|m| {
            let vars = vars_of(&m, cx);
            (!vars.is_empty()).then(|| TileEnv { ext: m.id.clone(), vars, settings: settings_of(&m, cx), projects_off: ui.extension(&m.id).projects_off, local_https_ca: super::local_https::agent_ca(&m.id, cx) })
        })
        .collect()
}

/// Tell the engine the sets agents start with from now on.
pub fn sync(cx: &App) {
    if let Some(e) = super::engine(cx) {
        e.set_tile_env(sources(cx));
    }
}

/// Extension `ext`'s component set its variables to `vars` (checked by the
/// tile host): kept until it sets others.
pub fn set(ext: &str, vars: Vec<Var>, cx: &mut App) {
    if crate::ui_state::get(cx).extension(ext).agent_vars == vars {
        return;
    }
    let ext = ext.to_string();
    crate::ui_state::update(cx, |ui| *ui = std::mem::take(ui).with_extension(&ext, |x| x.agent_vars = vars));
}

fn same_folder(a: &str, b: &str) -> bool {
    a.trim_end_matches(['/', '\\']) == b.trim_end_matches(['/', '\\'])
}

/// Extension `ext` is on for `project` (not unticked on its card).
pub fn on_in(ext: &str, project: &str, cx: &App) -> bool {
    !crate::ui_state::get(cx).extension(ext).projects_off.iter().any(|p| same_folder(p, project))
}

/// Turn extension `ext` on or off for `project`.
pub fn set_on_in(ext: &str, project: &str, on: bool, cx: &mut App) {
    let (e, p) = (ext.to_string(), project.to_string());
    crate::ui_state::update(cx, |ui| {
        *ui = std::mem::take(ui).with_extension(&e, |x| {
            x.projects_off.retain(|q| !same_folder(q, &p));
            if !on {
                x.projects_off.push(p.clone());
            }
        })
    });
}

/// The projects (folders) extension `ext` is off for.
pub fn projects_off(ext: &str, cx: &App) -> Vec<String> {
    crate::ui_state::get(cx).extension(ext).projects_off
}

/// `skillProjects` (the projects given an extension's skill, from before
/// the ticks meant every project it is on for) as `projectsOff`: the
/// projects Pitwall has that weren't given it. Run once at start, while
/// the project list is known; nothing to do after.
pub fn migrate_projects(projects: &[String], cx: &mut App) {
    let ui = crate::ui_state::get(cx);
    let old: Vec<String> = ui.extensions.iter().filter(|(_, x)| !x.skill_projects.is_empty()).map(|(id, _)| id.clone()).collect();
    if old.is_empty() {
        return;
    }
    let projects = projects.to_vec();
    crate::ui_state::update(cx, |ui| {
        for id in &old {
            *ui = std::mem::take(ui).with_extension(id, |x| {
                let given = std::mem::take(&mut x.skill_projects);
                for p in &projects {
                    if !given.iter().any(|g| same_folder(g, p)) && !x.projects_off.iter().any(|o| same_folder(o, p)) {
                        x.projects_off.push(p.clone());
                    }
                }
            });
        }
    });
}
