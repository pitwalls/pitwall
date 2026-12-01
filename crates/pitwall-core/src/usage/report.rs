//! Token totals and API-equivalent estimates, grouped by the recorded model.
use std::collections::BTreeMap;
use super::{Entry, Tokens, HOUR, WEEK};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period { FiveHours, #[default] Day, Week }
impl Period {
    pub fn index(self) -> usize { match self { Self::FiveHours => 0, Self::Day => 1, Self::Week => 2 } }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Window {
    pub tokens: Tokens,
    /// Public Standard API token rates in USD, excluding unpriced entries.
    pub cost_usd: f64,
    /// Always included in tokens; never silently priced at zero.
    pub unpriced_tokens: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelUsage {
    pub provider: String,
    pub model: Option<String>,
    pub windows: [Window; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageReport {
    pub windows: [Window; 3],
    pub models: Vec<ModelUsage>,
    pub profiles: Vec<super::groups::ProfileUsage>,
}

impl UsageReport {
    pub(super) fn from_entries(entries: impl IntoIterator<Item = Entry>, now: u64) -> Self {
        let mut report = Self::default();
        let mut models: BTreeMap<(String, Option<String>), ModelUsage> = BTreeMap::new();
        for e in entries {
            if e.at > now || now - e.at > WEEK || e.tokens.total() == 0 { continue; }
            let cost = super::pricing::estimate(e.provider, e.model.as_deref(), &e.tokens, e.cache_write_long);
            let model = models.entry((e.provider.into(), e.model.clone())).or_insert_with(|| ModelUsage {
                provider: e.provider.into(), model: e.model.clone(), ..Default::default()
            });
            for (i, duration) in [5 * HOUR, 24 * HOUR, WEEK].into_iter().enumerate() {
                if now - e.at <= duration {
                    for window in [&mut report.windows[i], &mut model.windows[i]] {
                        window.tokens.add(&e.tokens);
                        match cost {
                            Some(usd) => window.cost_usd += usd,
                            None => window.unpriced_tokens = window.unpriced_tokens.saturating_add(e.tokens.total()),
                        }
                    }
                }
            }
        }
        report.models = models.into_values().collect();
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prices_requests_before_combining_their_context_sizes() {
        let request = |at, input| Entry { at, key: None, tokens: Tokens { input, output: 10_000, ..Default::default() }, provider: "codex", cwd: None, model: Some("gpt-6.1-sol".into()), cache_write_long: 0 };
        let now = 10 * WEEK;
        let report = UsageReport::from_entries([request(now, 200_000), request(now, 200_000), request(now - 6 * HOUR, 300_000)], now);
        assert!((report.windows[0].cost_usd - 1.).abs() < 1e-9, "two short requests do not become one long-context request");
        assert!((report.windows[1].cost_usd - 2.35).abs() < 1e-9, "the genuinely long request has its own premium");
        assert_eq!(report.windows[0].tokens.input, 400_000);
        assert_eq!(report.windows[1], report.windows[2]);
    }
}
