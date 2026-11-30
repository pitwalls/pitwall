//! Allocate Codex's conversation through its local app-server protocol.
//! This temporary helper never starts a model turn. Archive/unarchive
//! durably writes an otherwise lazy empty thread without pinning its title
//! or adding artificial history. The TUI then resumes that exact ID.

use std::io::{BufRead, Read, Write};
use std::time::Duration;

use pitwall_core::exec::{Cmd, LocalExec};
use pitwall_core::kind::launch::{self, Plan};
use pitwall_core::provider::{LaunchSpec, PwError, Result};
use serde_json::{json, Value};

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_LINE: u64 = 1024 * 1024;
const MAX_MESSAGES: usize = 256;

/// TUI-only modes retain their native launch rather than losing options or
/// changing workspaces. Their identity still arrives through SessionStart;
/// the engine's restart guard protects records whose hook never arrived.
pub(super) fn supports(spec: &LaunchSpec) -> bool {
    let program = spec.kind.command.trim();
    spec.worktree.is_none() && !program.is_empty() && !program.chars().any(char::is_whitespace)
        && arguments(&spec.kind.new_args).is_ok()
}

/// The app-server accepts config overrides, while some TUI flags are parsed
/// but ignored before a subcommand. Translate the documented equivalents
/// so the initial thread and the TUI use the same model and permissions.
fn arguments(args: &[String]) -> Result<Vec<String>> {
    let mut result = Vec::new();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let key = match flag.as_str() {
            "-c" | "--config" | "--enable" | "--disable" => {
                let value = args.next().ok_or_else(|| PwError::other(format!("Codex {flag} needs a value")))?;
                result.extend([flag.clone(), value.clone()]);
                continue;
            }
            "-m" | "--model" => "model",
            "-p" | "--profile" => return Err(PwError::unsupported("Codex's app-server cannot select CLI --profile files. Use the account's default config.toml or -c key=value when starting a tracked conversation.")),
            "-s" | "--sandbox" => "sandbox_mode",
            "-a" | "--ask-for-approval" => "approval_policy",
            "--dangerously-bypass-approvals-and-sandbox" => {
                result.extend(["-c".into(), "sandbox_mode=\"danger-full-access\"".into(), "-c".into(), "approval_policy=\"never\"".into()]);
                continue;
            }
            "--no-daemon" | "--no-alt-screen" => continue,
            value if value.starts_with("--config=") => { result.push(flag.clone()); continue; }
            _ => return Err(PwError::unsupported("Cannot create a tracked Codex conversation with these startup options. Put the options in Codex's config file, or use -c key=value.")),
        };
        let value = args.next().ok_or_else(|| PwError::other(format!("Codex {flag} needs a value")))?;
        result.extend(["-c".into(), format!("{key}={}", json!(value))]);
    }
    result.push("app-server".into());
    Ok(result)
}

pub(super) fn create(exec: &LocalExec, spec: &LaunchSpec) -> Result<String> {
    if spec.worktree.is_some() {
        return Err(PwError::unsupported("Codex cannot resume a precreated conversation with --worktree. Create or open the worktree first, then start Codex in that folder so its conversation can be tracked reliably."));
    }
    let program = spec.kind.command.trim();
    if program.is_empty() || program.chars().any(char::is_whitespace) {
        return Err(PwError::unsupported("Codex's command must be a single executable to create a tracked conversation. Put startup options in new_args or Codex's config file."));
    }
    let args = arguments(&spec.kind.new_args)?;
    let mut argv = vec![program];
    argv.extend(args.iter().map(String::as_str));
    let env: Vec<_> = spec.env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    exec.interact(&Cmd::new(&argv).cwd(spec.cwd).env(&env).timeout(TIMEOUT), allocate)
        .map_err(|e| e.context("Could not create Codex's conversation; no untracked agent was started"))
}

pub(super) fn seeded_plan(spec: &LaunchSpec, id: String, hook: &str, capture: bool) -> Plan {
    let mut kind = spec.kind.clone();
    kind.new_args.extend(["resume".to_string(), id.clone()]);
    let mut plan = launch::plan_with_statusline(&kind, None, false, hook, spec.mcp.as_ref(), None, capture);
    plan.session_id = Some(id);
    plan
}

fn send(input: &mut dyn Write, value: Value) -> Result<()> {
    serde_json::to_writer(&mut *input, &value).map_err(|e| PwError::other(e.to_string()))?;
    input.write_all(b"\n")?;
    input.flush()?;
    Ok(())
}

fn reply(output: &mut dyn BufRead, id: u64) -> Result<Value> {
    for _ in 0..MAX_MESSAGES {
        let mut line = String::new();
        let n = (&mut *output).take(MAX_LINE + 1).read_line(&mut line)?;
        if n == 0 { return Err(PwError::other("Codex app-server closed before confirming the conversation")); }
        if n as u64 > MAX_LINE { return Err(PwError::other("Codex app-server sent an oversized reply")); }
        let value: Value = serde_json::from_str(&line).map_err(|_| PwError::other("Codex app-server sent invalid JSON"))?;
        if value.get("id").and_then(Value::as_u64) != Some(id) { continue; }
        if let Some(error) = value.get("error") {
            let message = error.get("message").and_then(Value::as_str).unwrap_or("unknown protocol error");
            return Err(PwError::other(format!("Codex app-server refused the request: {message}")));
        }
        return value.get("result").cloned().ok_or_else(|| PwError::other("Codex app-server reply has no result"));
    }
    Err(PwError::other("Codex app-server sent too many unrelated messages"))
}

fn allocate(input: &mut dyn Write, output: &mut dyn BufRead) -> Result<String> {
    send(input, json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"pitwall","version":env!("CARGO_PKG_VERSION")}}}))?;
    reply(output, 1)?;
    send(input, json!({"method":"initialized","params":{}}))?;
    // The process already runs in the requested cwd. Supplying a cwd
    // override here can persist project trust in Codex; leave that decision
    // to the user's normal TUI startup instead.
    send(input, json!({"id":2,"method":"thread/start","params":{"ephemeral":false}}))?;
    let started = reply(output, 2)?;
    let id = started.pointer("/thread/id").and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .ok_or_else(|| PwError::other("Codex app-server did not return a valid conversation ID"))?.to_string();
    if started.pointer("/thread/ephemeral").and_then(Value::as_bool) != Some(false) {
        return Err(PwError::other("Codex app-server did not create a persistent conversation"));
    }
    send(input, json!({"id":3,"method":"thread/archive","params":{"threadId":id}}))?;
    reply(output, 3)?;
    send(input, json!({"id":4,"method":"thread/unarchive","params":{"threadId":id}}))?;
    let restored = reply(output, 4)?;
    if restored.pointer("/thread/id").and_then(Value::as_str) != Some(id.as_str()) {
        return Err(PwError::other("Codex app-server restored a different conversation"));
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(id: &str) -> Vec<u8> {
        [
            json!({"id":1,"result":{}}),
            json!({"method":"thread/started","params":{"thread":{"id":id}}}),
            json!({"id":2,"result":{"thread":{"id":id,"ephemeral":false}}}),
            json!({"id":3,"result":{}}),
            json!({"id":4,"result":{"thread":{"id":id}}}),
        ].iter().map(|v| format!("{v}\n")).collect::<String>().into_bytes()
    }

    #[test]
    fn allocates_and_confirms_one_durable_thread_without_a_turn_or_title() {
        let id = "01a22b8a-0733-7872-a7ae-640b4c5c8e1d";
        let mut input = Vec::new();
        let got = allocate(&mut input, &mut recorded(id).as_slice()).unwrap();
        assert_eq!(got, id);
        let messages: Vec<Value> = String::from_utf8(input).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(messages.iter().map(|m| m["method"].as_str().unwrap()).collect::<Vec<_>>(), ["initialize", "initialized", "thread/start", "thread/archive", "thread/unarchive"]);
        assert_eq!(messages[2]["params"], json!({"ephemeral":false}), "the helper's cwd is used without a trust-changing override");
        assert_eq!(messages[3]["params"]["threadId"], id);
        assert_eq!(messages[4]["params"]["threadId"], id);
    }

    #[test]
    fn refusal_or_mismatched_restore_never_returns_an_untracked_id() {
        for reply in [
            json!({"id":1,"error":{"code":-32601,"message":"unsupported"}}),
            json!({"id":1,"result":{}}),
        ] {
            let text = format!("{reply}\n");
            assert!(allocate(&mut Vec::new(), &mut text.as_bytes()).is_err());
        }
        let text = String::from_utf8(recorded("valid-thread")).unwrap().replace(r#""id":4,"result":{"thread":{"id":"valid-thread"}}"#, r#""id":4,"result":{"thread":{"id":"other-thread"}}"#);
        assert!(allocate(&mut Vec::new(), &mut text.as_bytes()).unwrap_err().contains("different conversation"));
        for id in ["", "../another", "a\nresume", &"a".repeat(129)] {
            assert!(allocate(&mut Vec::new(), &mut recorded(id).as_slice()).is_err());
        }
    }

    #[test]
    fn replies_are_bounded_and_must_be_valid_json() {
        assert!(reply(&mut b"not json\n".as_slice(), 1).is_err());
        let oversized = vec![b'x'; MAX_LINE as usize + 1];
        assert!(reply(&mut oversized.as_slice(), 1).unwrap_err().contains("oversized"));
        let unrelated = "{\"method\":\"notification\"}\n".repeat(MAX_MESSAGES);
        assert!(reply(&mut unrelated.as_bytes(), 1).unwrap_err().contains("too many"));
    }

    #[test]
    fn bootstrap_options_match_the_tuis_config_model_and_permissions() {
        let args: Vec<String> = ["-c", "developer_instructions=\"rules\"", "-m", "custom-model", "-s", "workspace-write", "-a", "on-request", "--enable", "some_feature", "--no-daemon"].into_iter().map(String::from).collect();
        let got = arguments(&args).unwrap();
        assert_eq!(got, ["-c", "developer_instructions=\"rules\"", "-c", "model=\"custom-model\"", "-c", "sandbox_mode=\"workspace-write\"", "-c", "approval_policy=\"on-request\"", "--enable", "some_feature", "app-server"]);
        assert!(arguments(&["--profile".into(), "work".into()]).unwrap_err().contains("--profile"));
        assert!(arguments(&["--remote".into(), "unix://other".into()]).is_err());
        assert!(arguments(&["-c".into()]).is_err());
    }

    #[test]
    fn a_precreated_thread_keeps_fresh_flags_and_fresh_start_semantics() {
        use pitwall_core::kind::KindCatalog;
        use pitwall_core::provider::{LaunchIntent, TermSize};
        let mut kind = KindCatalog::new(std::path::PathBuf::from("/no/pitwall/kinds")).find("codex").unwrap();
        kind.new_args = vec!["-c".into(), "model=\"chosen-model\"".into()];
        let spec = LaunchSpec { command_argv: None, agent:"tracked", kind:&kind, cwd:"/tmp", intent:LaunchIntent::Fresh, worktree:None, size:TermSize::new(80,24), hooks:None, mcp:None, env:&[] };
        let plan = seeded_plan(&spec, "exact-id".into(), "", false);
        assert!(!plan.resumed, "there has been no user conversation yet");
        assert_eq!(plan.session_id.as_deref(), Some("exact-id"));
        assert!(plan.command_line.ends_with("resume exact-id"), "{}", plan.command_line);
        assert!(plan.command_line.contains("chosen-model"));
        assert!(supports(&spec));
        let worktree = LaunchSpec { worktree:Some("new-worktree"), ..spec };
        assert!(!supports(&worktree), "Codex-managed worktrees retain their native startup");
        let mut profile_kind = kind.clone();
        profile_kind.new_args = vec!["--profile".into(), "work".into()];
        let profile = LaunchSpec { kind:&profile_kind, worktree:None, ..worktree };
        assert!(!supports(&profile), "named CLI profiles retain their native startup");
        let mut wrapper_kind = kind.clone();
        wrapper_kind.new_args.clear();
        wrapper_kind.command = "wrapper codex".into();
        let wrapper = LaunchSpec { kind:&wrapper_kind, ..profile };
        assert!(!supports(&wrapper), "custom wrappers retain their native startup");
    }
}
