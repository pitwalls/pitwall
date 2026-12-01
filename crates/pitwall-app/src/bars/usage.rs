//! Compact profile usage in the real bars. Each meter is a recorded account
//! limit; shared account limits are labelled, never added across profiles.
use std::time::Duration;

use gpui::{canvas, div, prelude::*, px, relative, svg, App, Context, Global, Render, SharedString, Subscription, Task, Window};
use pitwall_core::accounts::{Accounts, DEFAULT};
use pitwall_core::usage::{short, Usage};

use super::{Item, Place};
use crate::accounts::AccountsModel;
use crate::theme::Theme;

pub(crate) fn provider_name(provider: &str) -> &str {
    match provider { "claude" => "Claude Code", "codex" => "Codex", p => p }
}

pub(crate) fn profile_name(accounts: &Accounts, profile: Option<&str>) -> String {
    profile.map(|id| accounts.profile(id).map(|p| p.name.clone()).unwrap_or_else(|| "Removed profile".into())).unwrap_or_else(|| "Default".into())
}

pub(crate) fn selected_account(accounts: &Accounts, profile: Option<&str>, provider: &str) -> Option<String> {
    let selected = accounts.profile(profile?)?.picks.get(provider)?;
    accounts.get(selected).filter(|a| a.kind == provider).map(|a| a.id.clone())
}

fn same_source(model: &AccountsModel, provider: &str, a: Option<&str>, b: Option<&str>) -> bool {
    let a = a.filter(|a| *a != DEFAULT);
    let b = b.filter(|a| *a != DEFAULT);
    if a == b { return true; }
    if let (Some(a), Some(b)) = (model.usage_root(provider, a), model.usage_root(provider, b)) { return a == b; }
    match (a.and_then(|a| model.list.get(a)), b.and_then(|b| model.list.get(b))) {
        (Some(a), Some(b)) if !a.dir.is_empty() && !b.dir.is_empty() => std::path::Path::new(&a.dir) == std::path::Path::new(&b.dir),
        _ => false,
    }
}

pub(crate) fn source_profiles(model: &AccountsModel, provider: &str, account: Option<&str>) -> Vec<String> {
    model.list.profiles.iter().filter(|p| same_source(model, provider, account, selected_account(&model.list, Some(&p.id), provider).as_deref())).map(|p| p.name.clone()).collect()
}

pub(crate) fn legacy_group(model: &AccountsModel, provider: &str, account: Option<&str>) -> String {
    let profiles = source_profiles(model, provider, account);
    match profiles.as_slice() { [] => "No profile".into(), [name] => name.clone(), _ => "Shared".into() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode { Full, Compact, Marks, Badge }
#[derive(Clone, Copy)]
struct Widths { full: f32, compact: f32, marks: f32, title_full: f32, title_compact: f32 }
impl Widths {
    fn mode(self, available: f32) -> Mode {
        let available = available + 0.5; // layout may round to a physical pixel
        if available >= self.full { Mode::Full } else if available >= self.compact { Mode::Compact } else if available >= self.marks { Mode::Marks } else { Mode::Badge }
    }
    fn title(self, mode: Mode) -> f32 { if mode == Mode::Full { self.title_full } else { self.title_compact } }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Meter {
    pub value: String,
    pub window: String,
    pub percent: Option<f64>,
    pub stale: bool,
}

pub(super) fn meters(usage: Option<&Usage>, reading: bool, now: u64) -> Vec<Meter> {
    let Some(usage) = usage else { return vec![Meter { value: if reading { "…" } else { "—" }.into(), window: "limits".into(), percent: None, stale: false }]; };
    let mut limits: Vec<_> = usage.limits.iter().filter(|l| l.used_percent.is_finite() && l.used_percent >= 0. && l.window_minutes > 0).collect();
    limits.sort_by_key(|l| l.window_minutes);
    if limits.is_empty() {
        return vec![Meter { value: short(usage.last_24h.total()), window: "24h tok".into(), percent: None, stale: false }];
    }
    limits.into_iter().map(|limit| Meter {
        value: if limit.resets_at.is_some_and(|at| at <= now) { "—".into() } else { format!("{:.0}%", limit.used_percent) },
        window: match limit.window_minutes { 300 => "5h".into(), 10080 => "7d".into(), m if m % 60 == 0 => format!("{}h", m / 60), m => format!("{m}m") },
        percent: (!limit.resets_at.is_some_and(|at| at <= now)).then_some(limit.used_percent),
        stale: usage.limits_at.is_none_or(|at| now.saturating_sub(at) > 3_600_000) || limit.resets_at.is_some_and(|at| at <= now),
    }).collect()
}

fn selected_meters(all: &[Meter], mode: Mode) -> Vec<&Meter> {
    if mode == Mode::Full { return all.iter().take(2).collect(); }
    all.iter().max_by(|a, b| (!a.stale && a.percent.is_some(), a.percent.is_some()).cmp(&(!b.stale && b.percent.is_some(), b.percent.is_some())).then_with(|| a.percent.unwrap_or(-1.).total_cmp(&b.percent.unwrap_or(-1.)))).into_iter().collect()
}

struct Refresh { _task: Task<()> }
impl Global for Refresh {}
fn ensure_refresh(cx: &mut App) {
    if cx.has_global::<Refresh>() { return; }
    let task = cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_secs(30)).await;
        cx.update(|cx| {
            if !super::entries(cx).iter().any(|e| e.place != Place::Hidden && e.item.is_usage()) { return; }
            let model = crate::accounts::model(cx);
            model.update(cx, |model, cx| {
                if model.live() { model.usage_report(false, cx); cx.notify(); }
            });
        });
    });
    cx.set_global(Refresh { _task: task });
}

pub(crate) struct UsageWidget {
    item: Item,
    mode: Mode,
    _subscriptions: Vec<Subscription>,
}
impl UsageWidget {
    pub(crate) fn new(item: Item, cx: &mut Context<Self>) -> Self {
        ensure_refresh(cx);
        let model = crate::accounts::model(cx);
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify()), cx.observe_global::<Theme>(|_, cx| cx.notify())];
        Self { item, mode: Mode::Full, _subscriptions: subscriptions }
    }
}

struct Provider {
    id: String,
    meters: Vec<Meter>,
    shared: bool,
    tooltip: String,
}

struct Content { name: String, key: String, tooltip: String, providers: Vec<Provider> }
fn content(item: &Item, cx: &mut App) -> Content {
        let model = crate::accounts::model(cx);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let (name, picks, removed, key, default_group) = match item {
            Item::ProfileUsage { profile } => {
                let accounts = &model.read(cx).list;
                (profile_name(accounts, profile.as_deref()), ["claude", "codex"].into_iter().map(|p| (p.to_string(), selected_account(accounts, profile.as_deref(), p))).collect::<Vec<_>>(), profile.as_ref().is_some_and(|id| accounts.profile(id).is_none()), format!("profile-{}", profile.as_deref().unwrap_or("default")), profile.is_none())
            }
            Item::Usage { provider, account } => {
                let removed = account.as_ref().is_some_and(|id| model.read(cx).list.get(id).is_none());
                (if removed { "Removed account".into() } else { legacy_group(model.read(cx), provider, account.as_deref()) }, vec![(provider.clone(), account.clone())], removed, format!("{provider}-{}", account.as_deref().unwrap_or(DEFAULT)), false)
            },
            _ => unreachable!("only usage items have this view"),
        };
        let mut providers = Vec::new();
        for (provider, account) in picks {
            let usage = if removed { None } else { model.update(cx, |m, cx| m.usage(&provider, account.as_deref(), false, cx)) };
            let reading = model.read(cx).usage_loading();
            let profiles = source_profiles(model.read(cx), &provider, account.as_deref());
            let shared = profiles.len() > 1 || (default_group && !profiles.is_empty());
            let (text, source) = super::usage_text(usage.as_ref(), reading, now);
            let account_name = account.as_deref().and_then(|id| model.read(cx).list.get(id)).map(|a| a.name.clone()).unwrap_or_else(|| if account.is_some() { "Removed account".into() } else { "Default login".into() });
            let sharing = if shared { format!(" Shared account limits: {}. These are the same limits wherever this account is used.", profiles.join(", ")) } else { String::new() };
            providers.push(Provider { meters: meters(usage.as_ref(), reading, now), shared, tooltip: format!("{} · {account_name}: {text}. {source}{sharing}", provider_name(&provider)), id: provider });
        }
        let tooltip = if removed { "This profile or account was removed. Remove the widget or choose a current profile in Customize bars.".into() } else {
            format!("{name} usage.{}\n{}\nClick for usage details. Compact meters show the most-used recorded window.", if providers.iter().any(|p| p.shared) { " Linked logos mark shared account limits." } else { "" }, providers.iter().map(|p| p.tooltip.as_str()).collect::<Vec<_>>().join("\n"))
        };
        Content { name, key, tooltip, providers }
}

fn widths(name: &str, providers: &[Provider], window: &mut Window) -> Widths {
    let font = gpui::Font { family: crate::kit::UI_FONT.into(), features: Default::default(), fallbacks: None, weight: crate::kit::WEIGHT_550, style: gpui::FontStyle::Normal };
    let run = gpui::TextRun { len: name.len(), font, color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    let title = f32::from(window.text_system().shape_line(SharedString::from(name.to_string()), px(12.), &[run], None).width).ceil();
    let title_full = title.min(65.);
    let title_compact = title.min(50.);
    // Padding + title/provider gaps; each provider is its logo plus its
    // actual one/two full meters. Never base preferred width on current mode.
    let fixed = 6. + 5. * providers.len() as f32;
    let full = title_full + fixed + providers.iter().map(|p| provider_width(p, Mode::Full)).sum::<f32>();
    let compact = title_compact + fixed + providers.iter().map(|p| provider_width(p, Mode::Compact)).sum::<f32>();
    let marks = title_compact + fixed + 16. * providers.len() as f32;
    Widths { full: full.max(24.), compact, marks, title_full, title_compact }
}

pub(crate) fn preferred_width(item: &Item, window: &mut Window, cx: &mut App) -> f32 {
    let content = content(item, cx);
    widths(&content.name, &content.providers, window).full
}

fn provider_width(provider: &Provider, mode: Mode) -> f32 {
    let count = if mode == Mode::Marks { 0 } else { selected_meters(&provider.meters, mode).len() };
    16. + count as f32 * (3. + 42.)
}

impl Render for UsageWidget {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::theme::theme(cx).clone();
        let t = &theme;
        let Content { name, key, tooltip, providers } = content(&self.item, cx);
        let widths = widths(&name, &providers, window);
        let mode = self.mode;
        let weak = cx.entity().downgrade();
        let selector = format!("bar-usage-{key}");
        let hover = t.surface_3;
        let mut row = div().id(SharedString::from(selector.clone())).debug_selector(move || selector)
            .relative().w_full().min_w_0().font_family(crate::kit::UI_FONT).h(px(22.)).flex().items_center().gap(px(5.)).px(px(3.)).rounded(px(4.))
            .overflow_hidden().cursor_pointer().hover(move |s| s.bg(hover)).tooltip(crate::kit::tooltip(tooltip))
            .on_click(|_, window, cx| {
                crate::settings::data::set_page(cx, pitwall_proto::settings::Page::Accounts);
                window.dispatch_action(Box::new(crate::menu::OpenSettings), cx);
            })
            .child(canvas(move |bounds, window, cx| {
                let next = widths.mode(f32::from(bounds.size.width));
                if next != mode {
                    let weak = weak.clone();
                    window.defer(cx, move |_, cx| { let _ = weak.update(cx, |view, cx| { if view.mode != next { view.mode = next; cx.notify(); } }); });
                }
            }, |_, _, _, _| {}).absolute().size_full());
        if mode == Mode::Badge {
            let initials: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
            row = row.justify_center().child(div().text_size(px(12.)).font_weight(crate::kit::WEIGHT_650).text_color(t.text).child(initials));
        } else {
            let title_selector = format!("bar-usage-title-{key}");
            row = row.child(div().debug_selector(move || title_selector).w(px(widths.title(mode))).flex_none().text_size(px(12.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text).child(crate::kit::one_line(name)));
            for provider in providers {
                row = row.child(provider_view(&provider, mode, &key, t));
            }
        }
        row
    }
}

fn provider_view(provider: &Provider, mode: Mode, key: &str, t: &Theme) -> gpui::Div {
    let color = if provider.id == "claude" { gpui::rgb(0xd97757).into() } else { t.green };
    let asset = match provider.id.as_str() { "claude" => "logos/claude.svg", _ => "logos/codex.svg" };
    let provider_selector = format!("bar-provider-{key}-{}", provider.id);
    let logo_selector = format!("bar-logo-{key}-{}", provider.id);
    let mut row = div().debug_selector(move || provider_selector).flex().items_center().gap(px(3.))
        .when(mode == Mode::Marks, |d| d.flex_none())
        .when(mode != Mode::Marks, |d| d.flex_basis(px(provider_width(provider, mode))).flex_grow(1.).flex_shrink(1.).min_w_0())
        .child(div().debug_selector(move || logo_selector).relative().flex_none().size(px(16.)).child(svg().path(asset).size(px(15.)).text_color(if provider.id == "claude" { color } else { t.text }))
            .when(provider.shared, |d| d.child(div().absolute().bottom_0().right_0().size(px(8.)).bg(t.surface).rounded(px(2.)).child(crate::kit::icon("link", 8., t.text)))));
    if mode != Mode::Marks {
        for (i, meter) in selected_meters(&provider.meters, mode).into_iter().enumerate() {
            let selector = format!("bar-meter-{key}-{}-{i}", provider.id);
            let mut track = div().h(px(3.)).flex_1().rounded(px(2.)).bg(t.line_strong);
            if let Some(percent) = meter.percent {
                track = track.child(div().h_full().w(relative((percent / 100.).clamp(0., 1.) as f32)).rounded(px(2.)).bg(if meter.stale { t.text_3 } else if percent >= 90. { t.amber } else { color }));
            }
            row = row.child(div().debug_selector(move || selector).w(px(42.)).min_w_0().flex_grow(1.).flex_shrink(1.).h(px(22.)).flex().flex_col().justify_center().gap(px(1.))
                .child(div().flex().items_center().justify_center().gap(px(2.)).h(px(13.)).text_size(px(12.)).line_height(px(13.)).font_weight(crate::kit::WEIGHT_550).text_color(t.text)
                    .child(meter.value.clone()).when(meter.stale, |d| d.child(div().size(px(3.)).rounded_full().bg(t.amber))))
                .child(div().h(px(8.)).flex().items_center().gap(px(2.)).text_size(px(9.)).line_height(px(8.)).text_color(t.text_2)
                    .child(meter.window.clone()).child(track)));
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_selection_prefers_current_windows_and_keeps_account_limits_separate() {
        let old = Meter { value:"92%".into(),window:"5h".into(),percent:Some(92.),stale:true };
        let fresh = Meter { value:"30%".into(),window:"7d".into(),percent:Some(30.),stale:false };
        let expired = Meter { value:"—".into(),window:"5h".into(),percent:None,stale:true };
        let all = [old.clone(),fresh.clone(),expired];
        assert_eq!(selected_meters(&all,Mode::Compact),vec![&all[1]],"a current observation wins over an older higher percentage");
        assert_eq!(selected_meters(&all,Mode::Full),vec![&all[0],&all[1]],"different plan windows stay separate");
        let widths = Widths { full: 240., compact: 150., marks: 60., title_full: 20., title_compact: 20. };
        assert_eq!(widths.mode(190.),Mode::Compact);
        assert_eq!(widths.mode(240.),Mode::Full);
    }
}
