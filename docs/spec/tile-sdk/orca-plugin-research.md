# Orca plugin research

Read-only comparison, 2026-11-29. Reviewed Orca upstream at
[`c290b7dd`](https://github.com/stablyai/orca/tree/c290b7dd2546697336b4d9e15509fbeb626de999).
These are observations and possible lessons, not adopted Pitwall design.

## Manifest, execution and isolation

Orca's root `orca-plugin.json` uses manifest format 2. Execution profiles
increase in authority: `data`, `declarative`, `sandboxed-ui`, then
`trusted-worker`. Validation rejects contributions above the declared
profile; a trusted worker requires a Node entry. The manifest carries the
minimum Orca release and host API major independently.
[Manifest reference](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-manifest.md),
[execution-profile validator](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/src/shared/plugins/contributions/plugin-execution-profile.ts).

Desktop UI frames have their own process, origin and storage, load plugin
assets, and have no direct network. Their supported bridge is
`window.orca`. A trusted worker runs out of process in Node **as the user**,
with a filtered inherited environment. That filter is not an OS sandbox:
the worker can access files and credentials as any native user program
can. Host API capabilities constrain host calls, not Node's ambient power.
[Authoring guide](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-authoring.md).

## UI contribution points, including bars

Plugins declare sidebar panels with an icon in the right activity bar,
custom file editors, commands, shortcuts, themes, syntaxes and settings.
Status-bar contributions are host-owned data: at most eight items, with
bounded text (64 characters), tooltip (256), icon, tone and a contributed
command. A worker patches its own items through `statusBar.update`; with
status items it stays alive while enabled. This is not arbitrary chrome
injection. `sidebarCards` and `taskSources` remain reserved contribution
points in the reviewed manifest.
[Manifest reference](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-manifest.md),
[status-bar schema and validation](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/src/shared/plugins/contributions/plugin-status-bar-item-contribution.ts).

## Agent events and sending

`agents.list` needs `agent:read`. Plugins follow `agent.status.changed`
and workspace events, with the corresponding read grants; payloads name
workspace/session and terminal identities. Worker-only `terminal.sendText`
needs `terminal:send` and accepts a terminal id, text and optional Enter.
This types directly; it does not have Pitwall's Next up semantics.
Terminal reading, creation and agent launching also have separate gates.
The versioned host API exposes surface-aware feature detection, strict
parameter validation and mutation auditing. A shared deny-by-default
capability gate covers desktop, headless and relay paths.
[Host API reference](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-host-api.md),
[capability gate](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/src/shared/plugins/capabilities/plugin-capability-gate.ts).

## Publishing, versions and review

The community directory discovers a public repository through its
`orca-plugin` topic and a `vX.Y.Z` tag, normally within an hour after
machine checks. A license is required. Official reviewed, community
unreviewed and full-access labels mean different things. The directory
rejects native binaries, archives and symlinks; allowed web assets do not
include TTF/OTF fonts.
[Directory submission page](https://orca.dev/plugins/add).

Catalog format 2 pins the full commit and installed-file SHA-256, minimum
runtime and declared authority/contributions. Multiple releases let old
hosts choose a compatible version. Listed versions are immutable; numeric
GitHub identities help detect renamed, transferred or recreated sources.
[Catalog reference](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-catalog.md).

An update asking for no new authority can install automatically, including
new trusted-worker code. Expanded authority waits for review. The
submission page's required `publisher` guidance lags the current generated
manifest: publisher is now derived from repository ownership and omission
is supported from Orca 1.4.246.
[Authoring and update rules](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-authoring.md),
[manifest publisher rules](https://github.com/stablyai/orca/blob/c290b7dd2546697336b4d9e15509fbeb626de999/docs/reference/plugin-manifest.md).

## Possible lessons for Pitwall

These are recommendations to consider separately:

- Make minimum runtime and SDK/ABI compatibility part of release
  validation; retain older compatible catalog releases.
- Generate API references and package validation from one registry. The
  missing Programs import in Pitwall's CLI checker showed how a second
  list can drift from the runtime.
- Keep chrome contributions bounded, host-drawn and explicitly associated
  with their background lifetime.
- Prefer event subscriptions and stable agent/session identities to
  polling. Keep queued-send semantics unless a deliberate product
  decision grants direct terminal input.
- Distinguish machine validation, human verification and native authority
  in catalog labels. Pin release bytes and publisher identity, and keep a
  takedown path.
- Check pinned schemas and source when prose disagrees; do not treat a
  discovery page as the API contract.
