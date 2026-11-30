# Extension release verification

Candidate: Pitwall 0.9.0, consolidated commit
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
were deleted. No production private key was created, read or used.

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

- Generate production identities using `pitwall catalog setup`, share public halves,
  pin catalog/review roots, and configure the protected publishing environment.
- Sign the final package assets and verify the official catalog through Browse on a
  clean machine/profile, including real OS secret storage and recovery.
- Complete interactive attention checks across windows and displays.
- Ship Agention 3.0 before the subsequent legacy adapter/service/settings migration.

Follow [the catalog signing handoff](catalog-signing-handoff.md). The authoring skill
requires: “Only the user signs: never create, read or commit a secret key.”
