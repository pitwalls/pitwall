//! Shared top/bottom rendering for the user's selected bar items.
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, MouseButton};
use super::{MainScreen, Breakpoint, Route, ScreenEvent};
use crate::bars::{Item, Place};
use crate::theme::{Theme, RADIUS};
use crate::kit::{HoverText, icon_btn, icon_btn_state, kbd, tooltip};
use crate::menu::OpenSettings;
use pitwall_proto::Status;
impl MainScreen {
    pub(super) fn render_bar_items(&mut self, place: Place, t: &Theme, bp: Breakpoint, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        for entry in crate::bars::entries(cx).into_iter().filter(|e| e.place == place) {
            let item = entry.item.clone();
            let el = match &entry.item {
                Item::Status => Some(div().w_full().min_w_0().when(place == Place::Top, |d| d.max_w(px(420.))).child(self.render_agent_status(t, bp, cx)).into_any_element()),
                Item::Extension { id } => self.render_toolbar_items_at(t, place, Some(id), cx),
                Item::Usage {provider, account} => {
                    let model = crate::accounts::model(cx);
                    let u = model.update(cx, |m, cx| m.usage(provider, account.as_deref(), false, cx));
                    let reading = model.read(cx).usage_loading();
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                    let (text, mut tip) = crate::bars::usage_text(u.as_ref(), reading, now);
                    if provider == "claude" && u.as_ref().is_none_or(|u| u.limits.is_empty()) {
                        tip.push_str(" Enable Claude plan capture in Settings → Appearance, then restart the local agent and wait for its first response. Existing custom status lines are preserved; capture is skipped when one is configured. Capture is available on macOS and Linux.");
                    }
                    let label = entry.item.label(cx);
                    let summary = crate::bars::usage_summary(u.as_ref(), &text, now);
                    Some(div().id(format!("bar-usage-{provider}-{}", account.as_deref().unwrap_or("default"))).max_w(px(420.)).min_w_0().overflow_hidden().text_size(px(11.5)).text_color(t.text_2).tooltip(tooltip(format!("{label}: {text}. {tip}"))).child(crate::kit::one_line(format!("{}: {summary}", label.trim_end_matches(" usage")))).into_any_element())
                },
                item => self.bar_builtin(item, t, bp, cx),
            };
            if let Some(el) = el {
                out.push(div().id(format!("bar-item-{item:?}")).flex().items_center().min_w_0().when(item == Item::Status, |d| d.flex_1()).on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation(); s.bar_item_menu(item.clone(), e.position, window, cx);
                })).child(el).into_any_element());
            }
        }
        out
    }
    pub(super) fn bar_item_menu(&mut self, item: Item, at: gpui::Point<gpui::Pixels>, window: &mut gpui::Window, cx: &mut Context<Self>) {
        use super::menu::MenuItem;
        let mut rows = vec![];
        for place in Place::ALL {
            let item = item.clone();
            rows.push(MenuItem::new("layout", &format!("Move to {}", place.label()), move |_, _, cx| crate::bars::set(cx, item.clone(), place)));
        }
        for earlier in [true, false] {
            let item = item.clone();
            rows.push(MenuItem::new("arrow-up", if earlier {"Move earlier"} else {"Move later"}, move |_, _, cx| {let defaults=crate::bars::defaults(cx); crate::ui_state::update(cx, |s| s.bars.shift(&item, &defaults, earlier));}));
        }
        rows.push(MenuItem::new("gear", "Customize bars…", |_, w, cx| {
            crate::settings::data::set_page(cx, pitwall_proto::settings::Page::Appearance);
            w.dispatch_action(Box::new(OpenSettings), cx);
        }));
        self.open_menu(at, rows, window, cx);
    }
    fn bar_builtin(&mut self, item: &Item, t: &Theme, bp: Breakpoint, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agents = self.ordered(cx);
        let compact = bp.compact();
        let count = |s: Status| agents.iter().filter(|a| a.status == s).count();
        let (working, done, blocked) = (count(Status::Working), count(Status::Done), count(Status::Blocked));
        let engineer_focused = self.focused_agent_id().is_some_and(|id| agents.iter().any(|a| a.id == id && a.engineer));
        let lit = |on: bool| Some(on);
        let keys = crate::kit::keys;
        let counts = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .mx(px(4.))
            .text_size(px(11.5))
            .font_family(crate::kit::MONO_FONT)
            .when(!agents.is_empty(), |d| {
                d.child(super::topbar::count_pill(
                    "◐",
                    t.green,
                    working,
                    "working",
                    compact,
                    false,
                    t,
                    "Agents working",
                ))
            })
            .when(done > 0, |d| {
                d.child(super::topbar::count_pill(
                    "⚑",
                    t.flag,
                    done,
                    "done",
                    compact,
                    false,
                    t,
                    "Finished, not looked at yet",
                ))
            })
            .when(blocked > 0, |d| {
                d.child(super::topbar::count_pill(
                    "▲",
                    t.amber,
                    blocked,
                    "needs you",
                    compact,
                    true,
                    t,
                    "Waiting on you",
                ))
            });

        Some(match item {
            Item::Search => (div()
                    .id("tb-search")
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(28.))
                    .pl(px(9.))
                    .pr(px(6.))
                    .rounded(if t.is_glass() { px(999.) } else { RADIUS })
                    .border_1()
                    .border_color(t.line)
                    .bg(t.bg)
                    .text_size(px(12.))
                    .text_color(t.text_3)
                    .cursor_pointer()
                    .hover_text(t.text_2, |s| s.border_color(t.line_strong))
                    .tooltip(tooltip(keys("Command palette (⌘K)", false)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ScreenEvent::OpenPalette)))
                    .child(crate::kit::icon("search", 14., t.text_3))
                    .when(!compact, |d| d.child("Search"))
                    .child(kbd("⌘K", t))).into_any_element(),
            Item::Counts => (counts).into_any_element(),
            Item::Engineer => (// The Race Engineer (docs/spec/engineer.md): lit while its
                // pane is the focused one.
                icon_btn_state(
                    "tb-engineer",
                    crate::engineer::ICON,
                    "Race Engineer: Pitwall's assistant (setup, agw, spaces, settings)",
                    false,
                    16.,
                    lit(engineer_focused),
                    t,
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_engineer(window, cx)))).into_any_element(),
            Item::Review => (icon_btn_state(
                    "tb-review",
                    "review",
                    keys("Review: what agents changed (⌘R)", false),
                    false,
                    16.,
                    lit(self.route == Route::Review),
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_route(Route::Review, cx)))).into_any_element(),
            Item::Wall => (icon_btn_state(
                    "tb-wall",
                    "wall",
                    keys("Wall: every agent at once (⌘E)", false),
                    false,
                    16.,
                    lit(self.route == Route::Wall),
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_route(Route::Wall, cx)))).into_any_element(),
            Item::Settings => (icon_btn("tb-settings", "gear", "Settings", false, t)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))).into_any_element(),
            _ => return None,
        })
    }
}
