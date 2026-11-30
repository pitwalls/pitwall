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
and [packaging](https://github.com/pitwalls/pitwall/actions/runs/46332790410)
are required before merge; final results are recorded when complete.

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

The cutover Linux `.deb` was inspected statically: its eleven bundled runtime
resources match the reviewed source bytes, and it excludes authoring source and
host fixtures. Its AppImage checksum and ELF/type-2 header pass; internal SquashFS
contents were not inspected with the available tooling. Final consolidated
platform artifacts remain a separate inspection checkpoint.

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

## Remaining operator checkpoints

- Generate production identities using `pitwall catalog setup`, share public halves,
  pin catalog/review roots, and configure the protected publishing environment.
- Sign the final package assets and verify the official catalog through Browse on a
  clean machine/profile, including real OS secret storage and recovery.
- Complete interactive attention checks across windows and displays.
- Ship Agention 3.0 before the subsequent legacy adapter/service/settings migration.

Follow [the catalog signing handoff](catalog-signing-handoff.md). The authoring skill
requires: “Only the user signs: never create, read or commit a secret key.”
