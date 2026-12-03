//! Native programs an extension may request (services.md §13.2). Patterns
//! bound the request; a resolved command still needs the user's exact
//! command approval before anything runs. No shell is involved.

pub mod supervisor;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{SettingDef, SettingKind};

pub const MAX_PATTERNS: usize = 16;
pub const MAX_PROGRAMS: usize = 4;
pub const MAX_ARGS: usize = 128;
pub const MAX_TEXT: usize = 8192;
pub const OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permission {
    pub commands: Vec<Pattern>,
    pub downloads: Vec<String>,
}

/// A value the component may give a program. A secret is only a setting
/// key; the host reads its value after approval, immediately before spawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnvValue {
    Text(String),
    Secret(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, EnvValue)>,
    pub cwd: Option<String>,
    pub private_output: bool,
}

/// A checked request handed from the tile worker to its host. The host
/// resolves PATH and asks the user without blocking that worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Run { task: u32, command: Command, timeout_ms: u32 },
    Start { name: String, command: Command, listen: Option<String> },
    Stop { name: String },
    Download { task: u32, url: String, sha256: String, to: String, unpack: String, unpacked_sha256: Option<String> },
}

impl Request {
    /// Always also binds the execution mode and temporary HTTP scope;
    /// changing only listen must not grant access to another local server.
    pub fn approval_key(&self, command: &Prepared) -> String {
        use sha2::{Digest, Sha256};
        let scope = match self {
            Self::Run { timeout_ms, .. } => format!("run:{timeout_ms}"),
            Self::Start { listen, .. } => format!("start:{}", listen.as_deref().unwrap_or("")),
            _ => "not-a-command".into(),
        };
        format!("{:x}", Sha256::digest(format!("{}:{scope}", command.key()).as_bytes()))
    }
}

/// The command named on the approval sheet. Paths are canonical, secrets
/// are references, and `key` includes every fact that could change what
/// runs. Never include the secret's value in this structure or its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepared {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, EnvValue)>,
    pub cwd: PathBuf,
    pub private_output: bool,
}

impl Prepared {
    pub fn key(&self) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(serde_json::to_vec(self).expect("command serializes")))
    }

    pub fn line(&self) -> String {
        let mut argv = vec![self.program.to_string_lossy().into_owned()];
        argv.extend(self.args.clone());
        super::plan::line(&argv)
    }

    /// Variables as the user sees them, without reading a secret.
    pub fn variables(&self) -> Vec<String> {
        self.env.iter().map(|(name, value)| match value {
            EnvValue::Text(text) => format!("{name}={text}"),
            EnvValue::Secret(key) => format!("{name}=secret({key})"),
        }).collect()
    }
}

fn text_ok(text: &str) -> bool {
    text.len() <= MAX_TEXT && !text.chars().any(char::is_control)
}

fn interpreter(command: &str) -> bool {
    let base = command.rsplit(['/', '\\']).next().unwrap_or(command).to_ascii_lowercase();
    let base = base.strip_suffix(".exe").unwrap_or(&base);
    ["sh", "bash", "zsh", "fish", "dash", "ksh", "csh", "tcsh", "cmd", "powershell", "pwsh", "node", "nodejs", "deno", "bun", "ruby", "perl", "php", "lua", "java", "dotnet", "env", "xargs"].contains(&base)
        || base.starts_with("python") || base.starts_with("pypy")
}

fn command_form(command: &str) -> bool {
    if let Some(relative) = command.strip_prefix("{data}/") {
        return !relative.is_empty() && relative.split('/').all(|p| !p.is_empty() && p != "." && p != "..") && !relative.contains(['\\', '{', '}']);
    }
    !command.is_empty() && command.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && command != "." && command != ".."
}

/// Check placeholders in a pattern or request. Only the data folder and
/// plain settings may affect a program's arguments, never secrets.
pub fn expand(text: &str, data: &Path, defs: &[SettingDef], values: &BTreeMap<String, String>) -> Result<String, String> {
    if !text_ok(text) {
        return Err("A command's text must be one line of at most 8192 bytes.".into());
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let (key, after) = rest[at + 1..].split_once('}').ok_or("A command has an unfinished placeholder.")?;
        if key == "data" {
            out.push_str(&data.to_string_lossy());
        } else if let Some(key) = key.strip_prefix("setting:") {
            let setting = defs.iter().find(|s| s.key == key).ok_or_else(|| format!("A command names unknown setting “{key}”."))?;
            if setting.kind == SettingKind::Secret {
                return Err(format!("Secret “{key}” must be passed by reference in the program's environment, never in its arguments."));
            }
            let value = values.get(key).or(setting.default.as_ref()).filter(|s| text_ok(s) && !s.trim().is_empty()).ok_or_else(|| format!("Set “{}” before running its program.", setting.label))?;
            out.push_str(value);
        } else {
            return Err("Commands accept only {data} and {setting:KEY} placeholders.".into());
        }
        rest = after;
    }
    if rest.contains('}') {
        return Err("A command has an unmatched brace.".into());
    }
    out.push_str(rest);
    if !text_ok(&out) {
        return Err("A filled-in command is too long or contains a control character.".into());
    }
    Ok(out)
}

/// Parse `permissions.programs`. `check` and the permission sheet read the
/// same patterns; adding or changing one requires a new permission grant.
pub fn parse(permissions: Option<&Value>, defs: &[SettingDef]) -> Result<Option<Permission>, String> {
    let Some(value) = permissions.and_then(|v| v.get("programs")) else { return Ok(None) };
    let obj = value.as_object().ok_or("The programs permission needs an object with reason and commands.")?;
    if obj.keys().any(|k| !["reason", "commands", "downloads"].contains(&k.as_str())) {
        return Err("The programs permission accepts only reason, commands and downloads.".into());
    }
    let commands: Vec<Pattern> = serde_json::from_value(obj.get("commands").cloned().ok_or("The programs permission needs commands.")?).map_err(|e| format!("Invalid programs commands: {e}"))?;
    if commands.is_empty() || commands.len() > MAX_PATTERNS {
        return Err("The programs permission needs 1 to 16 command patterns.".into());
    }
    for p in &commands {
        if !command_form(&p.command) || !text_ok(&p.command) {
            return Err("A program must be a name on PATH or a path under {data}, never a shell command or a path elsewhere.".into());
        }
        if p.args.len() > MAX_ARGS || p.args.iter().enumerate().any(|(i, a)| !text_ok(a) || (a.contains('*') && a != "*" && a != "**") || (a == "**" && i + 1 != p.args.len())) {
            return Err("Arguments are literals, * for one argument, or ** for the rest (last only); at most 128.".into());
        }
        if interpreter(&p.command) && p.args.iter().any(|a| a == "**") {
            return Err("Shells and interpreters cannot have an unrestricted ** argument pattern.".into());
        }
        // Check the setting references even when a value has not been set.
        let values: BTreeMap<String, String> = defs.iter().map(|s| (s.key.clone(), "value".into())).collect();
        for a in &p.args {
            expand(a, Path::new("data"), defs, &values)?;
        }
    }
    let downloads: Vec<String> = serde_json::from_value(obj.get("downloads").cloned().unwrap_or_else(|| serde_json::json!([]))).map_err(|_| "programs.downloads must be a list of URL patterns.")?;
    if downloads.len() > MAX_PATTERNS { return Err("programs.downloads accepts at most 16 URL patterns.".into()); }
    for pattern in &downloads { super::downloads::check_pattern(pattern)?; }
    Ok(Some(Permission { commands, downloads }))
}

impl Permission {
    /// Match before resolving a PATH program, so an unlisted request
    /// cannot probe programs or paths on the user's computer.
    pub fn permits(&self, command: &Command, data: &Path, defs: &[SettingDef], values: &BTreeMap<String, String>) -> Result<bool, String> {
        if command.args.len() > MAX_ARGS || command.env.len() > 32 {
            return Err("A program accepts at most 128 arguments and 32 variables.".into());
        }
        let program = expand(&command.program, data, defs, values)?;
        let args = command.args.iter().map(|a| expand(a, data, defs, values)).collect::<Result<Vec<_>, _>>()?;
        for pattern in &self.commands {
            if expand(&pattern.command, data, defs, values)? != program {
                continue;
            }
            let mut i = 0;
            let mut matches = true;
            for p in &pattern.args {
                if p == "**" { i = args.len(); break; }
                if i == args.len() || (p != "*" && expand(p, data, defs, values)? != args[i]) { matches = false; break; }
                i += 1;
            }
            if matches && i == args.len() { return Ok(true); }
        }
        Ok(false)
    }

    /// Bound, canonical command for approval, without reading secrets or
    /// running anything. `data` is prepared by the host, not the guest.
    pub fn prepare(&self, command: &Command, data: &Path, defs: &[SettingDef], values: &BTreeMap<String, String>, login_path: &str) -> Result<Prepared, String> {
        if !self.permits(command, data, defs, values)? {
            return Err("This command is outside the programs patterns you granted. Nothing was run.".into());
        }
        let data = data.canonicalize().map_err(|e| format!("Can't open the extension's data folder: {e}"))?;
        let raw = expand(&command.program, &data, defs, values)?;
        let program = if command.program.starts_with("{data}/") {
            let full = PathBuf::from(&raw).canonicalize().map_err(|_| "The program is not installed in its data folder.")?;
            if !full.starts_with(&data) || !full.is_file() { return Err("The program must stay inside its data folder.".into()); }
            full
        } else {
            if raw.contains(['/', '\\']) { return Err("A program outside its data folder must be a name on PATH.".into()); }
            super::plan::resolve(&data, &raw, Some(login_path))?.canonicalize().map_err(|e| format!("Can't resolve the program: {e}"))?
        };
        let relative = command.cwd.as_deref().unwrap_or("");
        if relative.contains('\\') || Path::new(relative).components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
            return Err("The program's folder must be relative to its data folder.".into());
        }
        let cwd = data.join(relative).canonicalize().map_err(|_| "The program's folder does not exist.")?;
        if !cwd.starts_with(&data) || !cwd.is_dir() { return Err("The program's folder must stay inside its data folder.".into()); }
        let args = command.args.iter().map(|a| expand(a, &data, defs, values)).collect::<Result<Vec<_>, _>>()?;
        let mut env = Vec::new();
        for (name, value) in &command.env {
            if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || name.len() > 128 || env.iter().any(|(n, _): &(String, EnvValue)| n.eq_ignore_ascii_case(name)) {
                return Err("A program's variable names must be unique letters, digits and underscores.".into());
            }
            let value = match value {
                EnvValue::Text(text) => EnvValue::Text(expand(text, &data, defs, values)?),
                EnvValue::Secret(key) => {
                    if !defs.iter().any(|d| d.key == *key && d.kind == SettingKind::Secret) { return Err(format!("“{key}” is not one of the extension's secret settings.")); }
                    EnvValue::Secret(key.clone())
                }
            };
            env.push((name.clone(), value));
        }
        env.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(Prepared { program, args, env, cwd, private_output: command.private_output })
    }
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permission(patterns: Value) -> Result<Permission, String> {
        parse(Some(&serde_json::json!({"programs": {"reason": "Its local helper", "commands": patterns}})), &[]).map(Option::unwrap)
    }

    fn cmd(program: &str, args: &[&str]) -> Command {
        Command { program: program.into(), args: args.iter().map(|s| (*s).into()).collect(), env: vec![], cwd: None, private_output: false }
    }

    #[test]
    fn patterns_match_arguments_without_a_shell_or_path_probe() {
        let p = permission(serde_json::json!([{"command": "helper", "args": ["serve", "*", "--", "**"]}])).unwrap();
        let matched = |c: Command| p.permits(&c, Path::new("data"), &[], &BTreeMap::new()).unwrap();
        assert!(matched(cmd("helper", &["serve", "127.0.0.1:4000", "--"])));
        assert!(matched(cmd("helper", &["serve", "127.0.0.1:4000", "--", "one", "two"])));
        assert!(!matched(cmd("helper", &["remove", "127.0.0.1:4000", "--"])));
        assert!(!matched(cmd("helper", &["serve", "--"])));
        assert!(!matched(cmd("other", &["serve", "127.0.0.1:4000", "--"])));
        for bad in [serde_json::json!([{"command":"/bin/sh","args":[]}]), serde_json::json!([{"command":"sh","args":["**"]}]), serde_json::json!([{"command":"python3.14","args":["**"]}]), serde_json::json!([{"command":"{data}/../helper","args":[]}]), serde_json::json!([{"command":"helper","args":["**","later"]}])] {
            assert!(permission(bad).is_err());
        }
    }

    #[test]
    fn setting_and_secret_references_are_checked_before_approval() {
        let m = super::super::parse(r#"{"id":"x","name":"X","settings":[{"key":"address","type":"text","label":"Address","default":"local"},{"key":"token","type":"secret","label":"Token"}]}"#).unwrap();
        assert_eq!(expand("--listen={setting:address}", Path::new("data"), &m.settings, &BTreeMap::new()).unwrap(), "--listen=local");
        assert!(expand("{setting:token}", Path::new("data"), &m.settings, &BTreeMap::new()).unwrap_err().contains("reference"));
        assert!(expand("{setting:missing}", Path::new("data"), &m.settings, &BTreeMap::new()).is_err());
        let p = parse(Some(&serde_json::json!({"programs":{"reason":"r","commands":[{"command":"helper","args":["{setting:token}"]}]}})), &m.settings);
        assert!(p.unwrap_err().contains("never in its arguments"));
    }

    #[test]
    fn data_paths_are_confined_and_command_changes_ask_again() {
        let t = crate::testing::TempDir::new("program-patterns");
        let data = t.path().join("data");
        std::fs::create_dir_all(data.join("bin")).unwrap();
        std::fs::write(data.join("bin/helper"), "placeholder").unwrap();
        let p = permission(serde_json::json!([{"command":"{data}/bin/helper","args":["*"]}])).unwrap();
        let prepared = |c| p.prepare(&c, &data, &[], &BTreeMap::new(), "");
        let a = prepared(cmd("{data}/bin/helper", &["first"])).unwrap();
        let b = prepared(cmd("{data}/bin/helper", &["second"])).unwrap();
        assert_ne!(a.key(), b.key(), "Always applies to the exact arguments");
        let start = |listen: &str| Request::Start { name: "server".into(), command: cmd("{data}/bin/helper", &["first"]), listen: Some(listen.into()) };
        assert_ne!(start("127.0.0.1:7001").approval_key(&a), start("127.0.0.1:7002").approval_key(&a), "Always cannot silently grant another local service");
        assert_ne!(start("127.0.0.1:7001").approval_key(&a), Request::Run { task: 1, command: cmd("{data}/bin/helper", &["first"]), timeout_ms: 1000 }.approval_key(&a), "supervision is an approved effect too");
        let mut outside = cmd("{data}/bin/helper", &["first"]);
        outside.cwd = Some("../".into());
        assert!(prepared(outside).unwrap_err().contains("relative"));
        let mut duplicate = cmd("{data}/bin/helper", &["first"]);
        duplicate.env = vec![("TOKEN".into(), EnvValue::Text("one".into())), ("token".into(), EnvValue::Text("two".into()))];
        assert!(prepared(duplicate).is_err(), "environment duplicates are refused on every platform");
        assert!(a.program.starts_with(data.canonicalize().unwrap()));
    }

    #[test]
    fn programs_are_off_and_changed_patterns_require_a_fresh_grant() {
        use super::super::permissions::{self, Decision, Decisions, PROGRAMS};
        let manifest = |arg| super::super::parse(&serde_json::json!({"v":2,"id":"helper","name":"Helper","permissions":{"programs":{"reason":"Local helper","commands":[{"command":"helper","args":[arg]}]}}}).to_string()).unwrap();
        let (a, b) = (manifest("serve"), manifest("install"));
        let grants: Decisions = [(PROGRAMS.into(), Decision { granted: true, at: 1 })].into();
        assert!(!permissions::on_by_default(PROGRAMS));
        assert_eq!(permissions::listed(&a, PROGRAMS), ["helper serve"]);
        assert!(permissions::after_update(&a, &a, &grants).contains_key(PROGRAMS));
        assert!(!permissions::after_update(&a, &b, &grants).contains_key(PROGRAMS));
    }
}
