//! Fresh CLI terminal placement. No focus changes for same-window tasks.
use crate::main_screen::{tree::Side, workspace::UiState};
use gpui::App;
use pitwall_proto::{code, ErrorBody, TerminalShow, TerminalTarget, ViewerPlace};

fn missing(message: &str) -> ErrorBody {
    ErrorBody::new(code::NOT_FOUND, message)
}

pub(crate) fn target(
    anchor: Option<&str>,
    place: ViewerPlace,
    cx: &mut App,
) -> Result<TerminalTarget, ErrorBody> {
    let (window, handle) = match anchor {
        Some(id) => crate::windows::showing(id, cx).ok_or_else(|| {
            missing("No open Pitwall window shows the anchor terminal. Nothing was started.")
        })?,
        None if place == ViewerPlace::Window => crate::windows::frames_front_to_back(cx)
            .into_iter()
            .next()
            .map(|(label, handle, _)| (label, handle))
            .ok_or_else(|| missing("No Pitwall window is open"))?,
        None => return Err(ErrorBody::new(
            code::BAD_PARAMS,
            "Say --of AGENT (or run inside a Pitwall terminal) to place a terminal alongside it",
        )),
    };
    let ui = crate::ui_state::get(cx);
    let (space, pane) = match anchor {
        Some(id) => ui
            .spaces
            .iter()
            .filter(|sp| ui.window_of_space(&sp.id) == window)
            .find_map(|sp| sp.layout.find_by_agent(id).map(|p| (sp.id.clone(), p.id)))
            .ok_or_else(|| missing("Anchor terminal is no longer placed"))?,
        None => handle
            .update(cx, |view, _, cx| {
                view.screen()
                    .and_then(|s| s.read(cx).current_space())
                    .map(|sp| (sp.id, sp.layout.leaves()[0].id.clone()))
            })
            .ok()
            .flatten()
            .ok_or_else(|| missing("No terminal space is open"))?,
    };
    Ok(TerminalTarget {
        window,
        space,
        pane,
        anchor: anchor.map(str::to_string),
        place,
    })
}

/// Pure placement check prevents a stale approval from replacing a different tile.
fn place(ui: UiState, target: &TerminalTarget, id: &str) -> Result<UiState, ErrorBody> {
    let sp = ui
        .space(&target.space)
        .ok_or_else(|| missing("The target space closed"))?;
    if ui.window_of_space(&target.space) != target.window
        || sp
            .layout
            .find_pane(&target.pane)
            .and_then(|p| p.agent_id)
            .as_deref()
            != target.anchor.as_deref()
    {
        return Err(missing(
            "The anchor terminal moved; the new task was not placed",
        ));
    }
    let focused = sp.focused_pane_id.clone();
    let side = match target.place {
        ViewerPlace::Left => Some(Side::Left),
        ViewerPlace::Above => Some(Side::Top),
        ViewerPlace::Below => Some(Side::Bottom),
        ViewerPlace::Replace => None,
        _ => Some(Side::Right),
    };
    let mut next = ui.place_agent(&target.space, id, Some(&target.pane), side);
    if let Some(pane) = focused {
        next = next.focus_pane(&target.space, &pane);
    }
    Ok(next)
}

pub(crate) fn show(req: &TerminalShow, cx: &mut App) -> Result<String, ErrorBody> {
    let t = &req.target;
    let handle = crate::windows::main_window(&t.window, cx)
        .ok_or_else(|| missing("The target window closed; the task still exists"))?;
    // Patch the new view before publishing the layout, so its first render
    // has a terminal even when the engine event is still in flight.
    if let Some(store) = cx
        .try_global::<crate::agents::StoreHandle>()
        .map(|h| h.0.clone())
    {
        let view = req.agent.clone();
        store.update(cx, |s, cx| {
            if !s.agents.iter().any(|a| a.id == view.id) {
                s.agents.push(view);
                cx.notify();
            }
        });
    }
    if t.place == ViewerPlace::Window {
        let mut space = String::new();
        crate::ui_state::update(cx, |ui| {
            let (next, id) = ui.clone().create_custom_space(&t.window);
            space = id;
            *ui = next.rename_space(&space, &req.agent.name).place_agent(
                &space,
                &req.agent.id,
                None,
                None,
            );
        });
        return crate::windows::terminal_window(&space, &t.window, cx)
            .ok_or_else(|| missing("Couldn't open the terminal window; the task still exists"));
    }
    let next = place(crate::ui_state::get(cx), t, &req.agent.id)?;
    crate::ui_state::update(cx, |ui| *ui = next);
    let space = t.space.clone();
    handle
        .update(cx, |view, _, cx| {
            if let Some(screen) = view.screen() {
                screen.update(cx, |s, cx| s.show_space(&space, cx));
            }
        })
        .map_err(|_| missing("The target window closed; the task still exists"))?;
    Ok(t.window.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_placement_uses_exact_anchor_window_and_keeps_keyboard_pane() {
        let (ui, first) = UiState::default().create_custom_space("main");
        let ui = ui.place_agent(&first, "other", None, None);
        let (ui, second) = ui.create_custom_space("second");
        let ui = ui.place_agent(&second, "caller", None, None);
        let pane = ui.locate("caller").unwrap().pane_id;
        for side in [
            ViewerPlace::Left,
            ViewerPlace::Right,
            ViewerPlace::Above,
            ViewerPlace::Below,
            ViewerPlace::Replace,
        ] {
            let t = TerminalTarget {
                window: "second".into(),
                space: second.clone(),
                pane: pane.clone(),
                anchor: Some("caller".into()),
                place: side,
            };
            let placed = place(ui.clone(), &t, "fresh-task").unwrap();
            let loc = placed.locate("fresh-task").unwrap();
            assert_eq!(
                (loc.window.as_str(), loc.space_id.as_str()),
                ("second", second.as_str())
            );
            assert_eq!(
                placed.space(&second).unwrap().focused_pane_id.as_deref(),
                Some(pane.as_str())
            );
            assert_eq!(placed.locate("other").unwrap().window, "main");
            assert_eq!(
                placed.locate("caller").is_none(),
                side == ViewerPlace::Replace
            );
            if side != ViewerPlace::Replace {
                let leaves = placed.space(&second).unwrap().layout.leaves();
                let task = leaves
                    .iter()
                    .position(|p| p.agent_id.as_deref() == Some("fresh-task"))
                    .unwrap();
                let caller = leaves
                    .iter()
                    .position(|p| p.agent_id.as_deref() == Some("caller"))
                    .unwrap();
                assert_eq!(
                    task < caller,
                    matches!(side, ViewerPlace::Left | ViewerPlace::Above)
                );
            }
        }
        let t = TerminalTarget {
            window: "second".into(),
            space: second,
            pane,
            anchor: Some("moved-agent".into()),
            place: ViewerPlace::Replace,
        };
        assert!(
            place(ui, &t, "fresh-task").is_err(),
            "a stale approval never replaces another terminal"
        );
    }
}
