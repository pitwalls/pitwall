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

### Signed Agention 4 import

`scripts/import-signed-extension.py` implements the reviewed Agention 4.0.0
import boundary. Its allowed identity, version, source repository and publisher
key are pinned in `scripts/extension_artifacts.py`, independently of the package
and receipt. The caller must also name the already-reviewed package SHA-256,
source commit, SDK commit and current native runtime commit. Do not derive those
review inputs from an untrusted signature envelope.

After the operator signs the final package, run this from the destination
checkout (replace each uppercase value):

```sh
python3 scripts/import-signed-extension.py /path/to/agention-4.0.0.pwtile \
  --expect-sha256 REVIEWED_PACKAGE_SHA256 \
  --source-commit REVIEWED_SOURCE_COMMIT \
  --sdk-commit BUILD_SDK_COMMIT \
  --runtime-commit CURRENT_RUNTIME_COMMIT \
  --source-checkout /path/to/pitwall-agention \
  --checker /path/to/current/pitwall-cli
```

The adjacent `.pwtile.pwsig` is required. The importer bounds both inputs,
rejects duplicate/unknown signature fields, checks the exact Pitwall package
domain framing and verifies Ed25519 against the code-pinned publisher before
reading ZIP members. It stages bounded plain-file members and asks the current
native CLI to check and re-pack them offline. Exact member comparison with that
checked package enforces the existing Rust package rules, including rejection of
extra files that a folder check might ignore. No guest compilation,
app socket, installation, production account or private publisher key is used.

The signed archive and signature are retained under
`crates/pitwall-app/assets/extension-packages/agention/4.0.0/`, outside the
staged runtime resources. Receipt version 2 has kind
`reviewed-relocation-with-signed-imports`: it keeps the initial frozen source
context, `reproducible: false`, and every untouched relocation row. Imported
runtime members have `signed-package` origins. Every subsequent asset check
verifies the archived signature again and compares each retained runtime member
directly to the signed member bytes; changing a file and its receipt hash cannot
replace the signed artifact. Source, SDK and runtime commits are review context,
not a claim that a package signature independently attests its source build.

The developer-only `tests/fixtures/extensions/agention/test/app.json` is read
from the explicitly reviewed standalone source commit. Its separate
`reviewed-source-fixture` origin records the repository, commit, original path
and Git blob identity. It is **not** a signed package member. Other compatibility
fixtures retain their original provenance. Staged checks complete before
checkout changes; a failed final check rolls back the previous payload, receipt
and fixture. An interrupted transaction fails closed and requires restoring the
checkout before packaging.

Signed artifact verification requires OpenSSL 3 or later; it rejects Apple
LibreSSL. Discovery includes the standard Homebrew `openssl@3` paths on both Mac
architectures and Git for Windows' bundled OpenSSL. Set `PITWALL_OPENSSL` to an
explicit executable when needed. Verification uses the same fixed domain frame
as `pitwall_core::extensions::signing`, covered by its independent OpenSSL test
vector. The unchanged version-1 relocation receipt needs no crypto tool. Run
`python3 scripts/test-extension-artifacts.py` for disposable-key adversarial and
rollback regressions. Existing CLI `extension publish` validates signatures but
introduces the embedded key, so it is not a replacement for this pinned check;
`package::open(..., Some(signer))` also does not enforce publisher pinning.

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
