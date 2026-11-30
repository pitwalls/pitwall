# Extension runtime assets

`extensions/` contains the runtime payloads included in the app bundle, not
authoring workspaces. Its installed resource name remains `extensions` on all
platforms. The legacy demo remains available until the separate adapter removal.

The SDK, macros, generic host, harness and starters remain in the main repository.
Agention, C4 and Notes sources and builds live in their standalone repositories.
See [source provenance and compatibility checks](../../../docs/spec/tile-sdk/source-split.md).

Payload and license bytes are retained unchanged. Do not rebuild or replace a
component here: future imports require a reviewed package hash and signature
checked against a pinned publisher key, and an updated provenance receipt.
