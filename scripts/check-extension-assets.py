#!/usr/bin/env python3
"""Check retained runtime bytes and repository boundaries without guest builds.

The initial receipt records byte-identical relocation from the reviewed source
candidate, plus the reviewed local Notes package. It is not a signed external
artifact import or a reproducibility claim. New external artifacts require a
reviewed importer with a pinned publisher key and package signature verification;
never treat the embedded package key or a newly edited hash as a trust pin.
"""
from pathlib import Path
import hashlib
import json

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "crates/pitwall-app"
BUNDLE = APP / "assets/extensions"
FIXTURES = APP / "tests/fixtures/extensions"
FROZEN = "8006f85652110e870242ddd1c13e97011c9f91d1"


def check():
    for name in ("tiles", "extensions"):
        assert not (ROOT / name).exists(), f"root {name}/ must stay in standalone source repositories"
    lock = json.loads((BUNDLE / "bundled.lock.json").read_text())
    assert lock["version"] == 1 and lock["kind"] == "byte-identical-reviewed-relocation"
    assert lock["sourceContextCommit"] == FROZEN and lock["reproducible"] is False
    expected = set()
    for row in lock["files"]:
        rel = Path(row["path"])
        assert not rel.is_absolute() and ".." not in rel.parts and "\\" not in row["path"]
        path = ROOT / rel
        assert path.is_relative_to(BUNDLE) or path.is_relative_to(FIXTURES), path
        assert not path.is_symlink() and path.is_file(), f"missing or linked retained asset: {rel}"
        assert row["path"] not in expected, f"duplicate receipt path: {rel}"
        expected.add(row["path"])
        data = path.read_bytes()
        assert len(data) == row["bytes"] and hashlib.sha256(data).hexdigest() == row["sha256"], f"retained bytes changed: {rel}"
        origin = row["origin"]
        if "gitBlob" in origin:
            blob = b"blob " + str(len(data)).encode() + b"\0" + data
            assert hashlib.sha1(blob).hexdigest() == origin["gitBlob"], f"Git-blob provenance mismatch: {rel}"
        else:
            assert origin["kind"] == "reviewed-local-package" and origin["packageMember"] == "tile.wasm"
            assert origin["packageSha256"] == "1ad25f50f47114935cb3219c84f250de8221e258ea1b4f5650f025796d16c65d"
    actual = set()
    for base in (BUNDLE, FIXTURES):
        for path in base.rglob("*"):
            assert not path.is_symlink(), f"linked runtime asset: {path}"
            assert path.name not in ("src", "Cargo.toml", "Cargo.lock", "build.rs", "target", "node_modules", "AGENTS.md"), f"authoring/build material in runtime assets: {path}"
            if path.is_file() and path != BUNDLE / "bundled.lock.json":
                actual.add(path.relative_to(ROOT).as_posix())
    assert actual == expected, f"receipt inventory differs: added={actual-expected}, missing={expected-actual}"
    ids = set()
    for asset in lock["assets"]:
        path = ROOT / asset["path"]
        manifest = json.loads((path / "extension.json").read_text())
        assert manifest["id"] == asset["id"] and asset["id"] not in ids
        assert manifest.get("version") == asset["version"], f"retained version changed: {path}"
        ids.add(asset["id"])
        if "componentSha256" in asset:
            assert hashlib.sha256((path / "tile.wasm").read_bytes()).hexdigest() == asset["componentSha256"]
        for tile in manifest.get("contributes", {}).get("tiles", []):
            wasm = path / tile["wasm"]
            assert wasm.is_relative_to(path) and ".." not in Path(tile["wasm"]).parts
            assert wasm.read_bytes()[:8] == b"\0asm\x0d\0\x01\0", f"not a Wasm component: {wasm}"
    fixtures = sorted(FIXTURES.glob("*/test/app.json"))
    assert fixtures, "no native app fixtures retained"
    for fixture in fixtures:
        definition = json.loads(fixture.read_text())
        assert definition.get("steps") or definition.get("cases"), fixture
        payload = fixture.parents[1]
        if not (payload / "extension.json").is_file():
            payload = BUNDLE / payload.name
        assert (payload / "tile.wasm").is_file(), f"native fixture has no retained payload: {fixture}"
    print(f"extension assets: {len(expected)} unchanged files, {len(ids)} runtime/compatibility payloads, {len(fixtures)} native fixture definition(s)")


if __name__ == "__main__":
    check()
