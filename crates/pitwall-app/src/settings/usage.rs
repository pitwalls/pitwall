//! Recorded usage by profile, with provider marks and readable token shares.
use gpui::{div, prelude::*, px, relative, svg, Context, Div, SharedString};
use pitwall_core::usage::{groups::ProfileUsage, pricing, report::{ModelUsage, Window}, short, Period};
use super::{view::SettingsView, widgets::Ui};
use crate::{kit::BtnKind, theme::Theme};

fn dollars(window: Window) -> String {
    if window.unpriced_tokens > 0 && window.unpriced_tokens == window.tokens.total() { return "Unpriced".into(); }
    let value = if window.cost_usd > 0. && window.cost_usd < 0.01 { "<$0.01".into() } else { format!("${:.2}", window.cost_usd) };
    if window.unpriced_tokens > 0 { format!("At least {value}") } else { value }
}

fn cost_headline(window: Window) -> (String, &'static str) {
    let value = dollars(window);
    match value.strip_prefix("At least ") {
        Some(amount) => (amount.to_string(), "At least · partial estimate"),
        None if window.unpriced_tokens > 0 => (value, "Model prices unavailable"),
        None => (value, "Standard API rates"),
    }
}

fn model_label(raw: Option<&str>) -> String {
    let Some(raw) = raw else { return "Model not recorded".into() };
    let base = [9, 11].into_iter().find_map(|n| {
        let cut = raw.len().checked_sub(n)?;
        let suffix = raw.get(cut..)?;
        let digits = suffix.bytes().filter(u8::is_ascii_digit).count();
        (suffix.starts_with('-') && digits == 8 && suffix.bytes().all(|b| b == b'-' || b.is_ascii_digit())).then(|| &raw[..cut])
    }).unwrap_or(raw);
    let mut parts = base.split('-');
    let title = |word: &str| {
        let mut chars = word.chars();
        chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
    };
    let mut out = match parts.next() {
        Some("gpt") => format!("GPT-{}", parts.next().unwrap_or_default()),
        Some("claude") => format!("Claude {}", title(parts.next().unwrap_or_default())),
        _ => return raw.to_string(),
    };
    let mut previous_number = false;
    for part in parts {
        if part.len() == 8 && part.bytes().all(|b| b.is_ascii_digit()) { break; }
        let number = part.bytes().all(|b| b.is_ascii_digit());
        out.push_str(if previous_number && number { "." } else { " " });
        out.push_str(&title(part));
        previous_number = number;
    }
    out
}

fn share(tokens: u64, total: u64) -> f32 {
    if total == 0 { 0. } else { (tokens as f64 / total as f64).clamp(0., 1.) as f32 }
}

fn stat(label: &'static str, value: u64, t: &Theme) -> Div {
    div().flex_1().min_w(px(72.)).flex().flex_col().gap(px(2.))
        .child(div().text_size(px(12.)).text_color(t.text_2).child(label))
        .child(div().text_size(px(14.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text).child(short(value)))
}

fn model_row(model: &ModelUsage, period: Period, total: u64, group: usize, index: usize, t: &Theme) -> Div {
    let used = model.windows[period.index()];
    let fraction = share(used.tokens.total(), total);
    let claude = model.provider == "claude";
    let color = if claude { gpui::rgb(0xd97757).into() } else { t.green };
    let provider = if claude { "Claude Code" } else { "Codex" };
    let asset = if claude { "logos/claude.svg" } else { "logos/codex.svg" };
    div().debug_selector(move || format!("profile-usage-model-{group}-{index}"))
        .flex().flex_col().gap(px(10.)).pt(px(14.)).border_t_1().border_color(t.line)
        .child(div().flex().items_start().gap(px(10.))
            .child(div().size(px(34.)).flex_none().rounded(px(8.)).bg(t.surface_3).flex().items_center().justify_center()
                .child(svg().path(asset).size(px(23.)).text_color(if claude { color } else { t.text })))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                .child(div().id(SharedString::from(format!("profile-usage-model-name-{group}-{index}")))
                    .text_size(px(14.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text)
                    .child(model_label(model.model.as_deref()))
                    .tooltip(crate::kit::tooltip(model.model.clone().unwrap_or_else(|| "The tool did not record a model name".into()))))
                .child(div().text_size(px(12.)).text_color(t.text_2).child(provider)))
            .child(div().flex_none().flex().flex_col().items_end().gap(px(2.))
                .child(div().text_size(px(15.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text).child(dollars(used)))
                .child(div().text_size(px(12.)).text_color(t.text_2).child(format!("{} tokens", short(used.tokens.total()))))))
        .child(div().flex().flex_wrap().gap(px(8.))
            .child(stat("Input", used.tokens.input, t)).child(stat("Output", used.tokens.output, t))
            .child(stat("Cache read", used.tokens.cache_read, t)).child(stat("Cache write", used.tokens.cache_write, t)))
        .child(div().debug_selector(move || format!("profile-usage-share-{group}-{index}"))
            .h(px(6.)).w_full().rounded(px(3.)).overflow_hidden().bg(t.surface_3)
            .child(div().h_full().w(relative(fraction)).rounded(px(3.)).bg(color)))
        .child(div().text_size(px(12.)).text_color(t.text_2).child(format!("{:.0}% of group tokens", fraction * 100.)))
}

fn profile_card(profile: &ProfileUsage, period: Period, index: usize, t: &Theme) -> Div {
    let total = profile.windows[period.index()];
    let mut card = div().debug_selector(move || format!("profile-usage-card-{index}"))
        .p(px(16.)).rounded(px(10.)).border_1().border_color(t.line).bg(t.surface)
        .flex().flex_col().gap(px(14.))
        .child(div().flex().items_start().gap(px(10.))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.))
                .child(div().text_size(px(17.)).font_weight(crate::kit::WEIGHT_650).text_color(t.text).child(profile.name.clone()))
                .child(div().text_size(px(13.)).text_color(t.text_2).child(format!("{} tokens", short(total.tokens.total())))))
            .child(div().flex_none().text_size(px(17.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text).child(dollars(total))));
    if !profile.shared.is_empty() {
        card = card.child(div().text_size(px(12.)).text_color(t.text_2).child(format!("{} · counted once", profile.shared.join(" + "))));
    }
    let mut models: Vec<_> = profile.models.iter().filter(|m| m.windows[period.index()].tokens.total() > 0).collect();
    models.sort_by_key(|m| std::cmp::Reverse(m.windows[period.index()].tokens.total()));
    for (i, model) in models.into_iter().enumerate() { card = card.child(model_row(model, period, total.tokens.total(), index, i, t)); }
    card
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
        let mut section = div().debug_selector(|| "account-usage-summary".into()).flex().flex_col().gap(px(16.))
            .child(div().flex().items_center().gap(px(8.)).child(div().flex_1().text_size(px(18.)).font_weight(crate::kit::WEIGHT_650).child("Usage by profile")).child(refresh))
            .child(div().text_size(px(13.)).text_color(t.text_2).child("Claude Code and Codex activity on this computer. Bars show token share, not plan limits."));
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
        let metric = |selector: &'static str, label: &str, value: String, note: &'static str| div().debug_selector(move || selector.into())
            .flex_1().min_w(px(175.)).p(px(16.)).rounded(px(10.)).border_1().border_color(t.line).bg(t.surface_2).flex().flex_col().gap(px(8.))
            .child(div().text_size(px(13.)).text_color(t.text_2).child(label.to_string()))
            .child(div().text_size(px(28.)).font_weight(crate::kit::WEIGHT_650).text_color(t.text).child(value))
            .child(div().text_size(px(12.)).text_color(t.text_2).child(note));
        let (cost, cost_note) = cost_headline(total);
        section = section.child(div().flex().flex_wrap().gap(px(10.))
            .child(metric("account-usage-total", "Total tokens", short(total.tokens.total()), "Input, output and cache"))
            .child(metric("account-usage-cost", "API equivalent · USD", cost, cost_note)));
        if total.unpriced_tokens > 0 {
            section = section.child(div().debug_selector(|| "account-usage-unpriced".into()).p(px(10.)).rounded(px(6.)).bg(t.surface_2).text_size(px(13.)).text_color(t.amber)
                .child(format!("{} tokens couldn’t be priced. They’re included in usage; the estimate covers the rest.", short(total.unpriced_tokens))));
        }
        let mut profiles = report.profiles.clone();
        if profiles.is_empty() && total.tokens.total() > 0 {
            profiles.push(ProfileUsage { id: "unassigned".into(), name: "No profile".into(), windows: report.windows, models: report.models, ..Default::default() });
        }
        profiles.retain(|p| p.windows[period.index()].tokens.total() > 0);
        profiles.sort_by_key(|p| std::cmp::Reverse(p.windows[period.index()].tokens.total()));
        if profiles.is_empty() { section = section.child(crate::kit::hint("No recorded usage in this period.", t)); }
        for (i, profile) in profiles.iter().enumerate() { section = section.child(profile_card(profile, period, i, t)); }
        section = section.child(div().text_size(px(12.)).text_color(t.text_2).child("Profiles follow current project assignments and account picks. Shared usage is counted once."));
        section = section.child(div().text_size(px(12.)).text_color(t.text_2).child("API equivalent is a Standard token-cost estimate, not your subscription bill. Excludes tool fees, taxes and billing adjustments."));
        section.child(div().flex().flex_wrap().items_center().gap(px(8.)).text_size(px(12.)).text_color(t.text_2)
            .child(format!("Rates checked {}", pricing::CHECKED))
            .child(crate::kit::text_button("usage-openai-rates", "OpenAI pricing", BtnKind::Link, false, t).on_click(|_, _, cx| cx.open_url(pricing::OPENAI_URL)))
            .child(crate::kit::text_button("usage-claude-rates", "Claude pricing", BtnKind::Link, false, t).on_click(|_, _, cx| cx.open_url(pricing::CLAUDE_URL))))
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
        assert_eq!(cost_headline(Window { tokens, cost_usd: 1.25, unpriced_tokens: 20 }), ("$1.25".into(), "At least · partial estimate"));
        assert_eq!(dollars(Window { tokens, cost_usd: 0., unpriced_tokens: 100 }), "Unpriced");
        assert_eq!(dollars(Window { tokens, cost_usd: 0.001, unpriced_tokens: 0 }), "<$0.01");
    }

    #[test]
    fn token_share_and_model_names_are_readable_without_inventing_quotas() {
        assert_eq!(share(25, 100), 0.25);
        assert_eq!(share(5, 0), 0.);
        assert_eq!(share(200, 100), 1.);
        assert_eq!(model_label(Some("claude-sonnet-4-6")), "Claude Sonnet 4.6");
        assert_eq!(model_label(Some("gpt-6.1-sol")), "GPT-6.1 Sol");
        assert_eq!(model_label(Some("gpt-6.1-sol-2026-10-01")), "GPT-6.1 Sol");
        assert_eq!(model_label(Some("claude-sonnet-4-5-20250929")), "Claude Sonnet 4.5");
        assert_eq!(model_label(None), "Model not recorded");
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
            report.profiles.push(ProfileUsage { id: "work".into(), name: "Work".into(), windows: report.windows, models: report.models.clone(), ..Default::default() });
            crate::accounts::model(cx).update(cx, |m, _| m.fixture_usage_report(report));
        });
        let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(true, cx));
        cx.simulate_resize(gpui::size(px(800.), px(700.)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("account-usage-summary").is_some());
        assert!(cx.debug_bounds("account-usage-unpriced").is_some());
        assert!(cx.debug_bounds("profile-usage-card-0").is_some(), "usage is grouped under its profile");
        assert!(cx.debug_bounds("profile-usage-share-0-0").is_some(), "model token share has a visible bar");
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
        let mut work = ProfileUsage { id: "work".into(), name: "Work".into(), ..Default::default() };
        let mut personal = ProfileUsage { id: "personal".into(), name: "Personal".into(), ..Default::default() };
        for model in &report.models {
            let profile = if model.model.is_some() { &mut work } else { &mut personal };
            profile.models.push(model.clone());
            for i in 0..3 {
                let used = model.windows[i];
                profile.windows[i].tokens.input += used.tokens.input;
                profile.windows[i].tokens.output += used.tokens.output;
                profile.windows[i].tokens.cache_read += used.tokens.cache_read;
                profile.windows[i].tokens.cache_write += used.tokens.cache_write;
                profile.windows[i].cost_usd += used.cost_usd;
                profile.windows[i].unpriced_tokens += used.unpriced_tokens;
            }
        }
        report.windows = [report.windows[1]; 3];
        report.profiles = vec![work, personal];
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
