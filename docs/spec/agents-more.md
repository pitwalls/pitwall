# More agents

One definition file per agent in `crates/pitwall-core/agents/` (+ detection rules in
`crates/pitwall-detect/detect/` where possible). Candidates: Gemini CLI (`gemini`),
opencode (`opencode`), Aider (`aider`), Amp (`amp`), Cursor CLI
(`cursor-agent`), GitHub Copilot CLI (`copilot`), Qwen Code (`qwen`).

- Fields: `command`, `new_args`, `resume_args` (only if the CLI supports
  resuming by id), `assign_session_id`, `hooks = "none"` unless the CLI has a
  per-launch hook mechanism that doesn't modify global config, optional
  `rulesync_target` (or `rules_fallback` when rulesync has no target for
  the CLI: Pitwall writes the rules file itself, docs/spec/rules.md).
- Detection: ported from Herdr's manifests (`src/detect/manifests/` in a
  local clone of Herdr; Apache-2.0, credit in NOTICE + file header), with
  tests built from Herdr's fixtures where available.
- Checking a CLI only needs `<cli> --help` / `--version`. Never start
  interactive sessions or answer dialogs while testing, and never accept an
  update prompt (that updates the CLI).

## Restarting a conversation

Claude Code accepts a session ID at launch, so Pitwall generates and records
one as it starts it. For ordinary Codex launches on this computer, Pitwall
gets a durable empty conversation through a short app-server exchange before
the TUI launches. Pitwall records the returned ID and launches
`codex resume <id>`; this is still a fresh start with no user prompt yet.
These launches no longer depend on optional global hooks for identity.
The initial or replacement record is saved before the new terminal is
exposed to input. A save failure stops the new process and returns an error;
it never exposes an unsaved conversation. Saves are serialized with the background emitter,
without holding the agents registry lock over disk I/O.

The exchange calls `initialize`, `thread/start`, `thread/archive`, and
`thread/unarchive`. Archive/unarchive persists Codex's otherwise lazy empty
thread without adding messages, starting a model turn or pinning an automatic
title. It uses the same account folder, working directory and startup config;
the helper and its process group are stopped after the exchange, on failure,
or after 30 seconds. Startup fails if Codex's API cannot confirm the exact
durable ID, rather than launching an untracked conversation. This runs off
the UI thread. Existing conversations use their recorded IDs directly.

Direct bootstrap supports a single-executable Codex command and startup
`-c`/`--config`, `--enable`/`--disable`, model, sandbox and approval flags.
Pitwall account selection uses the same `CODEX_HOME` as the TUI. Display
flags and `--no-daemon` stay on the TUI; app-server is already a temporary
standalone process. Global SessionStart hooks can run both during bootstrap
and when the TUI resumes; neither operation starts a model turn.

Codex currently refuses `resume <id> --worktree`, even for an empty thread,
and app-server cannot select the TUI's named `--profile` config files.
Fresh Codex-managed worktrees, named CLI profiles, multiword custom command
wrappers and other startup options therefore keep their existing native
launch path and SessionStart identity reporting. Pitwall passes their options
through unchanged. Existing-worktree paths use direct bootstrap normally.

Remote providers still use the kind's own session reporting. Codex's
`SessionStart` hook reports identity there and updates status where installed.
Installing the hook and trusting it in Codex (`/hooks`) are separate steps.
Older records can lack an ID when hooks were absent or replaced by another
integration.

Restart refuses that state before stopping the existing process. It never
silently substitutes a fresh conversation, and `agent status` explains the
missing ID. Resume the intended saved conversation from the conversation
list; do not infer its identity from the newest transcript in a shared
working folder. A restart before the first conversation starts is allowed,
as is an ordinary restart with a known session ID.

## Names from the agent's own session

An agent's name follows its conversation's title, as the agent itself
records it, until the user names it (`AgentRecord::name_source`: `auto` /
`manual`). Pitwall only reads the agent's files; it never types `/rename`
or anything else into the agent.

- Where titles come from (`onboarding::latest::session_title`, under the
  kind's folder for the agent's account): Claude Code, newest of each, the
  user's `/rename` title (`custom-title`), else its generated title
  (`ai-title`), else a `summary` entry; Codex, the thread's newest name in
  `session_index.jsonl`; else the first prompt (`scan::title_of`). One
  line, at most 80 characters. Other kinds keep their names; a kind whose
  files are readable gets a branch there.
- When: on the events that can change it (UserPromptSubmit, Stop, a new
  conversation id, a turn ending as seen on screen) and once when Pitwall
  loads the agent; never by polling. Only agents on this Mac; not terminals.
- `auto` for new agents unless a name was typed in New agent (the Race
  Engineer and platform sessions keep theirs). Continuing a conversation
  from onboarding follows its title. Records from before: `auto` while the
  name is still the kind's own, otherwise `manual`.
- Renaming (sidebar, `agent.rename`, `pitwall agent rename`) sets `manual`.
  Back to the title: sidebar "Use session title" (shown when named by the
  user and a title is known) or `pitwall agent rename <agent> --auto`
  (`agent.rename { auto: true }`); with no title yet the name stays until
  there is one.
