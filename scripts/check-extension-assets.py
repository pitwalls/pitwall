#!/usr/bin/env python3
"""Check retained runtime bytes and repository boundaries offline, without guest builds.

The initial receipt records byte-identical relocation from the reviewed source
candidate, plus the reviewed local Notes package. It is not a signed external
artifact import or a reproducibility claim. New external artifacts require a
reviewed importer with a pinned publisher key and package signature verification.
Mixed receipts retain that initial context; each imported member is compared
directly to an archived package verified against a key pinned in code.
"""
from pathlib import Path
import hashlib
import json
from extension_artifacts import FROZEN, IMPORTS, json_bytes, plain_under, verify_imports

ROOT = Path(__file__).resolve().parents[1]


def check(root=ROOT, import_pins=None):
    # Parameterized only so the importer can validate a staged tree before writing.
    root = Path(root)
    bundle = root / "crates/pitwall-app/assets/extensions"
    fixtures_root = root / "crates/pitwall-app/tests/fixtures/extensions"
    for name in ("tiles", "extensions"):
        assert not (root / name).exists(), f"root {name}/ must stay in standalone source repositories"
    lock = json_bytes((bundle / "bundled.lock.json").read_bytes())
    assert (lock["version"], lock["kind"]) in ((1, "byte-identical-reviewed-relocation"), (2, "reviewed-relocation-with-signed-imports"))
    assert lock["sourceContextCommit"] == FROZEN and lock["reproducible"] is False
    assert lock["sourceContextRepository"] == "https://github.com/pitwalls/pitwall"
    if lock["version"] == 1:
        assert not lock.get("imports"), "signed imports require receipt version 2"
    else:
        assert lock.get("imports"), "mixed receipt needs a signed import"
    imports = verify_imports(root, lock, import_pins)
    expected = set()
    for row in lock["files"]:
        rel = Path(row["path"])
        assert not rel.is_absolute() and ".." not in rel.parts and "\\" not in row["path"]
        path = plain_under(root, row["path"])
        assert path.is_relative_to(bundle) or path.is_relative_to(fixtures_root), path
        assert not path.is_symlink() and path.is_file(), f"missing or linked retained asset: {rel}"
        assert row["path"] not in expected, f"duplicate receipt path: {rel}"
        expected.add(row["path"])
        data = path.read_bytes()
        assert len(data) == row["bytes"] and hashlib.sha256(data).hexdigest() == row["sha256"], f"retained bytes changed: {rel}"
        origin = row["origin"]
        if origin.get("kind") == "signed-package":
            assert rel.is_relative_to(Path("crates/pitwall-app/assets/extensions/agention")) and "agention" in imports
        elif "gitBlob" in origin:
            blob = b"blob " + str(len(data)).encode() + b"\0" + data
            assert hashlib.sha1(blob).hexdigest() == origin["gitBlob"], f"Git-blob provenance mismatch: {rel}"
            if origin.get("kind") == "reviewed-source-fixture":
                assert row["path"] == "crates/pitwall-app/tests/fixtures/extensions/agention/test/app.json"
                assert origin["sourceRepository"] == IMPORTS["agention"][1] and origin["sourceCommit"] == imports["agention"]["sourceCommit"]
                assert origin["gitPath"] == "test/app.json"
            else:
                assert "kind" not in origin, "unknown relocation origin"
        else:
            assert origin["kind"] == "reviewed-local-package" and origin["packageMember"] == "tile.wasm"
            assert origin["packageSha256"] == "1ad25f50f47114935cb3219c84f250de8221e258ea1b4f5650f025796d16c65d"
    actual = set()
    for base in (bundle, fixtures_root):
        for path in base.rglob("*"):
            assert not path.is_symlink(), f"linked runtime asset: {path}"
            assert path.name not in ("src", "Cargo.toml", "Cargo.lock", "build.rs", "target", "node_modules", "AGENTS.md"), f"authoring/build material in runtime assets: {path}"
            if path.is_file() and path != bundle / "bundled.lock.json":
                actual.add(path.relative_to(root).as_posix())
    assert actual == expected, f"receipt inventory differs: added={actual-expected}, missing={expected-actual}"
    ids = set()
    for asset in lock["assets"]:
        path = plain_under(root, asset["path"])
        manifest = json.loads((path / "extension.json").read_text())
        assert manifest["id"] == asset["id"] and asset["id"] not in ids
        assert manifest.get("version") == asset["version"], f"retained version changed: {path}"
        ids.add(asset["id"])
        if asset["id"] in imports:
            imported = imports[asset["id"]]
            assert asset["path"] == "crates/pitwall-app/assets/extensions/agention" and asset["kind"] == "bundle"
            assert asset["sourceRepository"] == imported["sourceRepository"] and asset["sourceCommit"] == imported["sourceCommit"]
            assert asset["componentSha256"] == hashlib.sha256((path / "tile.wasm").read_bytes()).hexdigest()
        if "componentSha256" in asset:
            assert hashlib.sha256((path / "tile.wasm").read_bytes()).hexdigest() == asset["componentSha256"]
        for tile in manifest.get("contributes", {}).get("tiles", []):
            wasm = path / tile["wasm"]
            assert wasm.is_relative_to(path) and ".." not in Path(tile["wasm"]).parts
            assert wasm.read_bytes()[:8] == b"\0asm\x0d\0\x01\0", f"not a Wasm component: {wasm}"
    assert set(imports) <= ids, "signed import has no bundle asset record"
    fixtures = sorted(fixtures_root.glob("*/test/app.json"))
    assert fixtures, "no native app fixtures retained"
    for fixture in fixtures:
        definition = json.loads(fixture.read_text())
        assert definition.get("steps") or definition.get("cases"), fixture
        payload = fixture.parents[1]
        if not (payload / "extension.json").is_file():
            payload = bundle / payload.name
        assert (payload / "tile.wasm").is_file(), f"native fixture has no retained payload: {fixture}"
    print(f"extension assets: {len(expected)} unchanged files, {len(ids)} runtime/compatibility payloads, {len(fixtures)} native fixture definition(s)")


if __name__ == "__main__":
    check()
