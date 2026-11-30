# Extension release verification

Pitwall 0.9.0 and the signed Agention, C4 and Notes packages are published.
The nonempty official catalog and released-host Browse are verified in the
publication evidence below. Interactive installation, real OS secret recovery
and physical attention/focus checks remain separate.

Original consolidated candidate: Pitwall 0.9.0, commit
`9935a9100d6db3cc6693d97eda41a93bb874e770` ([PR #174](https://github.com/pitwalls/pitwall/pull/174)).
This records implementation evidence separately from production activation.
The test-only follow-up is `9d32f47ee8da43f22e29b047e5275d5ba0409bf4`;
production code and retained runtime bytes are unchanged.

## Source and runtime handoff

Agention, Notes and C4 source now lives in the public
[pitwall-agention](https://github.com/pitwalls/pitwall-agention),
[pitwall-notes](https://github.com/pitwalls/pitwall-notes) and
[pitwall-c4](https://github.com/pitwalls/pitwall-c4) repositories.
Each pins the SDK, harness and checker to commit
`8006f85652110e870242ddd1c13e97011c9f91d1`. Required destination checks pass:
Agention [39 tests](https://github.com/pitwalls/pitwall-agention/actions/runs/46321503082),
Notes [44 tests](https://github.com/pitwalls/pitwall-notes/actions/runs/46321504607),
and C4 [121 tests, one ignored](https://github.com/pitwalls/pitwall-c4/actions/runs/46321503749),
plus Wasm builds, native/harness tests, linting, dependency boundaries and extension checks.

The root `tiles/` and `extensions/` source trees are removed. The app retains
47 receipt-checked files under its assets and compatibility fixture paths.
The [exact cutover CI](https://github.com/pitwalls/pitwall/actions/runs/46326214092)
passes platform gates, neutral SDK templates, website checks and retained-component
cold/cached startup, including hardened-runtime validation. The web/demo job remains
required; only the three relocated source-build jobs were removed.

## Combined local checks

On macOS arm64, the exact consolidated commit passes:

- `cargo test --workspace -- --test-threads=1`, with zero failures.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- The offline inventory check for all 47 retained files and four payloads.
- Fourteen website tests, the full website build and 5,697 links across 54 pages.

Cargo, rustc and rustdoc were pinned to installed Rust 1.98.1 in a fresh target
directory. The local toolchain needed a process-scoped LLVM library path; no user
configuration or toolchain files changed. Nested runners appear in the test output,
so their result counts are not summed as distinct tests.

[Final platform CI](https://github.com/pitwalls/pitwall/actions/runs/46328956129)
and [build-only packaging](https://github.com/pitwalls/pitwall/actions/runs/46328956109)
record the original candidate. All three packaging jobs passed. Original macOS
native tests had one service teardown failure (962 app tests passed, one failed);
this did not reproduce in six parallel service tests across 100 scheduler seeds
each. The follow-up asserts the disabled lifecycle state before checking actual
process death and improves timeout diagnostics, preserving the ten-second deadline
and parent/child checks. Focused tests and app clippy pass. This is not a proven
production fix. Fresh [follow-up CI](https://github.com/pitwalls/pitwall/actions/runs/46332790432)
is green at exact `9d32f47e`: all seven jobs passed, including macOS/Linux/Windows,
SDK/templates and website checks. The previously failing macOS service case passes;
its app suite reports 963 passed, zero failed and 28 ignored. Existing Windows
informational groups remain subject to the qualification below.
[Follow-up packaging](https://github.com/pitwalls/pitwall/actions/runs/46332790410)
also passes on all three platforms. PR #174 merged into main at
`b1cde29681e7e46f988c6eb700b144101d3043f2` after those exact-head gates passed.

## Release lifecycle evidence

Three actual package archives pass ZIP CRC, manifest/layout, license and member
hash checks; their extracted components pass cold and cached host startup. With
disposable test identities, independent OpenSSL verification accepts three valid
signatures and rejects nine payload/domain/key controls. Test private identities
were deleted. Those fixture checks used no production private material.

Thirteen isolated native lifecycle checks cover Agention Setup, 2.0-to-3.0 permission
review and retained data/API key, install approval, publisher-key changes, rollback,
removal, reopen and crash/restart safeguards. Fake secret-store durability checks
are not a claim about real OS keychains. Package byte verification and generic
installer UI seams are recorded separately; this is not yet a clean-machine
production catalog end-to-end result.

Actual downloaded `9935a910` packaging artifacts pass ZIP CRC and included
SHA-256 checks. The `.deb`, macOS app tar and Windows MSI each contain the eleven
expected extension resources and two skills, all matching the candidate. No
extension authoring source or host fixtures appear in those inspected payloads.

| Platform / artifact | Downloaded ZIP SHA-256 |
| --- | --- |
| [Linux 15337763705](https://github.com/pitwalls/pitwall/actions/runs/46328956109/artifacts/15337763705) | `d0c7449586dc8ca80d7792fbd2c3422e09691988e53c6ceff9eb5f9c1eaa801a` |
| [macOS 15337624701](https://github.com/pitwalls/pitwall/actions/runs/46328956109/artifacts/15337624701) | `756d454a404b616c32047f552c8c64c253e143cb82d6983f225ba42fa668b23f` |
| [Windows 15337993844](https://github.com/pitwalls/pitwall/actions/runs/46328956109/artifacts/15337993844) | `05632dba16224eac14fdd0938c56a3588279cf09fd72b4df392681c1738971cb` |

The macOS app identifies version 0.9.0 and `dev.pitwall.app`. Its four binaries are
universal arm64/x86_64; local deep/strict codesign verification passes for ad-hoc
signatures, without TeamIdentifier or runtime flags. This is not Developer ID,
notarization or packaged hardened-runtime evidence. The DMG checksum and UDIF
marker pass; it was not mounted.

The MSI's embedded cabinet has seventeen classified payloads: eleven runtime
resources, two skills and four x64 PE executables. Its signatures and those of the
NSIS bootstrap/extracted executables are absent; it is unsigned. The AppImage
header and checksum pass. AppImage SquashFS and NSIS internal payloads were not
independently unpacked. Nothing was installed or launched.

The follow-up changes only a test file. Its production/resource source matches
`9935a910`, but separately built binaries are not assumed byte-identical. Fresh
producer checks and artifact IDs are separate from the downloaded-byte receipts
above. The follow-up artifact IDs are Linux `15338988835`, macOS `15340325041`
and Windows `15338949247`; all corresponding producer checks passed.

Existing Windows test groups marked not yet ported remain informational. Native
signing/ACL, catalog setup and package signing tests have passed on Windows;
this does not claim every historical Windows test is ported.

## Attention evidence

Combined headless checks exercise independent agents, exact reply routing,
hidden-input keyboard handling, collapse/reopen, popup destruction/recreation and
draft cleanup. The discovered lost-draft defect is fixed. Tests also cover profile
bar isolation and the capture toggle through a fake engine. Ten dark/light screenshots
were inspected. Actual OS focus, IME and multi-display behavior still need interactive
validation; no running user app or real agent profile was changed.

## Test portability follow-up

The Windows informational log at `9d32f47e` retains the previous core/provider/app/CLI
failure names and adds an unchanged watcher timing case plus a new capture test
that assumes inline JSON. Signing, native privacy/ACL, package, catalog setup,
draft and bar-profile persistence cases pass. The capture UI test is excluded on
Windows; it is not counted as a Windows pass.

The follow-up changes tests only. Capture assertions parse inline settings or the
actual generated JSON file for sh, PowerShell and cmd, each in an isolated child
test process with a temporary Pitwall root. Nine launch tests, five SDK-boundary
tests and core clippy pass locally. The watcher fixture now asserts that the
nested watch is registered and healthy before its only edit; missing registration
still fails explicitly, and the event deadline is unchanged. Five watcher tests
and core clippy pass locally. The readiness assertion then failed on native Windows: the parent was watched,
but its existing deeper child was not registered after ten seconds. The capture
regression passed. This test-only change exposed the gap; it did not fix the
production watcher. The production follow-up below addresses that gap.

## Production watcher follow-up

[Code change `f9b3ccea`](https://github.com/pitwalls/pitwall/commit/f9b3ccea6d39d38b5d4373b423316e42518a4bcd)
registers each directory before enumerating immediate eligible children. Initial
root enrollment stays serialized until publication, so queued events cannot be
consumed before their root is visible. Per-root ownership is deduplicated, shared
OS watches count once against the limit, and registration/removal coordinate
inactive roots and rollback. Ignored/noise paths, symlink rejection and internal
and external Git metadata/ref coverage are preserved.

Deterministic initial and dynamic regressions create descendants just before
parent watch activation while discarding backend events; both fail on the old
scan-before-watch ordering and pass on the fix. All eleven watcher tests, five
SDK-boundary tests and core all-feature/all-target clippy pass locally. Regressions
also cover overlapping roots, duplicate events, unique-path limits, rollback,
stale-root cleanup, Git metadata and required-start disappearance. Independent
source review found no blockers.

The entire watcher module is promoted to a required Windows CI step and removed
only from the duplicate informational invocation. Native Windows results and
fresh build-only app packages are required before merging this production fix;
local macOS success alone is not a Windows verification claim. Extension runtime
payloads, public SDK ABI and production catalog keys are unchanged.

## Remaining operator checkpoints

- Complete interactive installation, real OS secret storage and recovery checks
  on the released 0.9 host. The matching app and signed package assets are now
  published; their receipts, signed catalog activation and read-only Browse checks
  are recorded below.
- Complete interactive attention checks across windows and displays.
- Agention 3.0 is published. The subsequent legacy adapter/service/settings
  migration remains separate work.

Follow [the catalog signing handoff](catalog-signing-handoff.md). The authoring skill
requires: “Only the user signs: never create, read or commit a secret key.”

## Catalog activation evidence (2026-11-30)

The operator generated replacement production identities through the local
interactive setup, entered their password privately and configured the protected
`index` environment. The first keyset was never published. Only the replacement
publisher and review public identities were added to the catalog repository in
[PR #3](https://github.com/pitwalls/pitwall-extensions/pull/3), merged at
`9d072d640d666f41f2bcefc1a5a09a866b0adb14`. Publisher, current catalog,
next catalog and review roles have distinct public keys. The four fingerprints
are in [the signing handoff](catalog-signing-handoff.md).

[The first signed deployment](https://github.com/pitwalls/pitwall-extensions/actions/runs/46396923269)
succeeded from that exact catalog commit. All four public artifacts were downloaded
from the official Pages address. The runtime's real signature verifier accepted
both signatures against the provisioned current catalog root, and the strict
index and blocked-list parsers accepted both payloads. The downloaded index has
zero extensions and generation time `2026-11-30T10:11:56Z`. This is evidence of
signing and deployment, separate from a released-host Browse/install check.

| Published artifact | SHA-256 |
| --- | --- |
| `index.json` | `ef466ccbee13119029be3edb0acd2ad9b1ed57a2b0d023cdc3f7103730175e06` |
| `index.json.pwsig` | `3225ee90f4f7776813aff586086b0e19bc99d5eb1e66182e3674d667514df8cd` |
| `blocked.json` | `e62061218665228055cdedf3acf743824554b7c5527dd9babcb60c916b4475b1` |
| `blocked.json.pwsig` | `bfffee914cbce639c96f1c7b7ce29bc487cd8d71b2f3f273686426b8f716aa25` |

The verifier was compiled from host candidate commit
`226adcd880dbdd028bc207baca64013173f6bdbd` in
[PR #180](https://github.com/pitwalls/pitwall/pull/180). Its local core suite reports
642 passed and six ignored; core all-target/all-feature clippy passes with warnings
denied. This candidate pins the two catalog roots and the independent review
root. [Exact-head native CI](https://github.com/pitwalls/pitwall/actions/runs/46395897279)
passes all seven jobs. Required Windows groups include 21 catalog tests, eight
supervisor tests, nine conversation/persistence tests and five Codex protocol
tests. The 47 informational failure names exactly match the session-recovery
baseline. PR #180 merged at `d40b453c74ad14d9b45e5bdd697e96d53124419d`;
this is not yet a released-host check. The installed user app remains 0.8.0.

The three extension archives were downloaded from successful builds at their
exact source commits, and passed package structure, component and SHA-256 checks.
The operator subsequently signed all three archives. Each detached signature
verifies against the provisioned publisher, and the unchanged package hashes match
their build receipts. Private draft releases at the exact source commits contain
the packages, signatures and source/SDK/SHA-256 receipts. They are not public
first-party listings and carry no Verified maintainer review. Real OS secret-store
recovery, clean-profile Browse/install and interactive attention focus/IME/display
checks remain open.

## Published 0.9 host and packages (2026-11-30)

[Pitwall 0.9.0](https://github.com/pitwalls/pitwall/releases/tag/v0.9.0)
was published from exact source `99a90853e62d927f787aa025e75bac225a0428f4`.
Its [CI run](https://github.com/pitwalls/pitwall/actions/runs/46433578288)
passed all seven jobs, including fifteen required Windows approval tests.
The older informational Windows suites retain 47 existing failures and introduce
none compared with the preceding run. The
[producer build](https://github.com/pitwalls/pitwall/actions/runs/46433910993)
passed macOS, Linux and Windows packaging. Its publish job was skipped; the exact
verified artifacts were subsequently promoted from a private release draft.
The redundant tag-triggered build was cancelled after publication, rather than
rebuilding and attempting to create the already published release.

All six installers/archives passed ZIP CRC and producer SHA-256 checks. All nine
uploaded assets, including the combined checksums and source/build receipts,
matched the verified local files by GitHub's asset digest and size. The public
[build receipt](https://github.com/pitwalls/pitwall/releases/download/v0.9.0/BUILD_RECEIPT.json)
records every producer artifact and asset hash. The downloaded macOS app reports
0.9.0, contains universal arm64/x86_64 binaries and passes deep/strict codesign
verification. Its signature is ad-hoc, not Developer ID or notarization. The
Windows installer has no Authenticode certificate table.

The actual packaged macOS app was launched on a separate disposable profile with
an empty project list marked onboarded, equivalent to choosing Skip. No existing
agent was imported. Its extension inventory starts empty; its only new agent is
a QA shell. Live CLI checks moved Race Engineer to the bottom bar, added and
removed Codex usage, and reset the bars to the original QA defaults. This did not
change the installed user app or its profile. It is not a completed interactive
extension install or real Keychain recovery check. The earlier declined Notes
install request was not retried.

The three signed extension releases are now public:

- [Agention 3.0.0](https://github.com/pitwalls/pitwall-agention/releases/tag/v3.0.0)
- [C4 0.1.0](https://github.com/pitwalls/pitwall-c4/releases/tag/v0.1.0)
- [Notes 0.1.0](https://github.com/pitwalls/pitwall-notes/releases/tag/v0.1.0)

Each release targets its recorded source commit. Both its package and detached
signature were downloaded from the public asset URLs and matched the signed
receipts above. The runtime package verifier accepted all three signatures
against the provisioned publisher. These are signed packages, without independent
maintainer review signatures or a Verified badge. Browse's default Verified-only
filter therefore hides them until the operator turns that filter off; its empty
state explains this distinction. [Catalog PR #5](https://github.com/pitwalls/pitwall-extensions/pull/5)
passed its public-download, signature, package and headless-runtime checks and
merged at `eaed800dc5fdf33d3ce1af57b29f4fccf1d605fb`. New IDs were merged
through the maintainer path, not the update auto-merge path. Signed deployment
is tracked in [publish run](https://github.com/pitwalls/pitwall-extensions/actions/runs/46465352836).

That deployment succeeded. Its index generation time is
`2026-11-30T16:49:27Z`, with exactly `agention`, `c4` and `notes`. The real runtime
verifier accepted both the index and block-list signatures against the pinned
current catalog key, `d16133079ce1d5d184268472edab68bac79685fe01c15f177d9746e3483ce00b`.

| Activation artifact | SHA-256 |
| --- | --- |
| `index.json` | `c006d2eeeecb532fe2281790e3127f77500bba09b748720af182688c6bbea45b` |
| `index.json.pwsig` | `7a0a8d6c2b2668634058228b36b7d77f3848505716f74f9e9a545af6105f5b91` |
| `blocked.json` | `06e2746c4e00367174960009552392046958f2b4721de71c4e4d0a6d77239317` |
| `blocked.json.pwsig` | `9ac8bc6c6373dad79c92db6ee34ce9ce44791ee8682585e06974b0fe91f3c3f7` |

The packaged macOS 0.9.0 app was then restarted only on its disposable QA
profile. Actual Browse accepted the official catalog, and the app's index and
block-list cache matched the verified public payloads. Turning off Verified only
showed **3 of 3** listings with downloaded media; the Notes category independently
showed **1 of 3** and the Notes card. These were read-only navigation/filter checks.
The extension inventory remained empty, no Install or permission confirmation was
pressed, and no secret was entered. This verifies released-host Browse, not a
completed interactive installation or real OS secret-store recovery.

[The documentation update](https://github.com/pitwalls/pitwall/pull/186)
merged at `b0d9ff5e421542cbabb476c295839ef895bc955c` and
[deployed successfully](https://github.com/pitwalls/pitwall/actions/runs/46461390343).
Seventeen pipeline tests, 5,461 checked links across 54 pages and twenty real
Chrome browser groups passed at each of `/` and `/pitwall/`, including every
table across 38 documentation pages. A fresh browser check of the public site
preserved the document during navigation, measured the Grants table's Starts
column at about 81 pixels and found the newly deployed approval instructions,
with no console errors. The deployed download page also resolved 0.9.0 and all six
installer/archive links in a fresh browser session. Safari/Firefox and physical
touch devices were not checked.


The signed archives also exposed two catalog metadata mismatches, addressed in
[PR #182](https://github.com/pitwalls/pitwall/pull/182): preserve `>=0.9.0` in
catalog entries while the manifest keeps its normalized minimum, and preserve
`{setting:server}` host patterns instead of permission-screen prose. With that
candidate, the fixed CLI creates valid entries from all three signed archives,
and the complete offline catalog build accepts their pinned publisher signatures,
package metadata and Browse media against staged draft assets. Full local core
reports 644 passed / six ignored; catalog 23/23, publication 5/5 and core/CLI
all-target/all-feature clippy pass. Native CI and the catalog workflow pin update
remain required before public listing validation. This is offline staging evidence,
separate from downloading a public release through a clean installed host.

| Signed package | Package SHA-256 | Signature SHA-256 |
| --- | --- | --- |
| `agention-3.0.0.pwtile` | `a4802561d855d27ac878da88b8504d7da86477019a58dece6472d4800f3c25ce` | `9d24a85d4747c3c39cd942f01c4eeab194101df644812f5b8d083c4df5098184` |
| `c4-0.1.0.pwtile` | `299b2ecfe9b7308d310f914c520a13fb295624811b63e9d16c661b6d665a3615` | `45100e0b985970d083e5438a24308a2966eb3cfc9415e753d690094088a8296f` |
| `notes-0.1.0.pwtile` | `f151d9172f8fcf8c4d306038a0033cbc03429ab917c9f1cc7cb70b6e68a6c4cf` | `aabf12ac237930930398f24fa3a15f8a817417f1b7416852d4f0c24fa64f3e5b` |
