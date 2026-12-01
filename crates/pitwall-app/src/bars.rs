//! Per-user bar choices. Unmentioned built-ins and extensions retain their defaults.
use serde::{Deserialize, Serialize};
use gpui::{div, prelude::*, px, App, SharedString};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place { Top, Bottom, Hidden }
impl Place {
    pub const ALL: [Self; 3] = [Self::Top, Self::Bottom, Self::Hidden];
    pub fn label(self) -> &'static str { match self { Self::Top => "Top", Self::Bottom => "Bottom", Self::Hidden => "Hidden" } }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    Search, Counts, Status, Engineer, Review, Wall, Settings,
    Extension { id: String },
    Usage { provider: String, account: Option<String> },
    ProfileUsage { profile: Option<String> },
}
impl Item {
    pub fn is_usage(&self) -> bool { matches!(self, Self::Usage { .. } | Self::ProfileUsage { .. }) }
    pub fn label(&self, cx: &mut App) -> String {
        match self {
            Self::Search => "Search".into(), Self::Counts => "Agent counts".into(), Self::Status => "Agent status".into(),
            Self::Engineer => "Race Engineer".into(), Self::Review => "Review".into(), Self::Wall => "Wall".into(), Self::Settings => "Settings".into(),
            Self::Extension { id } => crate::extensions::manifest_of(id, cx).map(|m| m.name).unwrap_or_else(|| id.clone()),
            Self::ProfileUsage { profile } => {
                let model = crate::accounts::model(cx);
                format!("{} usage", usage::profile_name(&model.read(cx).list, profile.as_deref()))
            }
            Self::Usage { provider, account } => {
                let model = crate::accounts::model(cx);
                let model = model.read(cx);
                let group = usage::legacy_group(model, provider, account.as_deref());
                let account = account.as_ref().map(|id| model.list.get(id).map(|a| a.name.as_str()).unwrap_or("Removed account")).unwrap_or("Default");
                format!("{} · {} · {} usage", group, usage::provider_name(provider), account)
            }
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry { pub item: Item, pub place: Place }
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Layout(pub Vec<Entry>);
impl Layout {
    pub fn place(&self, item: &Item, fallback: Place) -> Place { self.0.iter().find(|e| &e.item == item).map(|e| e.place).unwrap_or(fallback) }
    pub fn set(&mut self, item: Item, place: Place) {
        if let Some(e) = self.0.iter_mut().find(|e| e.item == item) { e.place = place; } else { self.0.push(Entry { item, place }); }
    }
    pub fn entries(&self, defaults: &[Entry]) -> Vec<Entry> {
        let mut out = Vec::new();
        for e in self.0.iter().chain(defaults) {
            if !out.iter().any(|a: &Entry| a.item == e.item) { out.push(e.clone()); }
        }
        out
    }
    pub fn shift(&mut self, item: &Item, defaults: &[Entry], earlier: bool) {
        let mut entries = self.entries(defaults);
        if let Some(i) = entries.iter().position(|e| &e.item == item) {
            let place = entries[i].place;
            let j = if earlier { (0..i).rev().find(|&j| entries[j].place == place) } else { (i+1..entries.len()).find(|&j| entries[j].place == place) };
            if let Some(j) = j { entries.swap(i, j); }
        }
        self.0 = entries;
    }
}
pub fn defaults(cx: &App) -> Vec<Entry> {
    let mut entries: Vec<_> = [Item::Search, Item::Counts].into_iter().map(|item| Entry {item, place: Place::Top}).collect();
    let ui = crate::ui_state::get(cx);
    for m in crate::extensions::found(cx).iter().filter_map(|f| f.manifest.as_ref().ok()) {
        if let Some(def) = &m.contributes.toolbar {
            entries.push(Entry { item: Item::Extension { id: m.id.clone() }, place: if ui.extension(&m.id).toolbar.unwrap_or(def.visible_by_default) { Place::Top } else { Place::Hidden } });
        }
    }
    entries.extend([Item::Engineer, Item::Review, Item::Wall, Item::Settings].into_iter().map(|item| Entry {item, place: Place::Top}));
    entries.push(Entry { item: Item::Status, place: Place::Bottom });
    entries
}
pub fn set(cx: &mut App, item: Item, place: Place) {
    let defaults = defaults(cx);
    let extension = if let Item::Extension { id } = &item { Some(id.clone()) } else { None };
    crate::ui_state::update(cx, |s| { s.bars.0 = s.bars.entries(&defaults); s.bars.set(item, place); });
    if let Some(id) = extension {
        cx.defer(move |cx| crate::windows::each_screen(cx, move |s, cx| s.close_toolbar_popover(Some(&id), cx)));
    }
}
pub fn set_extension_shown(cx: &mut App, id: &str, shown: bool) {
    let item = Item::Extension { id: id.into() };
    let old = crate::ui_state::get(cx).bars.place(&item, Place::Top);
    set(cx, item, if !shown {Place::Hidden} else if old == Place::Hidden {Place::Top} else {old});
    crate::ui_state::update(cx, |s| *s = std::mem::take(s).with_extension(id, |e| e.toolbar = Some(shown)));
}
pub fn entries(cx: &App) -> Vec<Entry> { crate::ui_state::get(cx).bars.entries(&defaults(cx)) }
pub(crate) fn legacy_usage_choices(cx: &mut App) -> Vec<Item> {
    let m = crate::accounts::model(cx);
    let mut items = vec![];
    for k in m.read(cx).kinds().into_iter().filter(|k| pitwall_core::usage::readable(&k.id)) {
        items.push(Item::Usage { provider: k.id.clone(), account: None });
        items.extend(m.read(cx).of_kind(&k.id).into_iter().map(|a| Item::Usage { provider: k.id.clone(), account: Some(a.id) }));
    }
    items
}
pub fn usage_choices(cx: &mut App) -> Vec<Item> {
    let model = crate::accounts::model(cx);
    let mut out: Vec<_> = model.read(cx).list.profiles.iter().map(|p| Item::ProfileUsage { profile: Some(p.id.clone()) }).collect();
    out.push(Item::ProfileUsage { profile: None });
    out
}

/// Native settings controls, shared by every window through UiStore.
pub fn editor(t: &crate::theme::Theme, cx: &mut App) -> gpui::Div {
    let choices = usage_choices(cx);
    editor_with_choices(t, choices, cx)
}
fn editor_with_choices(t: &crate::theme::Theme, choices: Vec<Item>, cx: &mut App) -> gpui::Div {
    let mut col = div().flex().flex_col().gap(px(8.)).child(div().text_size(px(13.)).child("Top and bottom bars"))
        .child(crate::kit::hint("Choose where items appear. Use the arrows to change their order. Window and space controls stay at the top.", t));
    let defaults = defaults(cx);
    for (i, e) in entries(cx).into_iter().enumerate() {
        let label = e.item.label(cx);
        let mut row = div().flex().flex_wrap().items_center().gap(px(6.)).child(div().flex_1().min_w(px(120.)).child(crate::kit::one_line(label)));
        for (j, place) in Place::ALL.into_iter().enumerate() {
            let item = e.item.clone();
            row = row.child(control(format!("bar-place-{i}-{j}"), place.label(), e.place == place, t).on_click(move |_, _, cx| set(cx, item.clone(), place)));
        }
        for (j, earlier) in [true, false].into_iter().enumerate() {
            let item = e.item.clone(); let defaults = defaults.clone();
            row = row.child(control(format!("bar-order-{i}-{j}"), if earlier { "↑" } else { "↓" }, false, t).on_click(move |_, _, cx| crate::ui_state::update(cx, |s| s.bars.shift(&item, &defaults, earlier))));
        }
        if e.item.is_usage() {
            let item = e.item;
            row = row.child(control(format!("bar-remove-{i}"), "Remove", false, t).on_click(move |_, _, cx| crate::ui_state::update(cx, |s| s.bars.0.retain(|e| e.item != item))));
        }
        col = col.child(row);
    }
    col = col.child(div().text_size(px(12.)).child("Add profile usage"));
    for (i, item) in choices.into_iter().enumerate() {
        if crate::ui_state::get(cx).bars.0.iter().any(|e| e.item == item) {continue;}
        let label = item.label(cx);
        col = col.child(control(format!("bar-add-{i}"), label, false, t).on_click(move |_, _, cx| set(cx, item.clone(), Place::Bottom)));
    }
    let capture = crate::ui_state::get(cx).claude_plan_limits;
    col = col.child(div().text_size(px(12.)).child("Claude plan limits"));
    if cfg!(windows) {
        col = col.child(crate::kit::hint("Claude plan capture is currently available on macOS and Linux. Recorded token totals and Codex limits remain available here.", t));
    } else {
        col = col.child(crate::kit::hint("Opt in to capture Claude’s reported 5h and weekly limits for new or restarted local agents. Existing custom status lines are preserved and capture is skipped. Claude may hide some footer hints while capture is on. Data appears after the first response; token totals remain separate.", t))
            .child(control("bar-capture".into(), if capture {"Disable capture"} else {"Enable capture"}, capture, t).on_click(|_, _, cx| crate::ui_state::update(cx, |s| s.claude_plan_limits = !s.claude_plan_limits)));
    }

    col.child(control("bar-reset".into(), "Restore defaults", false, t).on_click(|_, _, cx| crate::ui_state::update(cx, |s| s.bars = Layout::default())))
}
fn control(id: String, text: impl Into<SharedString>, on: bool, t: &crate::theme::Theme) -> gpui::Stateful<gpui::Div> {
    div().id(SharedString::from(id.clone())).debug_selector(move || id.clone()).px(px(7.)).py(px(3.)).rounded(px(4.)).border_1().border_color(if on {t.focus} else {t.line}).bg(if on {t.surface_3} else {t.surface}).text_size(px(12.)).cursor_pointer().child(text.into())
}

pub fn usage_summary(u: Option<&pitwall_core::usage::Usage>, fallback: &str, now: u64) -> String {
    let Some(u) = u.filter(|u| !u.limits.is_empty()) else { return fallback.into() };
    let windows: Vec<_> = u.limits.iter().filter(|l| l.used_percent.is_finite()).map(|l| {
        let window = match l.window_minutes { 300 => "5h".into(), 10080 => "7d".into(), m if m % 60 == 0 => format!("{}h", m / 60), m => format!("{m}min") };
        format!("{window} {:.0}% used", l.used_percent)
    }).collect();
    format!("{}{}", windows.join(" · "), if u.limits_at.is_none_or(|at| now.saturating_sub(at) > 3_600_000) {" · stale"} else {""})
}

pub fn usage_text(u: Option<&pitwall_core::usage::Usage>, reading: bool, now: u64) -> (String, String) {
    use pitwall_core::usage::short;
    let Some(u) = u else { return (if reading {"Loading usage…"} else {"Usage unavailable"}.into(), "Usage comes from this tool’s local records. No account limits have been inferred.".into()); };
    let tokens = format!("{} tokens / 5h · {} / 24h · {} / 7d", short(u.last_5h.total()), short(u.last_24h.total()), short(u.last_7d.total()));
    let mut windows = vec![];
    for l in &u.limits {
        if !l.used_percent.is_finite() {continue;}
        let name = match l.window_minutes {300 => "5h".into(), 10080 => "7d".into(), m if m%60 == 0 => format!("{}h", m/60), m => format!("{m}min")};
        let reset = l.resets_at.map(|r| if r <= now {" · awaiting reset update".into()} else {format!(" · resets in {}m", (r-now).div_ceil(60_000))}).unwrap_or_default();
        windows.push(format!("{name} {:.0}% used{reset}", l.used_percent));
    }
    let stale = !windows.is_empty() && u.limits_at.is_none_or(|at| now.saturating_sub(at) > 3_600_000);
    let text = if windows.is_empty() {format!("{tokens} · limits unavailable")} else {format!("{}{}", windows.join(" · "), if stale {" · stale"} else {""})};
    (text, format!("{tokens}. Limits are the tool’s last recorded values; token totals are not a plan allowance.{}", if stale {" Limits have not been updated in over an hour."} else {""}))
}

#[cfg(test)]
mod tests;

pub(crate) mod cli;
pub(crate) mod usage;
