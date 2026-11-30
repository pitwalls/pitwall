# 8c removal: architecture impact audit

Read-only audit against the published runtime/SDK tree
`8006f85652110e870242ddd1c13e97011c9f91d1`, with the agreed source-cutover paths
in [source-split.md](source-split.md). No runtime, SDK, extension source or cutover file was edited.
The three standalone Python-runtime fixes have passed real Linux CI and merged.
This audit does not authorize or perform
production signing, a new artifact import, or removal of the frozen candidate.

## Keep the stated release boundary

[Migration §15.7](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/docs/spec/tile-sdk/extension-model.md#157-migration)
puts 8c in the release after Agention 3.0.0 ships, one part per PR. Source/CI
separation and byte-identical bundle/fixture relocation can finish first. Do not
mix destructive legacy removal into the path-only cutover or silently invalidate
the 8006 SDK pins. If release sequencing is deliberately changed, make that an
explicit integration decision and repeat the affected compatibility/release QA.

## Shared infrastructure must move before legacy wrappers disappear

The biggest native dependency is concrete, not just a module-name resemblance:

| New capability | Current legacy-named dependency | Removal boundary |
| --- | --- | --- |
| Programs output capture | `programs/supervisor.rs:192` takes `process::Output` | Move generic grouped-process/output types before deleting adapter process wrappers. |
| Programs clean environment | `programs/supervisor.rs:247` calls `service::minimal_env` | Retain clean environment policy, reserved loader/proxy filtering and platform-required variables under a neutral owner. |
| Programs running-elsewhere detection | `programs/supervisor.rs:261` calls `service::taken` | Preserve approval-before-detection/reach, external PID-none semantics and no-kill behavior. |
| Programs spawn | `programs/supervisor.rs:268` calls `process::start_service` | Preserve process-group/job ownership, bounded pipes, shutdown and descendant termination; delete only adapter JSON transport. |
| Programs host listen validation | `pitwall-tile-host/src/programs.rs:121` calls `service::loopback` | Move the generic loopback validator; never widen listen scope during cleanup. |
| Safe download tar extraction | `extensions/downloads.rs:164` calls `npm::unpack_program` | Keep/refactor bounded tar/ZIP transport helpers even when old npm/declarative installer paths disappear. |
| Generic update/rollback | `safe_update.rs:312,457,616` includes Programs data backup, stop/drain barrier and bounded copy | Delete service/plugin steps, not generic data-copy, previous-version rollback, pending-download barrier or cancellation semantics. |

Source references:
[Programs supervisor](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-core/src/extensions/programs/supervisor.rs#L192),
[grouped process wrapper](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-core/src/extensions/process.rs#L25),
[host listen validation](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-tile-host/src/programs.rs#L121),
[downloads](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-core/src/extensions/downloads.rs#L164),
[safe update](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-app/src/extensions/safe_update.rs#L440).

A first small 8c PR can rehome those generic helpers with focused existing
Programs/download/process-group/backup tests. That makes the later adapter and
service deletions mechanically reviewable and avoids disguising an adapter
module as permanently retained generic infrastructure.

## WIT and SDK removal is a component compatibility event

The 8006 world explicitly imports `service`. `settings.wit:34` exposes plaintext
`secret`, while `secret-set` at line 42 is the new capability that must remain.
`types.wit:1317` includes the `service-changed` event. The SDK has corresponding
Event variants and dispatch; host worker/service implementations expose them.

References:
[world import](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/sdk/pitwall-extension/wit/world.wit#L64),
[settings API](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/sdk/pitwall-extension/wit/settings.wit#L34),
[event](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/sdk/pitwall-extension/wit/types.wit#L1317),
[SDK dispatch](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/sdk/pitwall-extension/src/tile.rs#L1119).

Treat removal of these functions/interfaces/variant cases as an ABI change;
inspect actual component imports and prove compatibility rather than inferring
it from unused Rust calls. Both WIT copies must stay identical. Rebuild the
neutral host fixtures and update all three external SDK/harness pins with real
CI before importing rebuilt payloads. The opaque app assets cannot rebuild
implicitly after source separation. A temporary compatibility surface, if
chosen instead, must be explicit, bounded and retired on the documented schedule.
Do not claim an unchanged preview world number alone establishes compatibility.

## Generated forms and connections contain new host plumbing

Deleting old connections/forms wholesale would remove working new APIs:

- `tiles/setting_field.rs:43,76` reads settings through connections helpers and
  saves through `set_setting_value`.
- `tiles/view/secret_field.rs:29,64,82` uses secret presence and secure mutation
  helpers from the same module.
- `tiles/mod.rs:429,1193,1383` supplies component settings/secret metadata and
  mirrors field changes; shipped fixture setup uses those helpers too.

[Setting fields](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-app/src/tiles/setting_field.rs#L43),
[secure fields](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-app/src/tiles/view/secret_field.rs#L29),
[component settings](https://github.com/pitwalls/pitwall/blob/8006f85652110e870242ddd1c13e97011c9f91d1/crates/pitwall-app/src/tiles/mod.rs#L429).

Rehome ordinary/secret settings storage, schema validation, keyed change events
and grant-setting invalidation first. Retain `Manifest.settings` and secret field
schema types: 8c4 removes automatic form generation and old UI-only schema
attributes, not the schema used by `setting_field`, `secret_field` and settings
validation. Remove the plaintext guest method, not the host secret-store trait
needed by network headers and Programs environment references. Reject old
camelCase `agentEnv`; retain permission `agents.env` and SDK `agents::set_env`.
Explicit network/program permission refusals must survive settings edits.

## Inbox removal must preserve component contributions

Delete the adapter inbox/views, old matching/thread badges and adapter-side call
branches. Keep the new component's asks, badges, toolbar, status, tile tools and
component command dispatch. Audit shared call/permission registries by capability
branch, not only names such as `commands`, `views`, `asks` or `calls`.

Migrate old stored inbox/view leaves before strict layout deserialization:
opening a pre-removal layout should discard only those leaves, keep the rest of
the workspace, and never replace the entire settings/layout file on decode error.
Use legacy layout fixtures plus current component asks/commands tests to prove
both sides. The internal `src/tiles` runtime remains after root `tiles/` removal.

## Migration must precede activation and remain idempotent

Core currently accepts old manifest fields in its parser. Rejecting them without
a migration classification would produce a generic invalid-extension card and
lose the promised Update/Remove affordance. Keep a bounded raw legacy descriptor
path for identifying installed copies while preventing any adapter/service start.

The required result is the exact migration sentence/card from §15.7, default
connection values/secrets copied by key into the extension, non-default
connection records kept unused and named to the user, unchanged data folders and
backup history, existing grants retained, and only stale action/service/inbox
confirmation state removed. Nothing installed outside Pitwall is removed.

Do the durable migration before rescan/activation, make repeated startup safe,
and test a crash between copying metadata and setting the migration marker.
Preserve update review, key/data retention and rollback tests after moving their
fixture paths. Go back to an unsupported adapter version must be refused while
keeping the previous files/data for review or recovery.

## Focused acceptance matrix

| Removal slice | Evidence before merge |
| --- | --- |
| c1 adapter wrappers | No adapter start/JSON transport; exact migration refusal; existing grouped-process, Programs approval/revalidation/revoke and download cancellation tests pass. |
| c2 inbox/views | Legacy layout loads without its old panes; current component asks, badge counts, read-only tool restrictions and command dispatch still work. |
| c3 declarative setup | Removed keys refused; new field/secret/env/Programs flows work; off/update/remove/quit stop/drain correctly; generic backup/rollback still preserves data. |
| c4 generated forms | No automatic form for a component without Setup; host header/grants/log stay; secret-set/secure mutation preserved; plaintext settings.secret absent from WIT/SDK/reference. |
| c5 migration | Old Agention 2.0 + multiple connections + legacy demo fixture opens as migration cards, never starts removed code, copies defaults once, keeps other records/data and survives interrupted/repeated startup. |
| all slices | Host/SDK WIT equality, neutral fixtures rebuilt when ABI changes, external source CI on the new SDK pin, opaque bundle/fixture checks, docs/website and CLI reference updated with the affected PR. |

No code change or owner signing is part of this audit. Current automated candidate
checks and remaining interactive/production checkpoints are recorded in
[release-verification.md](release-verification.md). This audit does not complete
those release checkpoints.

One additional manifest handoff: check the exact rejected UI-only setting-key set
against all three current external manifests and all SDK starter templates before
making the parser strict. They still contain metadata written for the 8006
schema. Update their manifests alongside any required SDK pin change so a newly
rebuilt component is not then rejected by its unchanged manifest.
