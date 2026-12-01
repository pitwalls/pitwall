//! CLI changes run against the current UiStore, on its owning thread.
use super::{Entry, Item, Layout, Place};
use gpui::App;
use pitwall_proto::bars::{BarItemView, BarPlace, BarUsageChoice, BarsChange, BarsRequest, BarsView};

fn id(item: &Item) -> String {
    match item {
        Item::Search => "search".into(), Item::Counts => "counts".into(),
        Item::Status => "status".into(), Item::Engineer => "engineer".into(),
        Item::Review => "review".into(), Item::Wall => "wall".into(), Item::Settings => "settings".into(),
        Item::Extension { id } => format!("extension:{id}"),
        Item::ProfileUsage { profile } => format!("usage:profile:{}", profile.as_deref().unwrap_or("default")),
        Item::Usage { provider, account: None } => format!("usage:{provider}"),
        Item::Usage { provider, account: Some(account) } => format!("usage:{provider}:{account}"),
    }
}
fn place(p: BarPlace) -> Place {
    match p { BarPlace::Top => Place::Top, BarPlace::Bottom => Place::Bottom, BarPlace::Hidden => Place::Hidden }
}
fn shown(p: Place) -> BarPlace {
    match p { Place::Top => BarPlace::Top, Place::Bottom => BarPlace::Bottom, Place::Hidden => BarPlace::Hidden }
}

fn changed(current: &Layout, defaults: &[Entry], choices: &[Item], change: BarsChange) -> Result<Layout, String> {
    if matches!(change, BarsChange::Reset {}) { return Ok(Layout::default()); }
    let mut entries = current.entries(defaults);
    match change {
        BarsChange::Set { item, place: to, before, after } => {
            if before.is_some() && after.is_some() { return Err("Use either --before or --after".into()); }
            let i = entries.iter().position(|e| id(&e.item) == item).ok_or_else(|| format!("Unknown bar item {item:?}; use pitwall bars list"))?;
            let to = place(to);
            if let Some(anchor) = before.as_ref().or(after.as_ref()) {
                if anchor == &item { return Err("An item cannot be ordered relative to itself".into()); }
                let other = entries.iter().find(|e| id(&e.item) == *anchor).ok_or_else(|| format!("Unknown ordering item {anchor:?}; use pitwall bars list"))?;
                if to == Place::Hidden || other.place != to { return Err("The ordering item must be in the requested visible bar".into()); }
                let mut entry = entries.remove(i);
                entry.place = to;
                let at = entries.iter().position(|e| id(&e.item) == *anchor).unwrap();
                entries.insert(at + usize::from(after.is_some()), entry);
            } else {
                entries[i].place = to;
            }
        }
        BarsChange::AddUsage { item, place: to } => {
            let choice = choices.iter().find(|c| id(c) == item).ok_or_else(|| format!("Unknown usage choice {item:?}; use usageChoices from pitwall bars list"))?;
            if let Some(entry) = entries.iter_mut().find(|e| &e.item == choice) {
                entry.place = place(to);
            } else {
                entries.push(Entry { item: choice.clone(), place: place(to) });
            }
        }
        BarsChange::RemoveUsage { item } => {
            let i = entries.iter().position(|e| id(&e.item) == item).ok_or_else(|| format!("Unknown bar item {item:?}; use pitwall bars list"))?;
            if !entries[i].item.is_usage() { return Err("Only usage widgets can be removed; hide built-in and extension items instead".into()); }
            entries.remove(i);
        }
        BarsChange::Reset {} => unreachable!(),
    }
    Ok(Layout(entries))
}

pub(crate) fn request(request: BarsRequest, cx: &mut App) -> Result<BarsView, String> {
    let defaults = super::defaults(cx);
    let choices = super::usage_choices(cx);
    let mut accepted = choices.clone();
    accepted.extend(super::legacy_usage_choices(cx));
    if let BarsRequest::Change(change) = request {
        let current = crate::ui_state::get(cx).bars;
        let reset = matches!(&change, BarsChange::Reset {});
        let extension = match &change {
            BarsChange::Set { item, .. } => current.entries(&defaults).into_iter().find(|e| id(&e.item) == *item)
                .and_then(|e| if let Item::Extension { id } = e.item { Some(id) } else { None }),
            _ => None,
        };
        let layout = changed(&current, &defaults, &accepted, change)?;
        crate::ui_state::update(cx, |ui| ui.bars = layout);
        // Match the editor: close only the extension whose button moved.
        if reset || extension.is_some() {
            cx.defer(move |cx| crate::windows::each_screen(cx, move |s, cx| s.close_toolbar_popover(extension.as_deref(), cx)));
        }
    }
    let entries = super::entries(cx);
    let (mut top, mut bottom) = (0, 0);
    let items = entries.iter().map(|e| {
        let position = match e.place {
            Place::Top => { let n = top; top += 1; Some(n) }
            Place::Bottom => { let n = bottom; bottom += 1; Some(n) }
            Place::Hidden => None,
        };
        BarItemView { id: id(&e.item), label: e.item.label(cx), place: shown(e.place), position, removable: e.item.is_usage() }
    }).collect();
    let usage_choices = choices.iter().map(|item| BarUsageChoice {
        id: id(item), label: item.label(cx), added: entries.iter().any(|e| &e.item == item),
    }).collect();
    Ok(BarsView { items, usage_choices })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn defaults() -> Vec<Entry> {
        vec![Entry { item: Item::Engineer, place: Place::Top }, Entry { item: Item::Settings, place: Place::Top }, Entry { item: Item::Status, place: Place::Bottom }]
    }
    #[test]
    fn changes_are_atomic_preserve_other_items_and_order_within_the_target_bar() {
        let d = defaults();
        let usage = Item::Usage { provider: "codex".into(), account: Some("work".into()) };
        let choices = [usage.clone()];
        let original = Layout::default();
        let moved = changed(&original, &d, &choices, BarsChange::Set { item:"engineer".into(), place:BarPlace::Bottom, before:Some("status".into()), after:None }).unwrap();
        assert_eq!(moved.0.iter().filter(|e| e.place == Place::Bottom).map(|e| id(&e.item)).collect::<Vec<_>>(), ["engineer", "status"]);
        assert_eq!(moved.place(&Item::Settings, Place::Hidden), Place::Top);
        let added = changed(&moved, &d, &choices, BarsChange::AddUsage { item:id(&usage), place:BarPlace::Top }).unwrap();
        assert_eq!(added.place(&usage, Place::Hidden), Place::Top);
        let removed = changed(&added, &d, &choices, BarsChange::RemoveUsage { item:id(&usage) }).unwrap();
        assert!(!removed.0.iter().any(|e| e.item == usage));
        for bad in [
            BarsChange::Set { item:"engineer".into(), place:BarPlace::Top, before:Some("status".into()), after:None },
            BarsChange::Set { item:"missing".into(), place:BarPlace::Hidden, before:None, after:None },
            BarsChange::RemoveUsage { item:"settings".into() },
            BarsChange::AddUsage { item:"usage:codex:missing-account".into(), place:BarPlace::Bottom },
        ] { assert!(changed(&added, &d, &choices, bad).is_err()); }
        assert_eq!(changed(&added, &d, &choices, BarsChange::Reset {}).unwrap(), Layout::default());
    }

    #[test]
    fn profile_widgets_keep_stable_ids_and_preserve_legacy_placement() {
        let legacy = Item::Usage { provider: "codex".into(), account: Some("work".into()) };
        let profile = Item::ProfileUsage { profile: Some("profile-work".into()) };
        let own = Item::ProfileUsage { profile: None };
        assert_eq!(id(&legacy), "usage:codex:work");
        assert_eq!(id(&profile), "usage:profile:profile-work");
        assert_eq!(id(&own), "usage:profile:default");
        let current = Layout(vec![Entry { item: legacy.clone(), place: Place::Hidden }]);
        let choices = [profile.clone(), own, legacy.clone()];
        let added = changed(&current, &defaults(), &choices, BarsChange::AddUsage { item: id(&profile), place: BarPlace::Bottom }).unwrap();
        let moved = changed(&added, &defaults(), &choices, BarsChange::Set {
            item: id(&profile), place: BarPlace::Top, before: Some("settings".into()), after: None,
        }).unwrap();
        assert_eq!(moved.place(&legacy, Place::Bottom), Place::Hidden);
        let visible: Vec<_> = moved.0.iter().filter(|e| e.place == Place::Top).map(|e| id(&e.item)).collect();
        assert_eq!(visible, ["engineer", "usage:profile:profile-work", "settings"]);
        let saved = serde_json::to_string(&moved).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&saved).unwrap(), moved);
        // A removed profile can still be hidden or removed from an old layout.
        let removed = changed(&moved, &defaults(), &[], BarsChange::RemoveUsage { item: id(&profile) }).unwrap();
        assert!(!removed.0.iter().any(|e| e.item == profile));
        assert_eq!(removed.place(&legacy, Place::Bottom), Place::Hidden);
        assert!(changed(&removed, &defaults(), &[], BarsChange::AddUsage { item: id(&profile), place: BarPlace::Top }).is_err());
    }
}
