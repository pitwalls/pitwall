"""Offline signed bundle provenance. Trust pins live in code, not receipts."""
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile
import zipfile

PUBLISHER = "pwp1:0mieQgXLC+xCgM1/feh4aGcCYXy0UcWfzU+PYV0ILlQ="
IMPORTS = {"agention": ("4.1.0", "https://github.com/pitwalls/pitwall-agention", PUBLISHER)}
# Only the importer may validate this previous bundle before upgrading it.
# Ordinary checks continue to require the current version above.
PREVIOUS_IMPORTS = {"agention": ("4.0.0", "https://github.com/pitwalls/pitwall-agention", PUBLISHER)}
MAX_PACKAGE = 50 << 20
MAX_SIGNATURE = 2048
MAX_FILES = 5000
BUNDLE = Path("crates/pitwall-app/assets/extensions")
EVIDENCE = Path("crates/pitwall-app/assets/extension-packages")
FROZEN = "8006f85652110e870242ddd1c13e97011c9f91d1"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_object(pairs):
    out = {}
    for key, value in pairs:
        require(key not in out, f"duplicate JSON field: {key}")
        out[key] = value
    return out


def json_bytes(data):
    if isinstance(data, bytes):
        data = data.decode("utf-8")
    def invalid_constant(value):
        raise ValueError(f"non-JSON numeric constant: {value}")
    return json.loads(data, object_pairs_hook=unique_object, parse_constant=invalid_constant)


def read_bounded(path, maximum):
    path = Path(path)
    require(path.is_file() and not path.is_symlink(), f"not a plain file: {path}")
    with path.open("rb") as stream:
        data = stream.read(maximum + 1)
    require(len(data) <= maximum, f"file exceeds {maximum} bytes: {path.name}")
    return data


def sha(data):
    return hashlib.sha256(data).hexdigest()


def public_bytes(key):
    require(isinstance(key, str) and key.startswith("pwp1:"), "invalid publisher key")
    return canonical_base64(key[5:], 32)


def canonical_base64(text, size):
    require(isinstance(text, str), "base64 value must be text")
    try:
        decoded = base64.b64decode(text, validate=True)
    except (ValueError, TypeError) as error:
        raise ValueError("invalid base64") from error
    require(len(decoded) == size and base64.b64encode(decoded).decode() == text, "noncanonical base64 or wrong length")
    return decoded


def openssl_tool():
    windows_git = shutil.which("git")
    windows_candidates = []
    if os.name == "nt":
        if windows_git:
            windows_candidates.append(str(Path(windows_git).parent.parent / "usr/bin/openssl.exe"))
        for base in (os.environ.get("ProgramFiles"), os.environ.get("ProgramFiles(x86)")):
            if base:
                windows_candidates.extend(str(Path(base) / child) for child in ("Git/usr/bin/openssl.exe", "OpenSSL-Win64/bin/openssl.exe"))
    candidates = ([os.environ["PITWALL_OPENSSL"]] if os.environ.get("PITWALL_OPENSSL") else
                  [shutil.which("openssl"), "/opt/homebrew/opt/openssl@3/bin/openssl", "/usr/local/opt/openssl@3/bin/openssl", "/opt/homebrew/bin/openssl", "/usr/local/bin/openssl"] + windows_candidates)
    for candidate in candidates:
        if not candidate:
            continue
        try:
            result = subprocess.run([candidate, "version"], capture_output=True, text=True, timeout=10, check=True)
        except (OSError, subprocess.SubprocessError):
            continue
        match = re.match(r"OpenSSL (\d+)\.", result.stdout)
        if match and int(match[1]) >= 3:
            return candidate
    raise ValueError("OpenSSL 3 or later is required for Ed25519 verification; set PITWALL_OPENSSL to its executable (Apple LibreSSL is unsupported)")


def verify_signature(data, signature, pinned):
    """Same strict envelope/framing as core extensions/signing.rs, using OpenSSL."""
    require(len(data) <= MAX_PACKAGE and len(signature) <= MAX_SIGNATURE, "signed input is too large")
    envelope = json_bytes(signature)
    require(isinstance(envelope, dict) and set(envelope) == {"format", "version", "purpose", "publicKey", "signature"}, "invalid signature fields")
    require(envelope["format"] == "pitwall-signature" and type(envelope["version"]) is int and envelope["version"] == 1 and envelope["purpose"] == "package", "wrong signature format, version or purpose")
    key = public_bytes(pinned)
    require(public_bytes(envelope["publicKey"]) == key, "signature is not by the pinned publisher")
    sig = canonical_base64(envelope["signature"], 64)
    with tempfile.TemporaryDirectory(prefix="pitwall-verify-") as temporary:
        directory = Path(temporary)
        # RFC 8410 Ed25519 SubjectPublicKeyInfo, followed by the raw 32-byte key.
        (directory / "public.der").write_bytes(bytes.fromhex("302a300506032b6570032100") + key)
        (directory / "signature").write_bytes(sig)
        (directory / "message").write_bytes(b"Pitwall signature v1\0package\0" + data)
        result = subprocess.run([openssl_tool(), "pkeyutl", "-verify", "-pubin", "-inkey", str(directory / "public.der"), "-keyform", "DER", "-rawin", "-in", str(directory / "message"), "-sigfile", str(directory / "signature")], capture_output=True, timeout=30)
        require(result.returncode == 0, "publisher signature does not match package bytes")
    return hashlib.sha256(key).hexdigest()


def member_name(name):
    require(isinstance(name, str) and 0 < len(name) <= 200 and re.fullmatch(r"[A-Za-z0-9._/-]+", name), "invalid package member name")
    parts = name.split("/")
    require(len(parts) <= 8, "package member is too deep")
    for part in parts:
        require(part and not part.startswith(".") and not part.endswith("."), "unsafe package member path")
        stem = part.split(".")[0].upper()
        require(stem not in {"CON", "PRN", "AUX", "NUL"} and not re.fullmatch(r"(?:COM|LPT)[0-9]", stem), "Windows-reserved package member")
    return name


def package_members(data):
    """Bounded extraction into memory; writes and manifest checks happen later."""
    require(len(data) <= MAX_PACKAGE, "package exceeds size limit")
    out = {}
    seen = set()
    total = 0
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        require(0 < len(entries) <= MAX_FILES, "package file count exceeds limit")
        for info in entries:
            require(info.orig_filename == info.filename, "truncated package member name")
            name = member_name(info.filename)
            require(name.lower() not in seen, "duplicate package member")
            seen.add(name.lower())
            mode = info.external_attr >> 16
            require(not info.is_dir() and stat.S_IFMT(mode) in (0, stat.S_IFREG), "package member is not a plain file")
            require(not info.flag_bits & 1 and info.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED), "unsupported ZIP entry")
            limit = (20 << 20) if name == "tile.wasm" else (8 << 20)
            require(0 <= info.file_size <= limit, "package member exceeds size limit")
            total += info.file_size
            require(total <= MAX_PACKAGE, "unpacked package exceeds size limit")
            with archive.open(info) as stream:
                content = stream.read(limit + 1)
            require(len(content) == info.file_size, "package member length mismatch")
            out[name] = content
    require({"extension.json", "tile.wasm", "README.md"} <= out.keys(), "package lacks required files")
    return out


def safe_relative(text):
    require(isinstance(text, str) and "\\" not in text, "invalid receipt path")
    path = Path(text)
    require(not path.is_absolute() and ".." not in path.parts and path.as_posix() == text, "unsafe receipt path")
    return path


def plain_under(root, relative):
    relative = safe_relative(relative.as_posix() if isinstance(relative, Path) else relative)
    path = Path(root)
    for part in relative.parts:
        path /= part
        require(not path.is_symlink(), f"linked provenance path: {relative}")
    return path


def verify_imports(root, lock, import_pins=None):
    """Verify archived bytes AND every bundle member, never just edited hashes."""
    pins = IMPORTS if import_pins is None else import_pins
    imported = {}
    evidence_files = set()
    for entry in lock.get("imports", []):
        identity = entry["id"]
        require(identity in pins and identity not in imported, "unknown or repeated signed import")
        version, repository, pinned = pins[identity]
        require(entry["version"] == version and entry["sourceRepository"] == repository, "signed import identity mismatch")
        require(entry["publisherKey"] == pinned and entry["reproducible"] is False, "receipt is not a trust pin or a reproducibility claim")
        for field in ("sourceCommit", "sdkCommit", "runtimeCommit"):
            require(re.fullmatch(r"[0-9a-f]{40}", entry[field]), f"invalid immutable {field}")
        filename = f"{identity}-{version}.pwtile"
        relative = EVIDENCE / identity / version / filename
        require(entry["packagePath"] == relative.as_posix() and entry["signaturePath"] == relative.as_posix() + ".pwsig", "unexpected package evidence path")
        evidence_files.update((entry["packagePath"], entry["signaturePath"]))
        url = f"{repository}/releases/download/v{version}/{filename}"
        require(entry["packageUrl"] == url and entry["signatureUrl"] == url + ".pwsig", "unexpected immutable release URL")
        data = read_bounded(plain_under(root, relative), MAX_PACKAGE)
        signature = read_bounded(plain_under(root, entry["signaturePath"]), MAX_SIGNATURE)
        require(sha(data) == entry["packageSha256"] and sha(signature) == entry["signatureSha256"], "signed artifact digest mismatch")
        require(verify_signature(data, signature, pinned) == entry["publisherKeyId"], "publisher key ID mismatch")
        members = package_members(data)
        manifest = json_bytes(members["extension.json"])
        require(manifest["id"] == identity and manifest["version"] == version, "signed package manifest identity mismatch")
        require(manifest.get("pitwall") == entry["minimumRuntime"], "minimum runtime receipt mismatch")
        require(members["tile.wasm"][:8] == b"\0asm\x0d\0\x01\0", "signed payload is not a component")
        prefix = BUNDLE / identity
        rows = [row for row in lock["files"] if Path(row["path"]).is_relative_to(prefix)]
        require({row["origin"].get("packageMember") for row in rows} == set(members) and len(rows) == len(members), "signed import member inventory mismatch")
        for row in rows:
            origin = row["origin"]
            require(origin["kind"] == "signed-package" and origin["packageSha256"] == entry["packageSha256"], "signed import origin mismatch")
            name = origin["packageMember"]
            require(row["path"] == (prefix / name).as_posix(), "signed import member destination mismatch")
            require(read_bounded(plain_under(root, row["path"]), MAX_PACKAGE) == members[name], "retained member differs from signed package")
        imported[identity] = entry
    evidence_root = plain_under(root, EVIDENCE)
    actual = set()
    if evidence_root.exists():
        for path in evidence_root.rglob("*"):
            require(not path.is_symlink(), "linked package evidence")
            require(path.is_dir() or path.is_file(), "special package evidence file")
            if path.is_file():
                actual.add(path.relative_to(root).as_posix())
    require(actual == evidence_files, "package evidence inventory differs from signed imports")
    return imported
