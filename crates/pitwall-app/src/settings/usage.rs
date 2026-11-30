//! Combined recorded account usage and its Standard API token-cost equivalent.
use gpui::{div, prelude::*, px, Context, Div, SharedString};
use pitwall_core::usage::{pricing, report::Window, short, Period};
use super::{view::SettingsView, widgets::Ui};
use crate::kit::BtnKind;

fn dollars(window: Window) -> String {
    if window.unpriced_tokens > 0 && window.unpriced_tokens == window.tokens.total() { return "Unpriced".into(); }
    let value = if window.cost_usd > 0. && window.cost_usd < 0.01 { "<$0.01".into() } else { format!("${:.2}", window.cost_usd) };
    if window.unpriced_tokens > 0 { format!("At least {value}") } else { value }
}

impl SettingsView {
    pub(super) fn usage_section(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let t = &ui.t;
        let model = crate::accounts::model(cx);
        let report = model.update(cx, |m, cx| m.usage_report(false, cx));
        let loading = model.read(cx).usage_loading();
        let live = model.read(cx).live();
        let period = self.accounts.usage_period;
        let refresh = crate::kit::text_button("account-usage-refresh", if loading { "Reading…" } else { "Refresh" }, BtnKind::GhostSm, loading || !live, t)
            .on_click(cx.listener(|_, _, _, cx| { crate::accounts::model(cx).update(cx, |m, cx| { m.usage_report(true, cx); }); }));
        let mut section = div().debug_selector(|| "account-usage-summary".into()).flex().flex_col().gap(px(12.))
            .child(div().flex().items_center().gap(px(8.)).child(div().flex_1().font_weight(crate::kit::WEIGHT_550).child("Combined usage")).child(refresh))
            .child(crate::kit::muted("Across Claude Code and Codex logins on this computer. Counts input, output and cached tokens recorded by the tools.", t));
        let choices = [(Period::FiveHours, "5 hours"), (Period::Day, "24 hours"), (Period::Week, "7 days")];
        section = section.child(div().flex().flex_wrap().gap(px(5.)).children(choices.into_iter().enumerate().map(|(i, (value, label))| {
            let id = format!("account-usage-period-{i}");
            crate::kit::text_button(SharedString::from(id.clone()), label, if value == period { BtnKind::Small } else { BtnKind::GhostSm }, false, t)
                .debug_selector(move || id).on_click(cx.listener(move |v, _, _, cx| { v.accounts.usage_period = value; cx.notify(); }))
        })));
        let Some(report) = report else {
            return section.child(crate::kit::hint(if loading { "Reading recorded usage…" } else { "Usage is available while Pitwall's engine is running." }, t));
        };
        let total = report.windows[period.index()];
        let metric = |selector: &'static str, label: &str, value: String| div().debug_selector(move || selector.into())
            .flex_1().min_w(px(180.)).p(px(12.)).rounded(px(8.)).border_1().border_color(t.line).bg(t.surface_2).flex().flex_col().gap(px(4.))
            .child(crate::kit::muted(label.to_string(), t)).child(div().text_size(px(22.)).font_weight(crate::kit::WEIGHT_550).child(value));
        section = section.child(div().flex().flex_wrap().gap(px(10.))
            .child(metric("account-usage-total", "Total tokens", short(total.tokens.total())))
            .child(metric("account-usage-cost", "API equivalent · USD", dollars(total))));
        if total.unpriced_tokens > 0 {
            section = section.child(div().debug_selector(|| "account-usage-unpriced".into()).text_size(px(12.)).text_color(t.amber)
                .child(format!("{} tokens have no known model or published rate. They are included in usage and excluded from the cost estimate.", short(total.unpriced_tokens))));
        }
        let mut models: Vec<_> = report.models.iter().filter(|m| m.windows[period.index()].tokens.total() > 0).collect();
        models.sort_by_key(|m| std::cmp::Reverse(m.windows[period.index()].tokens.total()));
        if models.is_empty() { section = section.child(crate::kit::hint("No recorded usage in this period.", t)); }
        for (i, model) in models.into_iter().enumerate() {
            let used = model.windows[period.index()];
            let provider = if model.provider == "codex" { "Codex" } else { "Claude Code" };
            let name = model.model.as_deref().unwrap_or("Model not recorded");
            section = section.child(div().debug_selector(move || format!("account-usage-model-{i}"))
                .flex().flex_col().gap(px(4.)).py(px(8.)).border_b_1().border_color(t.line)
                .child(div().flex().items_start().gap(px(8.))
                    .child(div().flex_1().min_w_0().child(name.to_string()).child(crate::kit::hint(provider, t)))
                    .child(div().flex_none().text_color(t.text_2).child(dollars(used))))
                .child(div().text_size(px(12.)).text_color(t.text_3).child(format!("{} input · {} output · {} cache read · {} cache write",
                    short(used.tokens.input), short(used.tokens.output), short(used.tokens.cache_read), short(used.tokens.cache_write)))));
        }
        section = section.child(crate::kit::hint("Estimated Standard API token cost, not subscription charges or an invoice. Includes recorded caching and long-context rates; excludes tool fees, taxes, regional and speed-tier adjustments. Unspecified cache writes use the default retention rate.", t));
        section.child(div().flex().flex_wrap().items_center().gap(px(8.)).text_size(px(11.)).text_color(t.text_3)
            .child(format!("Rates checked {}", pricing::CHECKED))
            .child(crate::kit::text_button("usage-openai-rates", "OpenAI rates", BtnKind::Link, false, t).on_click(|_, _, cx| cx.open_url(pricing::OPENAI_URL)))
            .child(crate::kit::text_button("usage-claude-rates", "Claude rates", BtnKind::Link, false, t).on_click(|_, _, cx| cx.open_url(pricing::CLAUDE_URL))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwall_core::usage::{report::ModelUsage, Tokens, UsageReport};
    use gpui::TestAppContext;

    #[test]
    fn cost_labels_distinguish_partial_unpriced_and_small_estimates() {
        let tokens = Tokens { input: 100, ..Default::default() };
        assert_eq!(dollars(Window { tokens, cost_usd: 1.25, unpriced_tokens: 20 }), "At least $1.25");
        assert_eq!(dollars(Window { tokens, cost_usd: 0., unpriced_tokens: 100 }), "Unpriced");
        assert_eq!(dollars(Window { tokens, cost_usd: 0.001, unpriced_tokens: 0 }), "<$0.01");
    }

    #[gpui::test]
    fn accounts_summary_shows_coverage_and_switches_periods(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::kit::init(cx);
            crate::ui_state::init(None, cx);
            cx.set_global(crate::theme::Theme::dark());
            super::super::data::set_page(cx, pitwall_proto::settings::Page::Accounts);
            let mut report = UsageReport::default();
            report.windows[1] = Window { tokens: Tokens { input: 100, ..Default::default() }, cost_usd: 0.002, unpriced_tokens: 20 };
            report.windows[2] = Window { tokens: Tokens { input: 500, ..Default::default() }, cost_usd: 0.01, unpriced_tokens: 0 };
            report.models.push(ModelUsage { provider: "codex".into(), model: Some("gpt-6.1-sol".into()), windows: report.windows });
            crate::accounts::model(cx).update(cx, |m, _| m.fixture_usage_report(report));
        });
        let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
        cx.simulate_resize(gpui::size(px(800.), px(700.)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("account-usage-summary").is_some());
        assert!(cx.debug_bounds("account-usage-unpriced").is_some());
        let week = cx.debug_bounds("account-usage-period-2").unwrap();
        cx.simulate_click(week.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.accounts.usage_period), Period::Week);
        assert!(cx.debug_bounds("account-usage-unpriced").is_none(), "coverage updates with the period");
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
#[ignore]
fn usage_shots() {
    use gpui::{AppContext, HeadlessAppContext};
    use pitwall_core::usage::{report::ModelUsage, Tokens, UsageReport};
    use std::sync::Arc;
    let Ok(out) = std::env::var("PITWALL_USAGE_SHOTS") else { return };
    std::fs::create_dir_all(&out).unwrap();
    struct Shell(gpui::AnyView);
    impl gpui::Render for Shell {
        fn render(&mut self, _: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::theme::theme(cx);
            div().size_full().flex().flex_col().bg(t.bg).text_color(t.text).child(self.0.clone())
        }
    }
    let mut cx = HeadlessAppContext::with_platform(Arc::new(gpui_apple::AppleTextSystem::new()), Arc::new(crate::kit::Assets), gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        cx.set_global(crate::theme::Theme::dark());
        super::data::set_page(cx, pitwall_proto::settings::Page::Accounts);
        let mut report = UsageReport::default();
        for (provider, model, tokens, cost, unpriced) in [
            ("codex", Some("gpt-6.1-sol"), Tokens { input: 1_200_000, output: 240_000, cache_read: 9_800_000, cache_write: 0 }, 5.78, 0),
            ("claude", Some("claude-sonnet-4-6"), Tokens { input: 800_000, output: 120_000, cache_read: 6_000_000, cache_write: 400_000 }, 7.5, 0),
            ("codex", None, Tokens { input: 150_000, output: 20_000, ..Default::default() }, 0., 170_000),
        ] {
            let window = Window { tokens, cost_usd: cost, unpriced_tokens: unpriced };
            report.windows[1].tokens.input += tokens.input;
            report.windows[1].tokens.output += tokens.output;
            report.windows[1].tokens.cache_read += tokens.cache_read;
            report.windows[1].tokens.cache_write += tokens.cache_write;
            report.windows[1].cost_usd += cost;
            report.windows[1].unpriced_tokens += unpriced;
            report.models.push(ModelUsage { provider: provider.into(), model: model.map(String::from), windows: [window; 3] });
        }
        crate::accounts::model(cx).update(cx, |m, _| m.fixture_usage_report(report));
    });
    for width in [480., 960.] {
        let win = cx.open_window(gpui::size(px(width), px(920.)), |_, cx| {
            let view = cx.new(|cx| {
                let mut view = SettingsView::new(true, cx);
                view.set_tiled(true, cx);
                view
            });
            cx.new(|_| Shell(view.into()))
        }).unwrap();
        for (name, light) in [("dark", false), ("light", true)] {
            cx.update(|cx| cx.set_global(if light { crate::theme::Theme::light() } else { crate::theme::Theme::dark() }));
            cx.run_until_parked();
            for _ in 0..2 {
                cx.update_window(win.into(), |_, window, _| window.refresh()).unwrap();
                cx.run_until_parked();
            }
            cx.capture_screenshot(win.into()).unwrap().save(std::path::Path::new(&out).join(format!("usage-{width}-{name}.png"))).unwrap();
        }
    }
}
