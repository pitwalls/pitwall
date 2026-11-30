# Standalone extension sources and retained app assets

C4, Notes and Agention source builds live in their independent repositories:

| Source | Initial exported source commit |
| --- | --- |
| [Agention](https://github.com/pitwalls/pitwall-agention) | `87c72935a4f3a65ea416564e51e29a5a41d64d8b` |
| [Notes](https://github.com/pitwalls/pitwall-notes) | `e01b6e5d098ef42c944a157c37d5961ab206db64` |
| [C4](https://github.com/pitwalls/pitwall-c4) | `a80e11db0744e555a432a410bdab3ba03b87f72a` |

Main retains the public SDK, macros, harness, starters, generic runtime and
host compatibility tests. It has no repository-root `tiles/` or `extensions/`
authoring folder and does not compile these three extensions. Destination CI
must pass before the cutover merges; removing the old jobs is part of that
coordinated cutover, rather than a way to waive their checks.

## Layout and compatibility

- `crates/pitwall-app/assets/extensions/` holds bundled runtime payloads:
  Agention and the unchanged legacy demo adapter. The latter stays available
  until the separate adapter-removal step. Installed OS resource folders and
  users' data folders keep their existing runtime names.
- `crates/pitwall-app/tests/fixtures/extensions/{c4,notes}/` holds opaque
  compatibility components, manifests, schemas, licenses, icons and media.
  C4 document fixtures are under `c4/documents/`; its font license is retained
  under `c4/licenses/`. Authoring source and build inputs stay in C4's repository.
- Host-owned Setup, fake-API, upgrade and fake-agent expectations are under
  `tests/fixtures/extensions/agention/test/`. The generic runner resolves its
  payload from the app bundle, so there is one mutable bundled copy.
- The legacy adapter's host expectations also live under test fixtures and are
  combined with its runtime payload only in temporary test data.

The app's internal `src/tiles/` implementation stays in main. No installed data,
secret, permission decision, identity, enabled state, update or rollback policy
changes as part of this relocation.

## Initial provenance and future imports

`assets/extensions/bundled.lock.json` records every retained file's SHA-256,
size and initial provenance. Git-tracked bytes are copied unchanged from the
reviewed `8006f85652110e870242ddd1c13e97011c9f91d1` tree, with their original
paths and blob IDs. Notes' previously ignored component is instead compared
byte for byte with the already-reviewed local `notes-0.1.0.pwtile` package
(`1ad25f50f47114935cb3219c84f250de8221e258ea1b4f5650f025796d16c65d`).
It is recorded as a local-package artifact with source context, not a
Git-tracked binary or an independently reproducible build.

This first move introduces no new external artifact bytes, production key or
publisher trust decision. The initial receipt explicitly says relocation and
`reproducible: false`.

Any later external artifact import must verify the package size, SHA-256 and
signature against an explicitly pinned publisher public key before unpacking.
An embedded package key is not a trust pin. Check identity, version, minimum
runtime and current component imports/exports, then update payload and receipt
together in a reviewed change. Record immutable source and SDK/runtime commits,
package and signature URLs, package hash, publisher key and key ID. Use one
canonical artifact per published version. The initial relocation receipt is
not an external-artifact importer or permission to replace bytes by updating
their hash alone. App builds consume checked-in assets offline.

## Required checks

`python3 scripts/check-extension-assets.py` checks the exact retained inventory,
hashes, Git-blob records, component headers, manifest identities, native fixture
payload resolution and absence of authoring/build material. It also refuses the
two removed root folders. It performs no network access or guest build.

Required Linux CI checks every retained manifest/component with the current CLI
and starts each component with the current host, both compiled and cached.
Required macOS CI runs the components under the app's hardened-runtime
entitlements. The workspace's native tests retain bundle staging, install,
update, Go back, data/key preservation, Setup and fake-agent environment checks.
All use temporary data and synthetic services; they need no live account or
production signing key. Authoring build, harness and dependency fences belong
to each standalone repository's own required CI.
