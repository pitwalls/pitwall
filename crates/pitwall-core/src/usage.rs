//! How much an account has used, read from what its agent tool records on
//! disk (no network, no credentials): Claude Code's conversation logs
//! (`projects/**/*.jsonl`: each reply's token counts), Codex's session logs
//! (`sessions/YYYY/MM/DD/rollout-*.jsonl`: token counts, and the plan's
//! limits as Codex last saw them). Other tools record neither, so they have
//! no usage here.
//!
//! Files are parsed once per (size, mtime) and kept in a [`UsageCache`]:
//! logs only grow, so a refresh reads only what changed.

pub mod capture;
pub mod groups;
pub mod pricing;
pub mod report;
pub use report::{Period, UsageReport};

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::accounts::{dir_of, Account};
use crate::kind::AgentKind;

const HOUR: u64 = 3_600_000;
/// The longest window shown: a week.
const WEEK: u64 = 7 * 24 * HOUR;

/// Tokens of some replies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Fresh input (not from the cache).
    pub input: u64,
    pub output: u64,
    /// Input read from the prompt cache.
    pub cache_read: u64,
    /// Input written to the prompt cache.
    pub cache_write: u64,
}

impl Tokens {
    pub fn total(&self) -> u64 {
        self.input.saturating_add(self.output).saturating_add(self.cache_read).saturating_add(self.cache_write)
    }

    fn add(&mut self, o: &Tokens) {
        self.input = self.input.saturating_add(o.input);
        self.output = self.output.saturating_add(o.output);
        self.cache_read = self.cache_read.saturating_add(o.cache_read);
        self.cache_write = self.cache_write.saturating_add(o.cache_write);
    }
}

/// One of a plan's limits, as the tool last saw it (Codex: its 5-hour and
/// weekly windows).
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    pub used_percent: f64,
    /// How long the window is.
    pub window_minutes: u64,
    /// When it starts over (ms since the epoch).
    pub resets_at: Option<u64>,
}

/// An account's usage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    pub last_5h: Tokens,
    pub last_24h: Tokens,
    pub last_7d: Tokens,
    /// The plan's limits, where the tool records them.
    pub limits: Vec<Limit>,
    /// The plan's name ("pro"), where recorded.
    pub plan: Option<String>,
    /// When the limits were read by the tool (ms since the epoch).
    pub limits_at: Option<u64>,
    /// The newest reply counted (ms since the epoch).
    pub last_used: Option<u64>,
}

/// Whether Pitwall can read `kind`'s usage.
pub fn readable(kind: &str) -> bool {
    matches!(kind, "claude" | "codex")
}

/// One reply's tokens at a time.
#[derive(Debug, Clone)]
struct Entry {
    at: u64,
    /// Claude Code logs a reply once per content block: the same message
    /// and request id, counted once.
    key: Option<String>,
    tokens: Tokens,
    provider: &'static str,
    model: Option<String>,
    cwd: Option<String>,
    cache_write_long: u64,
}

/// A Codex session's view of the plan's limits.
#[derive(Debug, Clone)]
struct Seen {
    at: u64,
    limits: Vec<Limit>,
    plan: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Parsed {
    entries: Vec<Entry>,
    seen: Option<Seen>,
}

/// Parsed log files by path, with the (size, mtime) they were parsed at.
#[derive(Debug, Default)]
pub struct UsageCache {
    files: HashMap<PathBuf, (u64, SystemTime, Parsed)>,
    active: HashSet<PathBuf>,
}

#[derive(Debug, Default)]
pub struct UsageSnapshot {
    pub accounts: BTreeMap<(String, String), Usage>,
    pub report: UsageReport,
}

impl UsageCache {
    pub fn new() -> UsageCache {
        UsageCache::default()
    }

    /// Read all current logins once and combine their recorded model use.
    /// Shared folders and copied reply records are counted once in the total.
    pub fn snapshot(&mut self, jobs: &[(AgentKind, Option<Account>)], now: u64) -> UsageSnapshot {
        self.snapshot_grouped(jobs, &crate::accounts::Accounts::default(), &[], now)
    }

    /// Current projects and account choices attribute each unique reply once.
    /// Recorded working folders take precedence over account-only fallback.
    pub fn snapshot_grouped(&mut self, jobs: &[(AgentKind, Option<Account>)], profiles: &crate::accounts::Accounts, projects: &[String], now: u64) -> UsageSnapshot {
        let mut accounts = BTreeMap::new();
        let mut entries = BTreeMap::new();
        let mut owners = BTreeMap::<String, groups::Owners>::new();
        let mut all_paths = HashSet::new();
        for (kind, account) in jobs {
            self.active.clear();
            let Some(usage) = self.usage(kind, account.as_ref(), now) else { continue };
            let account = (kind.id.clone(), account.as_ref().map(|a| a.id.clone()).unwrap_or_else(|| crate::accounts::DEFAULT.into()));
            accounts.insert(account.clone(), usage);
            for path in &self.active {
                if let Some((_, _, parsed)) = self.files.get(path) {
                    for (i, entry) in parsed.entries.iter().enumerate() {
                        let owner = owners.entry(entry_key(entry, path, i)).or_default();
                        owner.accounts.insert(account.clone());
                        if let Some(cwd) = &entry.cwd { owner.folders.insert(cwd.clone()); }
                        collect_entry(&mut entries, entry, path, i);
                    }
                }
            }
            all_paths.extend(self.active.iter().cloned());
        }
        self.active = all_paths;
        let mut report = UsageReport::from_entries(entries.values().cloned(), now);
        report.profiles = groups::group(entries, owners, profiles, projects, now);
        UsageSnapshot { accounts, report }
    }

    /// `kind`'s usage on `account` (`None`: the user's own login) at `now`
    /// (ms since the epoch). `None`: a tool whose usage Pitwall can't read.
    pub fn usage(&mut self, kind: &AgentKind, account: Option<&Account>, now: u64) -> Option<Usage> {
        let dir = dir_of(kind, account)?;
        let files = match kind.id.as_str() {
            "claude" => logs(&dir.join("projects"), now, 3),
            "codex" => logs(&dir.join("sessions"), now, 4),
            _ => return None,
        };
        let codex = kind.id == "codex";
        let mut u = Usage::default();
        let mut entries = BTreeMap::new();
        let mut seen: Option<Seen> = None;
        for (path, len, mtime) in files {
            let path = path.canonicalize().unwrap_or(path);
            self.active.insert(path.clone());
            let fresh = self.files.get(&path).is_some_and(|(l, m, _)| *l == len && *m == mtime);
            if !fresh {
                let p = std::fs::read_to_string(&path).map(|t| if codex { parse_codex(&t) } else { parse_claude(&t) }).unwrap_or_default();
                self.files.insert(path.clone(), (len, mtime, p));
            }
            let p = &self.files[&path].2;
            for (i, entry) in p.entries.iter().enumerate() {
                collect_entry(&mut entries, entry, &path, i);
            }
            if let Some(s) = &p.seen {
                if seen.as_ref().is_none_or(|b| s.at > b.at) {
                    seen = Some(s.clone());
                }
            }
        }
        for e in entries.into_values() {
            if e.at > now { continue; }
            let age = now - e.at;
            if age <= WEEK {
                u.last_7d.add(&e.tokens);
                u.last_used = u.last_used.max(Some(e.at));
            }
            if age <= 24 * HOUR { u.last_24h.add(&e.tokens); }
            if age <= 5 * HOUR { u.last_5h.add(&e.tokens); }
        }
        if let Some(s) = seen {
            u.limits = s.limits;
            u.plan = s.plan;
            u.limits_at = Some(s.at);
        }
        Some(u)
    }
}

fn entry_key(e: &Entry, path: &Path, index: usize) -> String {
    e.key.clone().unwrap_or_else(|| format!("{}:{}:{index}", e.provider, path.display()))
}

/// A streamed reply may be recorded repeatedly, with fuller counts later.
/// Merge its counters instead of charging each content block or keeping a partial one.
fn collect_entry(entries: &mut BTreeMap<String, Entry>, e: &Entry, path: &Path, index: usize) {
    let key = entry_key(e, path, index);
    entries.entry(key).and_modify(|old| {
        old.at = old.at.min(e.at);
        old.tokens.input = old.tokens.input.max(e.tokens.input);
        old.tokens.output = old.tokens.output.max(e.tokens.output);
        old.tokens.cache_read = old.tokens.cache_read.max(e.tokens.cache_read);
        old.tokens.cache_write = old.tokens.cache_write.max(e.tokens.cache_write);
        old.cache_write_long = old.cache_write_long.max(e.cache_write_long);
        if old.model.is_none() { old.model.clone_from(&e.model); }
    }).or_insert_with(|| e.clone());
}

/// `.jsonl` files under `root` (at most `depth` folders down) changed in
/// the last week, with their size and mtime.
fn logs(root: &Path, now: u64, depth: usize) -> Vec<(PathBuf, u64, SystemTime)> {
    let since = UNIX_EPOCH + Duration::from_millis(now.saturating_sub(WEEK));
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, d)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            let path = e.path();
            if meta.is_dir() {
                if d < depth {
                    stack.push((path, d + 1));
                }
            } else if path.extension().is_some_and(|x| x == "jsonl") {
                let Ok(mtime) = meta.modified() else { continue };
                if mtime >= since {
                    out.push((path, meta.len(), mtime));
                }
            }
        }
    }
    out
}

fn num(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

/// Claude Code's log: each assistant reply's `message.usage`.
fn parse_claude(text: &str) -> Parsed {
    let mut p = Parsed::default();
    for line in text.lines().filter(|l| l.contains("\"usage\"")) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v.get("type").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(at) = v.get("timestamp").and_then(Value::as_str).and_then(iso_ms) else { continue };
        let Some(msg) = v.get("message") else { continue };
        let Some(usage) = msg.get("usage") else { continue };
        let key = match (msg.get("id").and_then(Value::as_str), v.get("requestId").and_then(Value::as_str)) {
            (Some(m), Some(r)) => Some(format!("{m}:{r}")),
            (Some(m), None) => Some(m.to_string()),
            _ => None,
        };
        p.entries.push(Entry {
            at,
            key: key.map(|key| format!("claude:{key}")),
            provider: "claude",
            cwd: v.get("cwd").and_then(Value::as_str).map(String::from),
            model: msg.get("model").and_then(Value::as_str).filter(|m| !m.starts_with('<')).map(String::from),
            cache_write_long: usage.get("cache_creation").map(|c| num(c, "ephemeral_1h_input_tokens")).unwrap_or(0),
            tokens: Tokens {
                input: num(usage, "input_tokens"),
                output: num(usage, "output_tokens"),
                cache_read: num(usage, "cache_read_input_tokens"),
                cache_write: num(usage, "cache_creation_input_tokens"),
            },
        });
    }
    p
}

/// Codex's log: `token_count` events (each turn's `last_token_usage`, and
/// the plan's `rate_limits` then).
fn parse_codex(text: &str) -> Parsed {
    let mut p = Parsed::default();
    let mut model = None;
    let mut cwd = None;
    let mut session = None;
    let mut turn = None;
    let mut previous_total = None;
    let mut generation = 0;
    for line in text.lines().filter(|l| ["\"token_count\"", "\"turn_context\"", "\"session_meta\""].iter().any(|kind| l.contains(kind))) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let Some(payload) = v.get("payload") else { continue };
        match v.get("type").and_then(Value::as_str) {
            Some("session_meta") => {
                cwd = payload.get("cwd").and_then(Value::as_str).map(String::from);
                session = payload.get("id").and_then(Value::as_str).map(String::from);
                model = payload.get("model").and_then(Value::as_str).map(String::from);
                continue;
            }
            Some("turn_context") => {
                if let Some(folder) = payload.get("cwd").and_then(Value::as_str) { cwd = Some(folder.to_string()); }
                model = payload.get("model").and_then(Value::as_str).map(String::from);
                turn = payload.get("turn_id").and_then(Value::as_str).map(String::from);
                continue;
            }
            Some("event_msg") => {}
            _ => continue,
        }
        if payload.get("type").and_then(Value::as_str) != Some("token_count") {
            continue;
        }
        let Some(at) = v.get("timestamp").and_then(Value::as_str).and_then(iso_ms) else { continue };
        if let Some(last) = payload.get("info").and_then(|i| i.get("last_token_usage")) {
            // Codex counts cached input inside input_tokens.
            let (input, cached) = (num(last, "input_tokens"), num(last, "cached_input_tokens"));
            let total = payload.get("info").and_then(|i| i.get("total_token_usage"))
                .filter(|t| t.get("input_tokens").and_then(Value::as_u64).is_some() && t.get("output_tokens").and_then(Value::as_u64).is_some());
            let cumulative = total.map(|t| num(t, "input_tokens").saturating_add(num(t, "output_tokens")));
            let repeated = cumulative.is_some() && cumulative == previous_total;
            if cumulative.zip(previous_total).is_some_and(|(now, old)| now < old) { generation += 1; }
            previous_total = cumulative;
            let key = match (turn.as_ref().or(session.as_ref()), total) {
                (Some(id), Some(total)) => Some(format!("codex:{id}:{generation}:{total}")),
                _ => None,
            };
            if !repeated { p.entries.push(Entry {
                at,
                key,
                provider: "codex",
                cwd: cwd.clone(),
                model: payload.get("model").and_then(Value::as_str).map(String::from).or_else(|| model.clone()),
                cache_write_long: num(last, "cache_write_12h_input_tokens"),
                tokens: Tokens {
                    input: input.saturating_sub(cached),
                    output: num(last, "output_tokens"),
                    cache_read: cached,
                    cache_write: num(last, "cache_write_input_tokens"),
                },
            }); }
        }
        if let Some(rl) = payload.get("rate_limits").filter(|r| r.is_object()) {
            let limits = ["primary", "secondary"]
                .iter()
                .filter_map(|k| rl.get(*k).filter(|w| w.is_object()))
                .map(|w| Limit {
                    used_percent: w.get("used_percent").and_then(Value::as_f64).unwrap_or(0.),
                    window_minutes: num(w, "window_minutes"),
                    resets_at: w.get("resets_at").and_then(Value::as_u64).map(|s| s * 1000),
                })
                .collect();
            let plan = rl.get("plan_type").and_then(Value::as_str).map(String::from);
            if p.seen.as_ref().is_none_or(|s| at >= s.at) {
                p.seen = Some(Seen { at, limits, plan });
            }
        }
    }
    p
}

/// `2026-10-23T20:36:23.668Z` (or with `+hh:mm`) in ms since the epoch.
pub fn iso_ms(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, sec) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    let mut rest = &s[19..];
    let mut ms = 0i64;
    if let Some(f) = rest.strip_prefix('.') {
        let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
        ms = format!("{digits:0<3}")[..3].parse().ok()?;
        rest = &f[digits.len()..];
    }
    let offset = match rest {
        "" | "Z" => 0,
        o if o.len() == 6 && (o.starts_with('+') || o.starts_with('-')) => {
            let m = o[1..3].parse::<i64>().ok()? * 60 + o[4..6].parse::<i64>().ok()?;
            if o.starts_with('-') { -m } else { m }
        }
        _ => return None,
    };
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let t = ((days * 24 + h) * 60 + mi - offset) * 60 + sec;
    u64::try_from(t * 1000 + ms).ok()
}

/// "1.2M", "34k", "512".
pub fn short(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}B", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 10_000 => format!("{}k", n / 1000),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn iso_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2026-10-23T20:36:23.668Z"), Some(1_792_787_783_668));
        assert_eq!(iso_ms("2026-10-23T22:36:23.668+02:00"), Some(1_792_787_783_668));
        assert_eq!(iso_ms("2026-10-23T20:36:23Z"), Some(1_792_787_783_000));
        assert_eq!(iso_ms("2026-10-23"), None);
    }

    #[test]
    fn short_numbers() {
        assert_eq!(short(512), "512");
        assert_eq!(short(1_500), "1.5k");
        assert_eq!(short(34_000), "34k");
        assert_eq!(short(1_234_567), "1.2M");
    }

    fn kind(id: &str) -> AgentKind {
        crate::kind::load_kinds(Path::new("/nonexistent/pitwall-agents")).into_iter().find(|k| k.id == id).unwrap()
    }

    fn account(dir: &Path) -> Account {
        Account { id: "a".into(), kind: "claude".into(), name: "A".into(), dir: dir.to_string_lossy().into_owned(), ..Default::default() }
    }

    const NOW: u64 = 1_792_787_783_668; // 2026-10-23T20:36:23.668Z

    #[test]
    fn claude_counts_each_reply_once_by_window() {
        let tmp = TempDir::new("usage");
        let dir = tmp.path().join("projects/-p");
        std::fs::create_dir_all(dir.join("s1/subagents")).unwrap();
        let reply = |at: &str, id: &str, out: u64| {
            format!(
                r#"{{"type":"assistant","timestamp":"{at}","requestId":"r{id}","message":{{"id":"m{id}","usage":{{"input_tokens":10,"output_tokens":{out},"cache_read_input_tokens":100,"cache_creation_input_tokens":5}}}}}}"#
            )
        };
        let log = [
            reply("2026-10-23T20:00:00Z", "1", 1),
            // The same reply again (another content block): counted once.
            reply("2026-10-23T20:00:01Z", "1", 1),
            reply("2026-10-23T10:00:00Z", "2", 2),
            reply("2026-10-20T10:00:00Z", "3", 3),
            r#"{"type":"user","message":{"content":"usage"}}"#.into(),
        ]
        .join("\n");
        std::fs::write(dir.join("s1.jsonl"), log).unwrap();
        std::fs::write(dir.join("s1/subagents/a.jsonl"), reply("2026-10-23T19:00:00Z", "4", 4)).unwrap();
        let mut c = UsageCache::new();
        let u = c.usage(&kind("claude"), Some(&account(tmp.path())), NOW).unwrap();
        assert_eq!(u.last_5h.output, 1 + 4);
        assert_eq!(u.last_24h.output, 1 + 2 + 4);
        assert_eq!(u.last_7d.output, 1 + 2 + 3 + 4);
        assert_eq!(u.last_7d.total(), 4 * 115 + 10);
        assert!(u.limits.is_empty());
        assert_eq!(u.last_used, iso_ms("2026-10-23T20:00:00Z"));
        // Cached: the same again.
        assert_eq!(c.usage(&kind("claude"), Some(&account(tmp.path())), NOW).unwrap(), u);
    }

    #[test]
    fn codex_reads_tokens_and_the_newest_limits() {
        let tmp = TempDir::new("usage");
        let dir = tmp.path().join("sessions/2026/10/23");
        std::fs::create_dir_all(&dir).unwrap();
        let ev = |at: &str, used: f64, out: u64| {
            format!(
                r#"{{"timestamp":"{at}","type":"event_msg","payload":{{"type":"token_count","info":{{"last_token_usage":{{"input_tokens":100,"cached_input_tokens":60,"output_tokens":{out}}}}},"rate_limits":{{"primary":{{"used_percent":{used},"window_minutes":300,"resets_at":1793230000}},"secondary":{{"used_percent":40.0,"window_minutes":10080,"resets_at":1793500000}},"plan_type":"pro"}}}}}}"#
            )
        };
        let noise = r#"{"timestamp":"2026-10-23T20:00:00Z","type":"response_item","payload":{"type":"message","text":"token_count"}}"#;
        std::fs::write(dir.join("rollout-a.jsonl"), [ev("2026-10-23T19:00:00Z", 10.0, 5), noise.into()].join("\n")).unwrap();
        std::fs::write(dir.join("rollout-b.jsonl"), ev("2026-10-23T20:30:00Z", 25.5, 7)).unwrap();
        let mut c = UsageCache::new();
        let u = c.usage(&kind("codex"), Some(&account(tmp.path())), NOW).unwrap();
        assert_eq!(u.last_5h.output, 12);
        assert_eq!(u.last_5h.input, 80, "cached input apart");
        assert_eq!(u.last_5h.cache_read, 120);
        assert_eq!(u.plan.as_deref(), Some("pro"));
        assert_eq!(u.limits.len(), 2);
        assert_eq!(u.limits[0].used_percent, 25.5, "the newest");
        assert_eq!(u.limits[0].window_minutes, 300);
        assert_eq!(u.limits[1].resets_at, Some(1_793_500_000_000));
    }

    #[test]
    fn combined_usage_deduplicates_shared_and_copied_logs_and_keeps_unpriced_models() {
        let tmp = TempDir::new("usage-summary");
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        for root in [&first, &second] { std::fs::create_dir_all(root.join("projects/demo")).unwrap(); }
        let reply = |id: &str, model: &str, output: u64| serde_json::json!({
            "type": "assistant", "timestamp": "2026-10-23T20:00:00Z", "requestId": id,
            "message": {"id": id, "model": model, "usage": {"input_tokens": 10, "output_tokens": output, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 5}}
        }).to_string();
        let complete = reply("one", "claude-sonnet-4-6", 20);
        std::fs::write(first.join("projects/demo/a.jsonl"), [reply("one", "claude-sonnet-4-6", 1), complete.clone()].join("\n")).unwrap();
        std::fs::write(second.join("projects/demo/b.jsonl"), [complete, reply("two", "future-model", 2)].join("\n")).unwrap();
        let mut a = account(&first); a.id = "first".into();
        let mut alias = a.clone(); alias.id = "alias".into(); alias.dir = first.join(".").to_string_lossy().into();
        let mut b = account(&second); b.id = "second".into();
        let jobs = vec![(kind("claude"), Some(a)), (kind("claude"), Some(alias)), (kind("claude"), Some(b))];
        let mut cache = UsageCache::new();
        let snapshot = cache.snapshot(&jobs, NOW);
        let all = snapshot.report.windows[Period::Day.index()];
        assert_eq!(all.tokens.output, 22, "aliases, copied logs and content blocks must not multiply usage");
        assert_eq!(all.tokens.total(), 252);
        assert_eq!(all.unpriced_tokens, 117, "unknown models count toward usage, not a fake zero-dollar estimate");
        assert!(all.cost_usd > 0.);
        assert_eq!(snapshot.report.models.len(), 2);
        assert_eq!(snapshot.accounts[&("claude".into(), "first".into())].last_24h.output, 20, "the full streamed response wins");
        // Removing an account must also remove its unrelated cached records.
        let next = cache.snapshot(&jobs[..1], NOW);
        assert_eq!(next.report.windows[1].tokens.output, 20);
        assert_eq!(next.report.windows[1].unpriced_tokens, 0);
    }

    #[test]
    fn codex_tracks_model_changes_and_ignores_repeated_totals() {
        let tmp = TempDir::new("usage-models");
        let folder = tmp.path().join("sessions/2026/10/23");
        std::fs::create_dir_all(&folder).unwrap();
        let context = |model: &str| serde_json::json!({"type": "turn_context", "payload": {"model": model}}).to_string();
        let event = |at: &str, cumulative: u64, output: u64| serde_json::json!({
            "type": "event_msg", "timestamp": at, "payload": {"type": "token_count", "info": {
                "total_token_usage": {"input_tokens": cumulative, "output_tokens": cumulative},
                "last_token_usage": {"input_tokens": 100, "cached_input_tokens": 60, "output_tokens": output}
            }}
        }).to_string();
        let first = event("2026-10-23T19:00:00Z", 100, 5);
        std::fs::write(folder.join("rollout-demo.jsonl"), [
            context("gpt-6.1-sol"), first.clone(), first, context("gpt-6.1-terra"),
            event("2026-10-23T20:00:00Z", 200, 7),
            event("2026-10-24T20:00:00Z", 300, 9),
        ].join("\n")).unwrap();
        let mut cache = UsageCache::new();
        let got = cache.snapshot(&[(kind("codex"), Some(account(tmp.path())))], NOW);
        assert_eq!(got.report.windows[1].tokens.output, 12, "duplicate and future entries are excluded");
        assert_eq!(got.report.models.len(), 2);
        assert_eq!(got.report.windows[1].tokens.input, 80, "cached input is not charged twice");
        assert_eq!(got.report.windows[1].unpriced_tokens, 0);
        assert!(got.report.windows[1].cost_usd > 0.);
    }

    #[test]
    fn profile_snapshot_uses_recorded_projects_and_counts_aliases_once() {
        use crate::accounts::{Accounts, Profile};
        let tmp = TempDir::new("profile-usage");
        let dir = tmp.path().join("logs");
        std::fs::create_dir_all(dir.join("projects/demo")).unwrap();
        let work = tmp.path().join("work");
        let personal = work.join("nested");
        let unassigned = work.join("unassigned");
        let mut primary = account(&dir); primary.id = "primary".into();
        let mut alias = primary.clone(); alias.id = "alias".into(); alias.dir = dir.join(".").to_string_lossy().into();
        let accounts = Accounts {
            accounts: vec![primary.clone(), alias.clone()],
            profiles: vec![
                Profile { id: "work".into(), name: "Work".into(), picks: [("claude".into(), "primary".into())].into(), ..Default::default() },
                Profile { id: "personal".into(), name: "Personal".into(), picks: [("claude".into(), "alias".into())].into(), ..Default::default() },
            ],
            project_profiles: [(work.to_string_lossy().into(), "work".into()), (personal.to_string_lossy().into(), "personal".into())].into(),
            ..Default::default()
        };
        let reply = |id: &str, cwd: Option<&Path>, model: &str| serde_json::json!({
            "type": "assistant", "timestamp": "2026-10-23T20:00:00Z", "requestId": id, "cwd": cwd,
            "message": {"id": id, "model": model, "usage": {"input_tokens": 10, "output_tokens": 2, "cache_read_input_tokens": 20}}
        }).to_string();
        std::fs::write(dir.join("projects/demo/a.jsonl"), [
            reply("one", Some(&work.join("src")), "claude-sonnet-4-6"),
            reply("two", Some(&personal.join("src")), "claude-sonnet-4-6"),
            reply("three", Some(&unassigned), "unknown"),
            reply("four", None, "claude-sonnet-4-6"),
        ].join("\n")).unwrap();
        let jobs = [(kind("claude"), Some(primary)), (kind("claude"), Some(alias))];
        let report = UsageCache::new().snapshot_grouped(&jobs, &accounts, &[unassigned.to_string_lossy().into()], NOW).report;
        assert_eq!(report.windows[1].tokens.total(), 128, "canonical account aliases do not multiply usage");
        assert_eq!(report.profiles.len(), 4, "Work, Personal, No profile and ambiguous shared use");
        for id in ["profile:work", "profile:personal", "unassigned"] {
            assert_eq!(report.profiles.iter().find(|p| p.id == id).unwrap().windows[1].tokens.total(), 32);
        }
        let shared = report.profiles.iter().find(|p| !p.shared.is_empty()).unwrap();
        assert_eq!(shared.shared, ["Personal", "Work"]);
        assert_eq!(report.profiles.iter().map(|p| p.windows[1].tokens.total()).sum::<u64>(), report.windows[1].tokens.total());
        assert_eq!(report.profiles.iter().map(|p| p.windows[1].unpriced_tokens).sum::<u64>(), 32);
        assert!((report.profiles.iter().map(|p| p.windows[1].cost_usd).sum::<f64>() - report.windows[1].cost_usd).abs() < 1e-12);
    }

    #[test]
    fn codex_preserves_session_and_changed_turn_folders_for_profile_attribution() {
        let token = |n| serde_json::json!({"type":"event_msg", "timestamp":"2026-10-23T20:00:00Z", "payload":{"type":"token_count", "info":{
            "last_token_usage":{"input_tokens":n,"output_tokens":1}, "total_token_usage":{"input_tokens":n,"output_tokens":n}
        }}}).to_string();
        let parsed = parse_codex(&[
            serde_json::json!({"type":"session_meta", "payload":{"id":"demo", "cwd":"/work/app"}}).to_string(),
            serde_json::json!({"type":"turn_context", "payload":{"model":"gpt-6.1-sol"}}).to_string(), token(10),
            serde_json::json!({"type":"turn_context", "payload":{"cwd":"/work/other", "model":"gpt-6.1-sol"}}).to_string(), token(20),
        ].join("\n"));
        assert_eq!(parsed.entries[0].cwd.as_deref(), Some("/work/app"));
        assert_eq!(parsed.entries[1].cwd.as_deref(), Some("/work/other"));
    }

    #[test]
    fn other_tools_have_none() {
        let mut c = UsageCache::new();
        assert!(c.usage(&kind("gemini"), None, NOW).is_none());
        assert!(!readable("gemini") && readable("claude") && readable("codex"));
    }
}
