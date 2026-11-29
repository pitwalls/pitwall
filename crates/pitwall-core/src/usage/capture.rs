//! Claude's documented status-line rate limits, stored without the rest of
//! the status-line payload. No credentials, network requests or config writes.
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::{Limit, Usage};
use crate::paths::Paths;

pub const CAPTURE_ENV: &str = "PITWALL_CAPTURE_CLAUDE_LIMITS";
#[derive(Serialize, Deserialize)]
struct Snapshot { at: u64, limits: Vec<Recorded> }
#[derive(Serialize, Deserialize)]
struct Recorded { percent: f64, minutes: u64, reset: Option<u64> }
pub fn account_tag(account: Option<&str>) -> String {
    account.unwrap_or(crate::accounts::DEFAULT).bytes().map(|b| format!("{b:02x}")).collect()
}
fn file(paths: &Paths, account: Option<&str>) -> PathBuf {
    // Account ids are data, never path segments.
    let key = account_tag(account);
    paths.root().join("usage").join(format!("claude-{key}.json"))
}
pub fn record(paths: &Paths, account: Option<&str>, payload: &Value, at: u64) -> std::io::Result<bool> {
    let Some(rates) = payload.get("rate_limits") else { return Ok(false) };
    let mut limits = vec![];
    for (key, minutes) in [("five_hour", 300), ("seven_day", 10080)] {
        let Some(v) = rates.get(key) else {continue};
        let Some(percent) = v.get("used_percentage").and_then(Value::as_f64).filter(|p| p.is_finite() && (0. ..=100.).contains(p)) else {continue};
        let reset = v.get("resets_at").and_then(Value::as_u64).and_then(|s| s.checked_mul(1000));
        limits.push(Recorded {percent, minutes, reset});
    }
    if limits.is_empty() {return Ok(false)}
    let path = file(paths, account);
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec(&Snapshot {at, limits})?;
    std::fs::write(&tmp, bytes)?;
    let result = std::fs::rename(&tmp, &path);
    if result.is_err() {let _ = std::fs::remove_file(tmp);}
    result.map(|_| true)
}
pub fn apply(paths: &Paths, account: Option<&str>, usage: &mut Usage) {
    let Ok(bytes) = std::fs::read(file(paths, account)) else {return};
    let Ok(snapshot) = serde_json::from_slice::<Snapshot>(&bytes) else {return};
    usage.limits = snapshot.limits.into_iter().filter(|l| l.percent.is_finite() && (0. ..=100.).contains(&l.percent) && matches!(l.minutes, 300 | 10080)).map(|l| Limit {used_percent: l.percent, window_minutes: l.minutes, resets_at: l.reset}).collect();
    if !usage.limits.is_empty() { usage.limits_at = Some(snapshot.at); }
}

/// Conservative opt-in: never override a configured status line, execute a
/// project command, or infer project trust. Unreadable/malformed config skips
/// capture. Parent folders are checked because Claude can load their settings.
pub fn allowed(config_dir: &Path, cwd: &Path, managed_files: &[PathBuf]) -> bool {
    let mut files = vec![config_dir.join("settings.json"), config_dir.join("settings.local.json")];
    for dir in cwd.ancestors() {
        files.push(dir.join(".claude/settings.json"));
        files.push(dir.join(".claude/settings.local.json"));
    }
    files.extend_from_slice(managed_files);
    files.into_iter().all(|p| match std::fs::read(&p) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes).ok().is_some_and(|v| v.is_object() && v.get("statusLine").is_none()),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}

pub fn for_launch(kind: &crate::kind::AgentKind, cwd: &Path, env: &[(String, String)]) -> bool {
    if cfg!(windows) || kind.id != "claude" || !env.iter().any(|(k,v)| k == CAPTURE_ENV && !v.is_empty()) {return false;}
    if kind.command.trim() != "claude" || kind.new_args.iter().chain(&kind.resume_args).any(|a| a.starts_with("--settings") || a.starts_with("--setting-sources")) {return false;}
    let dir = env.iter().rev().find(|(k,_)| k == "CLAUDE_CONFIG_DIR").map(|(_,v)| PathBuf::from(v))
        .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from))
        .unwrap_or_else(|| crate::paths::home().join(".claude"));
    let dir = if dir.is_absolute() {dir} else {cwd.join(dir)};
    let base = if cfg!(target_os = "macos") {PathBuf::from("/Library/Application Support/ClaudeCode")} else {PathBuf::from("/etc/claude-code")};
    let mut managed = vec![base.join("managed-settings.json")];
    match std::fs::read_dir(base.join("managed-settings.d")) {
        Ok(files) => for f in files {let Ok(f)=f else {return false}; if f.path().extension().is_some_and(|e| e == "json") {managed.push(f.path());}},
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
        Err(_) => return false,
    }
    allowed(&dir, cwd, &managed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn claude_capture_is_account_scoped_optional_validated_and_reopened() {
        let t = crate::testing::TempDir::new("claude-limits");
        let paths = Paths::new(t.path());
        let payload = json!({"session_id":"must-not-be-stored", "cwd":"private", "rate_limits": {"five_hour":{"used_percentage":37.5,"resets_at":12345}}});
        assert!(record(&paths, Some("account/../one"), &payload, 9000).unwrap());
        let mut u = Usage::default();
        apply(&Paths::new(t.path()), Some("account/../one"), &mut u);
        assert_eq!(u.limits.len(), 1);
        assert_eq!(u.limits[0].window_minutes, 300);
        assert_eq!(u.limits[0].used_percent, 37.5);
        assert_eq!(u.limits[0].resets_at, Some(12_345_000));
        assert_eq!(u.limits_at, Some(9000));
        let stored = std::fs::read_to_string(file(&paths, Some("account/../one"))).unwrap();
        assert!(!stored.contains("private")); assert!(!stored.contains("session_id"));
        let mut other = Usage::default(); apply(&paths, None, &mut other); assert!(other.limits.is_empty());
        assert!(!record(&paths, None, &json!({"rate_limits":{"five_hour":{"used_percentage":101}}}), 9001).unwrap());
        assert!(!record(&paths, None, &json!({"context_window":{"used_percentage":40}}), 9001).unwrap());
        assert!(record(&paths, None, &json!({"rate_limits":{"seven_day":{"used_percentage":0}}}), 9002).unwrap());
        apply(&paths, None, &mut other); assert_eq!(other.limits[0].window_minutes, 10080); assert_eq!(other.limits[0].used_percent, 0.);
    }
    #[test]
    fn claude_capture_preserves_custom_user_project_and_managed_statuslines() {
        let t = crate::testing::TempDir::new("claude-config");
        let config = t.path().join("config"); let cwd = t.path().join("project/child");
        std::fs::create_dir_all(&config).unwrap(); std::fs::create_dir_all(&cwd).unwrap();
        // Use an isolated path chain; allowed() only reads config JSON, never executes it.
        assert!(allowed(&config, &cwd, &[]));
        std::fs::write(config.join("settings.json"), r#"{"statusLine":{"command":"must never run"}}"#).unwrap();
        assert!(!allowed(&config, &cwd, &[]));
        std::fs::write(config.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        let project = t.path().join("project/.claude"); std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("settings.local.json"), r#"{"statusLine":null}"#).unwrap();
        assert!(!allowed(&config, &cwd, &[]));
        std::fs::remove_file(project.join("settings.local.json")).unwrap();
        let managed = t.path().join("managed.json"); std::fs::write(&managed, "malformed").unwrap();
        assert!(!allowed(&config, &cwd, std::slice::from_ref(&managed)));
        std::fs::write(&managed, r#"{"statusLine":{"command":"policy"}}"#).unwrap();
        assert!(!allowed(&config, &cwd, &[managed]));
        std::fs::write(config.join("settings.json"), "[]").unwrap();
        assert!(!allowed(&config, &cwd, &[]));
    }
}
