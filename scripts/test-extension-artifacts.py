#!/usr/bin/env python3
"""Adversarial signed-import checks using disposable keys/data; no guest builds."""
import argparse
import base64
import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import extension_artifacts as artifacts

ROOT = Path(__file__).resolve().parents[1]


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


importer = load("bundle_importer", "import-signed-extension.py")
checker = load("bundle_checker", "check-extension-assets.py")


def zip_bytes(files):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as archive:
        for name, content in files:
            archive.writestr(name, content)
    return stream.getvalue()


class SignedArtifacts(unittest.TestCase):
    def setUp(self):
        output = contextlib.redirect_stdout(io.StringIO())
        output.__enter__()
        self.addCleanup(output.__exit__, None, None, None)

    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(prefix="pitwall-import-test-key-")
        cls.key = Path(cls.temporary.name) / "ephemeral-test.key"
        cls.openssl = artifacts.openssl_tool()
        subprocess.run([cls.openssl, "genpkey", "-algorithm", "ED25519", "-out", str(cls.key)], check=True, capture_output=True)
        der = subprocess.run([cls.openssl, "pkey", "-in", str(cls.key), "-pubout", "-outform", "DER"], check=True, capture_output=True).stdout
        cls.publisher = "pwp1:" + base64.b64encode(der[-32:]).decode()

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def sign(self, data):
        directory = Path(self.temporary.name)
        (directory / "message").write_bytes(b"Pitwall signature v1\0package\0" + data)
        signature = subprocess.run([self.openssl, "pkeyutl", "-sign", "-inkey", str(self.key), "-rawin", "-in", str(directory / "message")], check=True, capture_output=True).stdout
        return json.dumps({"format": "pitwall-signature", "version": 1, "purpose": "package", "publicKey": self.publisher, "signature": base64.b64encode(signature).decode()}).encode()

    def test_independent_rust_openssl_reference_vector(self):
        # Fixed reference from signing.rs; not a self-generated sign/verify pair.
        key = "pwp1:11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo="
        signature = b'{"format":"pitwall-signature","version":1,"purpose":"package","publicKey":"pwp1:11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=","signature":"n8o2tRsuNNejOH6HJjnsWK9Lm1TDHZC+AartMrjMPUtVYH2b+PEIAwEq4aPrMfmP33We2E8Xlp9P44lQcPiJAw=="}'
        self.assertEqual(artifacts.verify_signature(b"fixture-package", signature, key), hashlib.sha256(artifacts.public_bytes(key)).hexdigest())

    def test_signature_envelope_obeys_rust_2048_byte_limit(self):
        signature = self.sign(b"package")
        exact = signature + b" " * (2048 - len(signature))
        self.assertEqual(artifacts.MAX_SIGNATURE, 2048)
        artifacts.verify_signature(b"package", exact, self.publisher)
        with self.assertRaisesRegex(ValueError, "signed input is too large"):
            artifacts.verify_signature(b"package", exact + b" ", self.publisher)

    def test_tampered_bytes_and_embedded_key_cannot_replace_pin(self):
        signature = self.sign(b"package")
        with self.assertRaisesRegex(ValueError, "does not match"):
            artifacts.verify_signature(b"changed", signature, self.publisher)
        with self.assertRaisesRegex(ValueError, "pinned publisher"):
            artifacts.verify_signature(b"package", signature, artifacts.PUBLISHER)

    def test_strict_signature_envelope(self):
        good = self.sign(b"package")
        fields = json.loads(good)
        variants = []
        for name, value in (("purpose", "index"), ("version", True), ("version", 1.0), ("extra", 0), ("signature", fields["signature"] + "="), ("publicKey", " " + self.publisher)):
            bad = dict(fields)
            bad[name] = value
            variants.append(json.dumps(bad).encode())
        variants.extend((good.replace(b'{', b'{"version":1,', 1), good + b"{}", b"{}", good.decode().encode("utf-16")))
        for signature in variants:
            with self.subTest(signature=signature[:80]), self.assertRaises((ValueError, KeyError)):
                artifacts.verify_signature(b"package", signature, self.publisher)

    def test_zip_rejects_traversal_case_duplicates_links_and_limits(self):
        base = [("extension.json", b"{}"), ("tile.wasm", b"wasm"), ("README.md", b"readme")]
        for name in ("../escape", "/absolute", "a\\b", "CON", "a/./b"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                artifacts.package_members(zip_bytes(base + [(name, b"x")]))
        # zipfile's writer strips NUL; inject it into both raw name fields instead.
        with self.assertRaisesRegex(ValueError, "truncated"):
            artifacts.package_members(zip_bytes(base + [("aXsuffix", b"x")]).replace(b"aXsuffix", b"a\0suffix"))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            artifacts.package_members(zip_bytes(base + [("README.MD", b"duplicate")]))
        link = zipfile.ZipInfo("link")
        link.create_system = 3
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        with self.assertRaisesRegex(ValueError, "plain file"):
            artifacts.package_members(zip_bytes(base + [(link, b"target")]))
        with patch.object(artifacts, "MAX_FILES", 2), self.assertRaisesRegex(ValueError, "count"):
            artifacts.package_members(zip_bytes(base))

    def make_import(self, root):
        self.make_legacy(root)
        source = root / "standalone-source"
        (source / "test").mkdir(parents=True)
        (source / "test/app.json").write_text('{"cases":[{"name":"synthetic"}]}')
        subprocess.run(["git", "init", "-q", str(source)], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(source), "add", "test/app.json"], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(source), "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "synthetic fixture"], check=True, capture_output=True)
        commit = importer.git_bytes(source, "rev-parse", "HEAD").decode().strip()
        manifest = {"id": "agention", "version": "4.0.0", "pitwall": "0.9.0", "contributes": {"tiles": [{"id": "agention", "wasm": "tile.wasm"}]}}
        data = zip_bytes([("extension.json", json.dumps(manifest).encode()), ("tile.wasm", b"\0asm\x0d\0\x01\0synthetic"), ("README.md", b"synthetic package")])
        package = root / "agention-4.0.0.pwtile"
        package.write_bytes(data)
        Path(str(package) + ".pwsig").write_bytes(self.sign(data))
        native = root / "synthetic-native-checker"
        native.write_text(f"#!{sys.executable}\nimport sys, shutil\nshutil.copyfile({str(package)!r}, sys.argv[sys.argv.index('--out')+1])\n")
        native.chmod(0o700)
        return argparse.Namespace(package=package, expect_sha256=artifacts.sha(data), source_commit=commit,
                                  sdk_commit="a" * 40, runtime_commit="b" * 40, source_checkout=source, checker=native)

    def make_legacy(self, root):
        files = {}
        assets = []
        for identity, version, prefix, kind in (("agention", "3.0.0", artifacts.BUNDLE, "bundle"), ("notes", "0.1.0", importer.FIXTURES, "compatibility")):
            manifest = {"id": identity, "version": version, "contributes": {"tiles": [{"id": identity, "wasm": "tile.wasm"}]}}
            path = prefix / identity
            component = b"\0asm\x0d\0\x01\0synthetic legacy"
            files[path / "extension.json"] = json.dumps(manifest).encode()
            files[path / "tile.wasm"] = component
            files[path / "README.md"] = b"synthetic reviewed relocation"
            assets.append({"id": identity, "version": version, "kind": kind, "path": str(path), "componentSha256": artifacts.sha(component)})
        files[importer.FIXTURES / "agention/test/app.json"] = b'{"cases":[{"name":"legacy synthetic"}]}'
        rows = []
        for relative, data in files.items():
            path = root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            blob = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
            rows.append({"path": str(relative), "bytes": len(data), "sha256": artifacts.sha(data), "origin": {"gitBlob": blob, "gitPath": "synthetic/" + relative.name}})
        receipt = {"version": 1, "kind": "byte-identical-reviewed-relocation", "sourceContextRepository": "https://github.com/pitwalls/pitwall", "sourceContextCommit": artifacts.FROZEN, "reproducible": False, "assets": assets, "files": sorted(rows, key=lambda row: row["path"])}
        (root / artifacts.BUNDLE / "bundled.lock.json").write_text(json.dumps(receipt))

    def test_import_preserves_other_relocations_and_binds_every_runtime_member(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict(artifacts.IMPORTS, {"agention": ("4.0.0", artifacts.IMPORTS["agention"][1], self.publisher)}):
            root = Path(temporary)
            args = self.make_import(root)
            receipt = root / artifacts.BUNDLE / "bundled.lock.json"
            before = json.loads(receipt.read_text())
            importer.run(root, args)
            after = json.loads(receipt.read_text())
            unchanged = lambda row: not row["path"].startswith(str(artifacts.BUNDLE / "agention") + "/") and row["path"] != str(importer.FIXTURES / "agention/test/app.json")
            self.assertEqual([row for row in before["files"] if unchanged(row)], [row for row in after["files"] if unchanged(row)])
            self.assertEqual(after["sourceContextCommit"], before["sourceContextCommit"])
            fixture_row = next(row for row in after["files"] if row["path"].endswith("agention/test/app.json"))
            self.assertEqual(fixture_row["origin"]["kind"], "reviewed-source-fixture")
            self.assertNotIn("packageSha256", fixture_row["origin"])
            checker.check(root)
            # Updating both a retained file AND its receipt hash must still fail.
            component = root / artifacts.BUNDLE / "agention/tile.wasm"
            component.write_bytes(component.read_bytes() + b"tamper")
            row = next(row for row in after["files"] if row["path"].endswith("agention/tile.wasm"))
            row.update(bytes=component.stat().st_size, sha256=artifacts.sha(component.read_bytes()))
            receipt.write_text(json.dumps(after))
            with self.assertRaisesRegex(ValueError, "differs from signed"):
                checker.check(root)

    def test_native_package_omission_is_rejected_before_checkout_changes(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict(artifacts.IMPORTS, {"agention": ("4.0.0", artifacts.IMPORTS["agention"][1], self.publisher)}):
            root = Path(temporary)
            args = self.make_import(root)
            original_data = args.package.read_bytes()
            files = artifacts.package_members(original_data)
            data = zip_bytes(list(files.items()) + [("UNPACKAGED.txt", b"native packager omits this")])
            args.package.write_bytes(data)
            Path(str(args.package) + ".pwsig").write_bytes(self.sign(data))
            args.expect_sha256 = artifacts.sha(data)
            native_output = root / "native-output.pwtile"
            native_output.write_bytes(original_data)
            args.checker.write_text(f"#!{sys.executable}\nimport sys, shutil\nshutil.copyfile({str(native_output)!r}, sys.argv[sys.argv.index('--out')+1])\n")
            receipt = root / artifacts.BUNDLE / "bundled.lock.json"
            before = receipt.read_bytes()
            with self.assertRaisesRegex(ValueError, "omit or change"):
                importer.run(root, args)
            self.assertEqual(receipt.read_bytes(), before)

    def test_changed_archive_and_edited_receipt_still_need_publisher_signature(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict(artifacts.IMPORTS, {"agention": ("4.0.0", artifacts.IMPORTS["agention"][1], self.publisher)}):
            root = Path(temporary)
            args = self.make_import(root)
            importer.run(root, args)
            receipt = root / artifacts.BUNDLE / "bundled.lock.json"
            lock = json.loads(receipt.read_text())
            archived = root / lock["imports"][0]["packagePath"]
            archived.write_bytes(archived.read_bytes() + b"tampered archive")
            lock["imports"][0]["packageSha256"] = artifacts.sha(archived.read_bytes())
            for row in lock["files"]:
                if row["origin"].get("kind") == "signed-package":
                    row["origin"]["packageSha256"] = lock["imports"][0]["packageSha256"]
            receipt.write_text(json.dumps(lock))
            with self.assertRaisesRegex(ValueError, "does not match"):
                checker.check(root)

    def test_invalid_signature_or_native_check_leaves_previous_bundle_intact(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict(artifacts.IMPORTS, {"agention": ("4.0.0", artifacts.IMPORTS["agention"][1], self.publisher)}):
            root = Path(temporary)
            args = self.make_import(root)
            receipt = root / artifacts.BUNDLE / "bundled.lock.json"
            before = receipt.read_bytes()
            args.checker.write_text("#!/bin/sh\nexit 1\n")
            with self.assertRaisesRegex(ValueError, "runtime extension check failed"):
                importer.run(root, args)
            self.assertEqual(receipt.read_bytes(), before)
            self.assertFalse((root / artifacts.EVIDENCE).exists())
            args.package.write_bytes(args.package.read_bytes() + b"tamper")
            args.expect_sha256 = artifacts.sha(args.package.read_bytes())
            with self.assertRaisesRegex(ValueError, "does not match"):
                importer.run(root, args)
            self.assertEqual(receipt.read_bytes(), before)

    def test_transaction_rolls_back_if_final_verification_fails(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict(artifacts.IMPORTS, {"agention": ("4.0.0", artifacts.IMPORTS["agention"][1], self.publisher)}):
            root = Path(temporary)
            args = self.make_import(root)
            receipt = root / artifacts.BUNDLE / "bundled.lock.json"
            fixture = root / importer.FIXTURES / "agention/test/app.json"
            before = receipt.read_bytes(), fixture.read_bytes()
            actual = checker.check
            calls = []
            def check(path):
                calls.append(path)
                if len(calls) == 3:
                    raise ValueError("injected final failure")
                return actual(path)
            with patch.object(importer, "checker_module", return_value=argparse.Namespace(check=check)), self.assertRaisesRegex(ValueError, "injected final"):
                importer.run(root, args)
            self.assertEqual((receipt.read_bytes(), fixture.read_bytes()), before)
            self.assertFalse((root / artifacts.EVIDENCE / "agention/4.0.0").exists())
            checker.check(root)

    def test_signed_version_upgrade_replaces_evidence_and_rolls_back_on_failure(self):
        current = ("4.1.0", artifacts.IMPORTS["agention"][1], self.publisher)
        previous = ("4.0.0", current[1], self.publisher)
        for fail_final in (False, True):
            with self.subTest(fail_final=fail_final), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                with patch.dict(artifacts.IMPORTS, {"agention": previous}):
                    args = self.make_import(root)
                    importer.run(root, args)
                tracked = (artifacts.BUNDLE, artifacts.EVIDENCE, importer.FIXTURES)
                def inventory():
                    return {p.relative_to(root).as_posix(): p.read_bytes()
                            for prefix in tracked for p in (root / prefix).rglob("*") if p.is_file()}
                before = inventory()
                members = artifacts.package_members(args.package.read_bytes())
                manifest = json.loads(members["extension.json"])
                manifest["version"] = "4.1.0"
                members["extension.json"] = json.dumps(manifest).encode()
                members["README.md"] = b"new signed release"
                data = zip_bytes(list(members.items()))
                args.package.write_bytes(data)
                Path(str(args.package) + ".pwsig").write_bytes(self.sign(data))
                args.expect_sha256 = artifacts.sha(data)
                with patch.dict(artifacts.IMPORTS, {"agention": current}), patch.dict(artifacts.PREVIOUS_IMPORTS, {"agention": previous}):
                    # Ordinary validation never silently accepts the old pin.
                    with self.assertRaisesRegex(ValueError, "identity mismatch"):
                        checker.check(root)
                    if fail_final:
                        calls = []
                        def check(path, **kwargs):
                            calls.append(path)
                            if len(calls) == 3:
                                raise ValueError("injected upgrade failure")
                            return checker.check(path, **kwargs)
                        with patch.object(importer, "checker_module", return_value=argparse.Namespace(check=check)), self.assertRaisesRegex(ValueError, "injected upgrade"):
                            importer.run(root, args)
                        self.assertEqual(inventory(), before)
                        checker.check(root, import_pins=artifacts.PREVIOUS_IMPORTS)
                    else:
                        importer.run(root, args)
                        checker.check(root)
                        self.assertFalse((root / artifacts.EVIDENCE / "agention/4.0.0").exists())
                        self.assertEqual((root / artifacts.EVIDENCE / "agention/4.1.0/agention-4.1.0.pwtile").read_bytes(), data)
                        self.assertEqual((root / artifacts.BUNDLE / "agention/README.md").read_bytes(), b"new signed release")

    def test_original_receipt_needs_no_crypto_tool(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(artifacts, "openssl_tool", side_effect=AssertionError("must remain cheap")):
            root = Path(temporary)
            self.make_legacy(root)
            checker.check(root)


if __name__ == "__main__":
    unittest.main()
