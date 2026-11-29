# Host-owned extension compatibility fixtures

`extensions/` holds retained opaque C4/Notes payloads and host-owned tests for
bundled Agention and the legacy demo. These are not extension source projects.
The app's generic native runner combines fixture expectations with bundle assets
only in temporary test data. C4 Markdown documents support file-view tests.

Run `python3 scripts/check-extension-assets.py` from the repository root for
inventory/provenance checks. The normal app tests cover these payloads without
building extension sources; the CLI and `tile_smoke` host example verify the
current component ABI. See the [source-split contract](../../../../docs/spec/tile-sdk/source-split.md).
