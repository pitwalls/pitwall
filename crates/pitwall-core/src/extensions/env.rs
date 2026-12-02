//! The agent environment (`agents.env`; docs/spec/tile-sdk/
//! platform-services.md §14.6): variables an extension's component sets on
//! the agents Pitwall starts in the projects it is on for.
//!
//! - The manifest names the variables in the permission
//!   (`"agents.env": {"reason": …, "names": ["X_URL"]}`), and the permission
//!   screen shows them as written ([`parse_names`]). Names Pitwall or the
//!   agent uses for its own setup are refused ([`refused`]).
//! - The component sets the whole set with `agents.set-env`; each value is
//!   a literal, a plain setting (`{setting:KEY}`, never a secret) or the
//!   agent's own identity (`{agent_name}`, `{agent_id}`, `{project}`),
//!   checked by [`check_set`].
//! - Pitwall fills the values for each agent it starts ([`expand`]); the
//!   engine applies them only in the projects the extension is on for
//!   ([`TileEnv`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{name_form, permissions, SettingDef, SettingKind, SETTING_PLACEHOLDER};

/// The most names the permission lists, and the most variables in a set.
pub const MAX_VARS: usize = 16;
/// A variable's name, in characters.
pub const MAX_NAME: usize = 64;
/// A value as set (before it is filled in), in characters.
pub const MAX_VALUE: usize = 1000;

/// The identity placeholders a value may use, filled in for each agent:
/// its name, Pitwall's id for its session, its project's folder name
/// (each in [`name_form`]).
pub const IDENTITY: [&str; 3] = ["{agent_name}", "{agent_id}", "{project}"];

/// One variable as the component set it: its name and its value as a
/// template ([`expand`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Var {
    pub name: String,
    pub value: String,
}

/// Why `name` may never be set by an extension, in a few words: Pitwall's
/// own, a program's start-up, loader and runtime variables, proxies, and
/// agent kinds' own keys and addresses. `None` when it may.
pub fn refused(name: &str) -> Option<&'static str> {
    const SETUP: [&str; 13] = ["PATH", "HOME", "SHELL", "USER", "LOGNAME", "TERM", "COLORTERM", "PWD", "TMPDIR", "LANG", "IFS", "ENV", "BASH_ENV"];
    const RUNTIME: [&str; 12] = ["NODE_OPTIONS", "NODE_PATH", "NODE_EXTRA_CA_CERTS", "PYTHONPATH", "PYTHONSTARTUP", "PYTHONHOME", "RUBYOPT", "RUBYLIB", "PERL5OPT", "PERL5LIB", "ZDOTDIR", "JAVA_TOOL_OPTIONS"];
    const TRUST: [&str; 4] = ["SSL_CERT_FILE", "SSL_CERT_DIR", "REQUESTS_CA_BUNDLE", "CURL_CA_BUNDLE"];
    const KINDS: [&str; 15] = ["ANTHROPIC_", "OPENAI_", "CLAUDE_", "CODEX_", "GEMINI_", "GOOGLE_", "AWS_", "COPILOT_", "GITHUB_", "GH_", "CURSOR_", "AMP_", "QWEN_", "OPENCODE_", "AIDER_"];
    if name.starts_with("PITWALL_") {
        return Some("Pitwall's own");
    }
    if ["LD_", "DYLD_", "LC_"].iter().any(|p| name.starts_with(p)) || SETUP.contains(&name) {
        return Some("one starting a program depends on");
    }
    if RUNTIME.contains(&name) || TRUST.contains(&name) {
        return Some("one that changes what a program loads or trusts");
    }
    if name.ends_with("_PROXY") || name == "NO_PROXY" {
        return Some("a proxy");
    }
    if name.starts_with("GIT_") {
        return Some("one Pitwall sets for git");
    }
    if KINDS.iter().any(|p| name.starts_with(p)) {
        return Some("one an agent uses for its own login or server");
    }
    None
}

/// Why `name` isn't a variable name an extension may set; `None` when it
/// is.
fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= MAX_NAME
        && name.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if !ok {
        return Err(format!("variable “{name}” must be upper-case letters, digits and _, at most {MAX_NAME}"));
    }
    if let Some(why) = refused(name) {
        return Err(format!("variable “{name}” is {why}: an extension may not set it"));
    }
    Ok(())
}

/// The `agents.env` permission's `names`: it must be an object with the
/// reason and 1 to [`MAX_VARS`] names, each one an extension may set.
pub fn parse_names(v: Option<&Value>) -> Result<Vec<String>, String> {
    let what = permissions::AGENTS_ENV;
    match v.and_then(|p| p.get(what)) {
        None => Ok(vec![]),
        Some(Value::Object(o)) => match o.get("names") {
            Some(Value::Array(list)) => {
                if list.is_empty() {
                    return Err(format!("permission “{what}” needs at least one name in \"names\""));
                }
                if list.len() > MAX_VARS {
                    return Err(format!("permission “{what}” lists more than {MAX_VARS} names"));
                }
                let mut out: Vec<String> = Vec::new();
                for n in list {
                    let n = n.as_str().ok_or(format!("permission “{what}”: \"names\" must be variable names (strings)"))?;
                    check_name(n).map_err(|e| format!("permission “{what}”: {e}"))?;
                    if out.iter().any(|o| o == n) {
                        return Err(format!("permission “{what}” lists “{n}” twice"));
                    }
                    out.push(n.to_string());
                }
                Ok(out)
            }
            _ => Err(format!("permission “{what}” needs \"names\": the variables it sets on agents, like [\"MY_SERVER_URL\"]")),
        },
        Some(_) => Err(format!("permission “{what}” must be an object with your reason and its \"names\" ({{\"reason\": …, \"names\": [\"MY_SERVER_URL\"]}})")),
    }
}

/// The setting keys value `t` names with `{setting:KEY}`.
fn setting_keys(t: &str) -> Vec<&str> {
    t.match_indices(SETTING_PLACEHOLDER).filter_map(|(i, _)| t[i + SETTING_PLACEHOLDER.len()..].split_once('}').map(|(k, _)| k)).collect()
}

/// Why value `t` of variable `name` can't be used: a secret, a setting the
/// manifest doesn't have, another placeholder or a brace left over, a
/// control character, too long.
fn check_value(name: &str, t: &str, settings: &[SettingDef]) -> Result<(), String> {
    if t.chars().count() > MAX_VALUE || t.chars().any(char::is_control) {
        return Err(format!("the value of {name} must be one line of at most {MAX_VALUE} characters"));
    }
    let mut rest = t.to_string();
    for p in IDENTITY {
        rest = rest.replace(p, "");
    }
    for key in setting_keys(t) {
        match settings.iter().find(|s| s.key == key) {
            None => return Err(format!("the value of {name} names setting “{key}”, which the manifest doesn't have")),
            Some(s) if s.kind == SettingKind::Secret => return Err(format!("the value of {name} names secret “{key}”: secrets are never given to agents")),
            Some(_) => rest = rest.replace(&format!("{SETTING_PLACEHOLDER}{key}}}"), ""),
        }
    }
    if rest.contains('{') || rest.contains('}') {
        return Err(format!("the value of {name} may only use {}, {{setting:KEY}} and plain text without braces", IDENTITY.join(", ")));
    }
    Ok(())
}

/// The set `vars` a component asks for, checked: at most [`MAX_VARS`],
/// each name once and one of the permission's `names`, each value
/// [`check_value`]. The first refusal, in plain words.
pub fn check_set(names: &[String], settings: &[SettingDef], vars: &[(String, String)]) -> Result<Vec<Var>, String> {
    if vars.len() > MAX_VARS {
        return Err(format!("at most {MAX_VARS} variables"));
    }
    let mut out: Vec<Var> = Vec::new();
    for (name, value) in vars {
        if !names.iter().any(|n| n == name) {
            return Err(format!("“{name}” isn't one of the names its \"agents.env\" permission lists"));
        }
        if out.iter().any(|v| v.name == *name) {
            return Err(format!("“{name}” is there twice"));
        }
        check_value(name, value, settings)?;
        out.push(Var { name: name.clone(), value: value.clone() });
    }
    Ok(out)
}

/// An agent, as its variables are filled in.
#[derive(Debug, Clone, Copy)]
pub struct Agent<'a> {
    /// Its name.
    pub name: &'a str,
    /// Pitwall's id for it (its session, kept across restarts).
    pub id: &'a str,
    /// Its project's folder (the last part is used).
    pub project: &'a str,
}

/// Value `t` for agent `a`: each identity placeholder replaced by its fact
/// in [`name_form`], each `{setting:KEY}` by the setting in `settings`.
/// `None` when it names a setting that isn't set (the variable isn't set
/// then).
pub fn expand(t: &str, a: Agent, settings: &BTreeMap<String, String>) -> Option<String> {
    let project = a.project.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
    let mut out = t.replace("{project}", &name_form(project)).replace("{agent_id}", &name_form(a.id)).replace("{agent_name}", &name_form(a.name));
    for key in setting_keys(t) {
        let v = settings.get(key).filter(|v| !v.trim().is_empty() && !v.chars().any(char::is_control))?;
        out = out.replace(&format!("{SETTING_PLACEHOLDER}{key}}}"), v);
    }
    Some(out)
}

/// One extension's agent environment as the engine applies it: the set
/// its component asked for, its plain settings as the user set them, and
/// the projects (folders) it is off for. Kept only for an extension that
/// is on and granted `agents.env`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TileEnv {
    /// Native-approved public CA only; never set through the extension ABI.
    pub local_https_ca: Option<ApprovedAgentCa>,
    /// The extension's id.
    pub ext: String,
    pub vars: Vec<Var>,
    pub settings: BTreeMap<String, String>,
    pub projects_off: Vec<String>,
}

/// Public trust material from a reviewed, host-owned local-server identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedAgentCa {
    pub certificate_der: Vec<u8>,
    pub fingerprint: String,
}

impl TileEnv {
    /// It applies to agents of `project`.
    pub fn on_in(&self, project: &str) -> bool {
        let p = project.trim_end_matches(['/', '\\']);
        !self.projects_off.iter().any(|o| o.trim_end_matches(['/', '\\']) == p)
    }

    /// The variables it sets on agent `a` (none when it is off in its
    /// project; one naming a setting that isn't set is left out).
    pub fn for_agent(&self, a: Agent) -> Vec<(String, String)> {
        if !self.on_in(a.project) {
            return vec![];
        }
        self.vars.iter().filter_map(|v| Some((v.name.clone(), expand(&v.value, a, &self.settings)?))).collect()
    }
}

/// A short digest of the variables an agent gets (what it started under).
pub fn digest(vars: &[(String, String)]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (k, v) in vars {
        for part in [k.as_bytes(), &[0], v.as_bytes(), &[0xff]] {
            for b in part {
                h ^= *b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Vec<SettingDef> {
        let m = super::super::parse(r#"{"id": "x", "name": "X", "settings": [{"key": "server", "type": "url", "label": "Server"}, {"key": "key", "type": "secret", "label": "Key"}]}"#).unwrap();
        m.settings
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn set(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }

    /// The names come from the permission; bad and reserved ones are
    /// refused with a reason.
    #[test]
    fn names_are_read_and_bad_or_reserved_ones_refused() {
        let p = |names: &str| parse_names(Some(&serde_json::from_str::<Value>(&format!(r#"{{"agents.env": {{"reason": "r", "names": {names}}}}}"#)).unwrap()));
        assert_eq!(p(r#"["X_URL", "X_AGENT"]"#).unwrap(), ["X_URL", "X_AGENT"]);
        assert!(p("[]").unwrap_err().contains("at least one"));
        assert!(p(r#"["lower"]"#).unwrap_err().contains("upper-case"));
        assert!(p(r#"["X-Y"]"#).unwrap_err().contains("upper-case"));
        assert!(p(r#"["X", "X"]"#).unwrap_err().contains("twice"));
        for reserved in ["PATH", "HOME", "PITWALL_TOKEN", "LD_PRELOAD", "DYLD_INSERT_LIBRARIES", "NODE_OPTIONS", "HTTPS_PROXY", "NO_PROXY", "ANTHROPIC_BASE_URL", "OPENAI_API_KEY", "CLAUDE_CONFIG_DIR", "CODEX_HOME", "COPILOT_HOME", "GITHUB_TOKEN", "GH_TOKEN", "CURSOR_API_KEY", "AMP_API_KEY", "QWEN_API_KEY", "OPENCODE_CONFIG", "AIDER_OPENAI_API_KEY", "GIT_SSH_COMMAND"] {
            assert!(p(&format!(r#"["{reserved}"]"#)).unwrap_err().contains("may not set"), "{reserved}");
        }
        let many: Vec<String> = (0..17).map(|i| format!("\"X_{i}\"")).collect();
        assert!(p(&format!("[{}]", many.join(","))).unwrap_err().contains("more than 16"));
        assert!(parse_names(Some(&serde_json::json!({"agents.env": "just a reason"}))).unwrap_err().contains("must be an object"));
        assert!(parse_names(Some(&serde_json::json!({"agents.env": {"reason": "r"}}))).unwrap_err().contains("needs \"names\""));
    }

    /// Every shipped agent's account directory stays under Pitwall's
    /// control, including kinds added after this permission was built.
    #[test]
    fn agents_account_directories_cannot_be_overridden() {
        let t = crate::testing::TempDir::new("env-kinds");
        for kind in crate::kind::load_kinds(t.path()) {
            if let Some(name) = kind.account_env {
                assert!(check_name(&name).is_err(), "{} uses {name} for its login", kind.id);
            }
        }
    }

    /// A set: literals, plain settings and the identity pass; a secret, a
    /// name not in the permission, an unknown placeholder are refused.
    #[test]
    fn a_set_is_checked() {
        let n = names(&["X_URL", "X_AGENT", "X_SESSION", "X_MODE"]);
        let s = settings();
        let ok = check_set(&n, &s, &set(&[("X_URL", "{setting:server}"), ("X_AGENT", "{project}"), ("X_SESSION", "{agent_id}"), ("X_MODE", "fast {agent_name}")])).unwrap();
        assert_eq!(ok.len(), 4);
        assert!(check_set(&n, &s, &[]).unwrap().is_empty(), "an empty set clears");
        assert!(check_set(&n, &s, &set(&[("X_URL", "{setting:key}")])).unwrap_err().contains("secrets are never given to agents"));
        assert!(check_set(&n, &s, &set(&[("OTHER", "x")])).unwrap_err().contains("isn't one of the names"));
        assert!(check_set(&n, &s, &set(&[("PATH", "x")])).unwrap_err().contains("isn't one of the names"));
        assert!(check_set(&n, &s, &set(&[("X_URL", "{home}")])).unwrap_err().contains("may only use"));
        assert!(check_set(&n, &s, &set(&[("X_URL", "{setting:nope}")])).unwrap_err().contains("doesn't have"));
        assert!(check_set(&n, &s, &set(&[("X_URL", "a\nb")])).unwrap_err().contains("one line"));
        assert!(check_set(&n, &s, &set(&[("X_URL", "a"), ("X_URL", "b")])).unwrap_err().contains("twice"));
    }

    /// Values are filled in per agent, and only in the projects it is on
    /// for.
    #[test]
    fn values_are_filled_in_per_agent_and_project() {
        let env = TileEnv {
            ext: "x".into(),
            vars: vec![Var { name: "X_URL".into(), value: "{setting:server}/v1".into() }, Var { name: "X_AGENT".into(), value: "{project}".into() }, Var { name: "X_WHO".into(), value: "{agent_name}@{agent_id}".into() }],
            settings: [("server".to_string(), "http://localhost:9".to_string())].into(),
            projects_off: vec!["/p/off".into()],
            local_https_ca: None,
        };
        let a = Agent { name: "Fix Bug", id: "A1", project: "/p/Web App/" };
        assert_eq!(env.for_agent(a), [("X_URL".to_string(), "http://localhost:9/v1".to_string()), ("X_AGENT".into(), "web-app".into()), ("X_WHO".into(), "fix-bug@a1".into())]);
        assert!(env.for_agent(Agent { project: "/p/off/", ..a }).is_empty());
        let unset = TileEnv { settings: BTreeMap::new(), ..env };
        assert_eq!(unset.for_agent(a).len(), 2, "a setting not set: that variable is left out");
    }
}
