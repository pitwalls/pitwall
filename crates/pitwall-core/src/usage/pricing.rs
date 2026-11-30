//! Public first-party Standard API token rates, USD per million tokens.
//! Checked 2026-12-01 against:
//! https://developers.openai.com/api/docs/pricing
//! https://developers.openai.com/api/docs/models/gpt-6.1-sol
//! https://developers.openai.com/api/docs/models/gpt-6.1-terra
//! https://developers.openai.com/api/docs/models/gpt-6.2-astra
//! https://platform.claude.com/docs/en/about-claude/pricing
//! Legacy Codex rates: /api/docs/models/gpt-5.2-codex,
//! /api/docs/models/gpt-5.1-codex-max and /api/docs/models/gpt-5.1-codex-mini
//! on developers.openai.com (their last published token rates).
//! Estimates exclude tool fees, taxes, regional and speed-tier adjustments.
use super::Tokens;

pub const CHECKED: &str = "2026-12-01";
pub const OPENAI_URL: &str = "https://developers.openai.com/api/docs/pricing";
pub const CLAUDE_URL: &str = "https://platform.claude.com/docs/en/about-claude/pricing";

#[derive(Debug, Clone, Copy, PartialEq)]
struct Rates { input: f64, output: f64, read: Option<f64>, write: Option<f64>, long_write: Option<f64> }
impl Rates {
    fn new(input: f64, output: f64, read: f64, long_write: f64) -> Self {
        Self { input, output, read: Some(read), write: Some(input * 1.25), long_write: Some(long_write) }
    }
    fn legacy(input: f64, output: f64, read: Option<f64>) -> Self {
        Self { input, output, read, write: None, long_write: None }
    }
}

/// Strip only a dated snapshot suffix; unknown families stay unknown.
fn model_id(model: &str) -> &str {
    for n in [11, 9] {
        if model.len() > n {
            let Some(base) = model.get(..model.len() - n) else { continue };
            let Some(date) = model.get(model.len() - n..) else { continue };
            if date.starts_with('-') && date[1..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
                && date.bytes().filter(u8::is_ascii_digit).count() == 8 {
                return base;
            }
        }
    }
    model
}

fn rates(provider: &str, model: &str, request_input: u64) -> Option<Rates> {
    let model = model_id(model);
    let mut r = match (provider, model) {
        ("codex", "gpt-6.2-astra") => Rates::new(8., 40., 0.4, 20.),
        ("codex", "gpt-6.2-sol" | "gpt-6.1-sol") => Rates::new(2., 10., 0.1, 5.),
        ("codex", "gpt-6-astra") => Rates::new(10., 50., 1., 25.),
        ("codex", "gpt-6.1-terra") => Rates::new(1., 5., 0.05, 2.5),
        ("codex", "gpt-6-luna") => Rates::new(0.1, 0.5, 0.01, 0.25),
        ("codex", "gpt-6-sol") => Rates::new(2., 10., 0.2, 5.),
        ("codex", "gpt-5.6-sol" | "gpt-5.6") => Rates::new(4., 20., 0.4, 10.),
        ("codex", "gpt-5.6-terra") => Rates::new(2., 12., 0.2, 5.),
        ("codex", "gpt-5.6-luna") => Rates::new(0.2, 1.2, 0.02, 0.5),
        ("codex", "gpt-5.5") => Rates::legacy(5., 30., Some(0.5)),
        ("codex", "gpt-5.4") => Rates::legacy(2.5, 15., Some(0.25)),
        ("codex", "gpt-5.5-pro" | "gpt-5.4-pro") => Rates::legacy(30., 180., None),
        ("codex", "gpt-5.4-mini") => Rates::legacy(0.75, 4.5, Some(0.075)),
        ("codex", "gpt-5.4-nano") => Rates::legacy(0.2, 1.25, Some(0.02)),
        ("codex", "gpt-5.2" | "gpt-5.2-codex" | "gpt-5.3-codex") => Rates::legacy(1.75, 14., Some(0.175)),
        ("codex", "gpt-5.2-pro") => Rates::legacy(21., 168., None),
        ("codex", "gpt-5.1" | "gpt-5" | "gpt-5-codex" | "gpt-5.1-codex-max") => Rates::legacy(1.25, 10., Some(0.125)),
        ("codex", "gpt-5-mini" | "gpt-5.1-codex-mini") => Rates::legacy(0.25, 2., Some(0.025)),
        ("codex", "gpt-5-nano") => Rates::legacy(0.05, 0.4, Some(0.005)),
        ("codex", "gpt-5-pro") => Rates::legacy(15., 120., None),
        ("codex", "gpt-4.1" | "o3") => Rates::legacy(2., 8., Some(0.5)),
        ("codex", "gpt-4.1-mini") => Rates::legacy(0.4, 1.6, Some(0.1)),
        ("codex", "gpt-4o") => Rates::legacy(2.5, 10., Some(1.25)),
        ("codex", "gpt-4o-mini") => Rates::legacy(0.15, 0.6, Some(0.075)),
        ("codex", "o3-pro") => Rates::legacy(20., 80., None),
        ("claude", "claude-fable-5-2" | "claude-mythos-5-2") => Rates::new(8., 40., 0.2, 16.),
        ("claude", "claude-fable-5-1" | "claude-mythos-5-1") => Rates::new(10., 50., 0.25, 20.),
        ("claude", "claude-fable-5" | "claude-mythos-5") => Rates::new(10., 50., 1., 20.),
        ("claude", "claude-opus-5-5") => Rates::new(4., 20., 0.2, 8.),
        ("claude", "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" | "claude-opus-4-5") => Rates::new(5., 25., 0.5, 10.),
        ("claude", "claude-opus-4-1" | "claude-opus-4") => Rates::new(15., 75., 1.5, 30.),
        ("claude", "claude-sonnet-5-5") => Rates::new(2., 10., 0.1, 4.),
        ("claude", "claude-sonnet-5") => Rates::new(2., 10., 0.2, 4.),
        ("claude", "claude-sonnet-4-6" | "claude-sonnet-4-5" | "claude-sonnet-4") => Rates::new(3., 15., 0.3, 6.),
        ("claude", "claude-haiku-4-5") => Rates::new(1., 5., 0.1, 2.),
        ("claude", "claude-haiku-5-5") if request_input > 100_000 => Rates::new(0.5, 2.5, 0.05, 1.),
        ("claude", "claude-haiku-5-5") => Rates::new(0.1, 0.5, 0.01, 0.2),
        _ => return None,
    };
    if (provider == "codex" && request_input > 272_000 && matches!(model,
        "gpt-6.2-astra" | "gpt-6.2-sol" | "gpt-6-astra" | "gpt-6.1-sol" | "gpt-6.1-terra" | "gpt-6-luna" | "gpt-6-sol"
        | "gpt-5.6-sol" | "gpt-5.6" | "gpt-5.6-terra" | "gpt-5.6-luna" | "gpt-5.5" | "gpt-5.5-pro" | "gpt-5.4" | "gpt-5.4-pro"))
        || (matches!(model, "claude-sonnet-4" | "claude-sonnet-4-5") && request_input > 200_000) {
        r.input *= 2.; r.read = r.read.map(|p| p * 2.); r.write = r.write.map(|p| p * 2.);
        r.long_write = r.long_write.map(|p| p * 2.); r.output *= 1.5;
    }
    Some(r)
}

/// Long cache writes: Claude's 1h / OpenAI's 12h. Otherwise the default
/// 5m / 30m rate applies. The request size includes fresh and cached input.
pub fn estimate(provider: &str, model: Option<&str>, t: &Tokens, long_writes: u64) -> Option<f64> {
    let r = rates(provider, model?, t.input.saturating_add(t.cache_read).saturating_add(t.cache_write))?;
    let long = long_writes.min(t.cache_write);
    let component = |count: u64, price: Option<f64>| if count == 0 { Some(0.) } else { Some(count as f64 * price?) };
    Some((t.input as f64 * r.input + t.output as f64 * r.output + component(t.cache_read, r.read)?
        + component(t.cache_write - long, r.write)? + component(long, r.long_write)?) / 1_000_000.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caches_and_long_context_are_charged_per_request() {
        let t = Tokens { input: 100_000, output: 10_000, cache_read: 100_000, cache_write: 10_000 };
        let short = estimate("codex", Some("gpt-6.1-sol"), &t, 0).unwrap();
        assert!((short - 0.335).abs() < 1e-9);
        let long = Tokens { cache_read: 200_000, ..t };
        assert!((estimate("codex", Some("gpt-6.1-sol"), &long, 0).unwrap() - 0.64).abs() < 1e-9);
        assert!(estimate("claude", Some("claude-opus-4-6"), &t, 10_000).unwrap() > estimate("claude", Some("claude-opus-4-6"), &t, 0).unwrap());
    }
    #[test]
    fn dated_models_are_known_and_unknown_models_are_never_free() {
        let t = Tokens { input: 1_000, ..Default::default() };
        assert_eq!(estimate("claude", Some("claude-sonnet-4-5-20250929"), &t, 0), Some(0.003));
        assert_eq!(estimate("codex", Some("gpt-6.1-sol-2026-10-01"), &t, 0), Some(0.002));
        assert_eq!(estimate("codex", Some("gpt-future"), &t, 0), None);
        assert_eq!(estimate("claude", None, &t, 0), None);
    }
}
