#!/usr/bin/env python3
"""Import the reviewed, publisher-signed Agention 4 release; never build a guest."""
import argparse
import copy
import importlib.util
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile

from extension_artifacts import (BUNDLE, EVIDENCE, IMPORTS, PREVIOUS_IMPORTS, MAX_PACKAGE, MAX_SIGNATURE,
                                 json_bytes, package_members, plain_under, read_bounded,
                                 require, sha, verify_signature)

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = Path("crates/pitwall-app/tests/fixtures/extensions")


def checker_module():
    spec = importlib.util.spec_from_file_location("bundle_check", Path(__file__).with_name("check-extension-assets.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def git_bytes(checkout, *args):
    return subprocess.run(["git", "-C", str(checkout), *args], capture_output=True, check=True, timeout=30).stdout


def prepare(root, stage, args):
    """Complete all verification and stage the receipt before mutating the checkout."""
    original = json_bytes((root / BUNDLE / "bundled.lock.json").read_bytes())
    previous = original.get("imports", [])
    upgrading = bool(previous) and any(entry["version"] != IMPORTS[entry["id"]][0] for entry in previous)
    if upgrading:
        # Pins come from reviewed code, never the receipt being migrated.
        checker_module().check(root, import_pins=PREVIOUS_IMPORTS)
    else:
        checker_module().check(root)
    identity = "agention"
    version, repository, pinned = IMPORTS[identity]
    for commit in (args.source_commit, args.sdk_commit, args.runtime_commit):
        require(re.fullmatch(r"[0-9a-f]{40}", commit), "source, SDK and runtime commits must be full lowercase Git commit IDs")
    data = read_bounded(args.package, MAX_PACKAGE)
    require(re.fullmatch(r"[0-9a-f]{64}", args.expect_sha256) and sha(data) == args.expect_sha256, "package differs from the reviewed SHA-256")
    signature = read_bounded(str(args.package) + ".pwsig", MAX_SIGNATURE)
    key_id = verify_signature(data, signature, pinned)  # Before ZIP parsing or writes.
    members = package_members(data)
    manifest = json_bytes(members["extension.json"])
    require(manifest.get("id") == identity and manifest.get("version") == version, f"package must be the reviewed Agention {version} release")
    require(isinstance(manifest.get("pitwall"), str) and manifest["pitwall"], "package must declare its minimum runtime")
    require(members["tile.wasm"][:8] == b"\0asm\x0d\0\x01\0", "package lacks a Wasm component")
    # Source fixture is deliberately separate from package provenance. Git resolves
    # the immutable commit/tree/blob; the fixture never claims a package signature.
    require(git_bytes(args.source_checkout, "rev-parse", f"{args.source_commit}^{{commit}}").decode().strip() == args.source_commit, "source checkout lacks the reviewed commit")
    require(int(git_bytes(args.source_checkout, "cat-file", "-s", f"{args.source_commit}:test/app.json")) <= 1 << 20, "source fixture is too large")
    fixture = git_bytes(args.source_checkout, "show", f"{args.source_commit}:test/app.json")
    fixture_blob = git_bytes(args.source_checkout, "rev-parse", f"{args.source_commit}:test/app.json").decode().strip()
    definition = json_bytes(fixture)
    require(definition.get("steps") or definition.get("cases"), "source fixture has no native test cases")
    require(len(fixture) <= 1 << 20 and re.fullmatch(r"[0-9a-f]{40}", fixture_blob), "invalid source fixture blob")
    shutil.copytree(root / BUNDLE, stage / BUNDLE)
    shutil.copytree(root / FIXTURES, stage / FIXTURES)
    # Existing signed evidence is needed when upgrading a mixed receipt.
    if (root / EVIDENCE).exists():
        shutil.copytree(root / EVIDENCE, stage / EVIDENCE)
    if upgrading:
        # The old evidence was independently authenticated above. Replace the
        # active archive and its receipt together, with rollback on any failure.
        shutil.rmtree(stage / EVIDENCE / identity)
    target = stage / BUNDLE / identity
    shutil.rmtree(target)
    target.mkdir()
    for name, content in members.items():
        output = target / name
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(content)
    # Reuse the current native CLI for full manifest/media and current component
    # import/export checks, with no socket, install, network or guest compilation.
    # Repacking also applies package-only structure/size/tiles/media rules. Comparing
    # inventories rejects extras that an ordinary folder check may simply ignore.
    rechecked = stage / "checked-agention.pwtile"
    result = subprocess.run([str(args.checker), "extension", "pack", str(target), "--out", str(rechecked), "--human"], capture_output=True, text=True, timeout=120)
    require(result.returncode == 0, "current runtime extension check failed:\n" + result.stdout + result.stderr)
    require(package_members(read_bounded(rechecked, MAX_PACKAGE)) == members, "signed package contains members the native packager would omit or change")
    filename = f"{identity}-{version}.pwtile"
    evidence_dir = stage / EVIDENCE / identity / version
    if evidence_dir.exists():
        require((evidence_dir / filename).read_bytes() == data and (evidence_dir / (filename + ".pwsig")).read_bytes() == signature, "an immutable imported version already has different bytes")
    else:
        evidence_dir.mkdir(parents=True)
        (evidence_dir / filename).write_bytes(data)
        (evidence_dir / (filename + ".pwsig")).write_bytes(signature)
    relative = EVIDENCE / identity / version / filename
    url = f"{repository}/releases/download/v{version}/{filename}"
    imported = {
        "id": identity, "version": version, "sourceRepository": repository,
        "sourceCommit": args.source_commit, "sdkCommit": args.sdk_commit,
        "runtimeCommit": args.runtime_commit, "minimumRuntime": manifest["pitwall"],
        "packagePath": relative.as_posix(), "signaturePath": relative.as_posix() + ".pwsig",
        "packageUrl": url, "signatureUrl": url + ".pwsig", "packageSha256": sha(data),
        "signatureSha256": sha(signature), "publisherKey": pinned, "publisherKeyId": key_id,
        "reproducible": False,
    }
    lock = copy.deepcopy(original)
    lock.update(version=2, kind="reviewed-relocation-with-signed-imports")
    lock["imports"] = [imported]
    asset = next(row for row in lock["assets"] if row["id"] == identity)
    asset.update(version=version, sourceRepository=repository, sourceCommit=args.source_commit,
                 componentSha256=sha(members["tile.wasm"]))
    prefix = BUNDLE / identity
    fixture_rel = FIXTURES / identity / "test/app.json"
    lock["files"] = [row for row in lock["files"] if not Path(row["path"]).is_relative_to(prefix) and row["path"] != fixture_rel.as_posix()]
    for name, content in sorted(members.items()):
        lock["files"].append({"path": (prefix / name).as_posix(), "sha256": sha(content), "bytes": len(content),
                              "origin": {"kind": "signed-package", "packageSha256": sha(data), "packageMember": name}})
    (stage / fixture_rel).write_bytes(fixture)
    lock["files"].append({"path": fixture_rel.as_posix(), "sha256": sha(fixture), "bytes": len(fixture),
                          "origin": {"kind": "reviewed-source-fixture", "sourceRepository": repository,
                                     "sourceCommit": args.source_commit, "gitPath": "test/app.json", "gitBlob": fixture_blob}})
    lock["files"].sort(key=lambda row: row["path"])
    (stage / BUNDLE / "bundled.lock.json").write_text(json.dumps(lock, indent=2) + "\n")
    checker_module().check(stage)
    return imported, fixture_rel


def run(root, args):
    root = Path(root)
    # Checkout assets only: no production app data or installed extension is touched.
    with tempfile.TemporaryDirectory(prefix=".signed-extension-import-", dir=root) as temporary:
        stage = Path(temporary) / "stage"
        imported, fixture_rel = prepare(root, stage, args)
        backups = []
        try:
            # Each rename is atomic; rollback restores all previous destinations
            # on failure. An interrupted transaction fails closed in the checker.
            for index, relative in enumerate((BUNDLE, EVIDENCE, fixture_rel)):
                destination = plain_under(root, relative)
                backup = None
                if destination.exists():
                    backup = Path(temporary) / f"backup-{index}"
                    destination.rename(backup)
                destination.parent.mkdir(parents=True, exist_ok=True)
                backups.append((destination, backup))
                (stage / relative).rename(destination)
            checker_module().check(root)
        except BaseException:
            for destination, backup in reversed(backups):
                if destination.is_dir():
                    shutil.rmtree(destination)
                elif destination.exists():
                    destination.unlink()
                if backup is not None:
                    backup.rename(destination)
            raise
    print(f"Imported {imported['id']} {imported['version']} from signed package {imported['packageSha256']}; review and commit the payload, fixture, evidence and receipt together.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="reviewed .pwtile; its .pwsig must be adjacent")
    parser.add_argument("--expect-sha256", required=True)
    parser.add_argument("--source-commit", required=True)
    parser.add_argument("--sdk-commit", required=True)
    parser.add_argument("--runtime-commit", required=True)
    parser.add_argument("--source-checkout", type=Path, required=True, help="standalone source checkout containing the reviewed commit and test/app.json")
    parser.add_argument("--checker", type=Path, required=True, help="current host's native pitwall-cli binary, used offline")
    args = parser.parse_args()
    args.package = args.package.resolve()
    args.checker = args.checker.resolve()
    try:
        run(ROOT, args)
    except (ValueError, OSError, subprocess.SubprocessError, zipfile.BadZipFile, AssertionError) as error:
        parser.exit(1, f"Import refused: {error}\n")


if __name__ == "__main__":
    main()
