//! Hash-pinned program downloads (Tile SDK services §13.2). Networking is
//! supplied by the host; these checks and bounded archive readers are
//! shared by the real host and harness. Nothing is executed here.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::package::{self, zip};

pub const MAX_BYTES: u64 = super::source::MAX_BYTES;
/// A single hash-pinned native runtime can be larger after decompression.
/// Network transfers and multi-file archives keep their existing limits.
pub const MAX_GZIP_BYTES: u64 = 128 << 20;
pub const MAX_FILES: usize = super::source::MAX_FILES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unpack { None, Zip, TarGz, Gzip }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub sha256: String,
    /// A new relative file (none/gzip) or directory (zip/tar-gz).
    pub to: String,
    pub unpack: Unpack,
    /// Reuse only a plain file matching this expanded runtime hash.
    pub unpacked_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub path: String,
    /// Bytes installed, after decompression.
    pub bytes: u64,
}

/// One bounded GET, without credentials, cookies or a proxy. The host
/// must enforce HTTPS, a timeout, the byte limit, and [`permits`] on each
/// redirect target before sending to it. It must also stop a request if
/// its live programs grant is revoked. Returned errors contain no secrets.
pub trait Fetcher: Sync {
    fn get(&self, url: &str, allowed: &[String], limit: u64) -> Result<Vec<u8>, String>;
    /// Live grant/cancellation check, including before final publication.
    fn still_allowed(&self) -> bool;
}

fn live(fetch: &dyn Fetcher) -> Result<(), String> {
    if fetch.still_allowed() { Ok(()) } else { Err("The download was cancelled or its programs permission was revoked.".into()) }
}

fn address(text: &str) -> Result<url::Url, String> {
    if text.len() > 2048 || text.chars().any(|c| c.is_whitespace() || c.is_control()) || text.contains(['\\', '#']) {
        return Err("A download needs an HTTPS address without whitespace, backslashes or a fragment.".into());
    }
    let u = url::Url::parse(text).map_err(|_| "A download needs a valid HTTPS address.")?;
    if u.scheme() != "https" || u.host_str().is_none() || !u.username().is_empty() || u.password().is_some() {
        return Err("A download needs an HTTPS address without a user or password.".into());
    }
    Ok(u)
}

/// A literal HTTPS origin and path/query pattern. `*` matches any run of
/// characters in the path/query only; it never widens the origin.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    let u = address(pattern)?;
    let authority = pattern.strip_prefix("https://").ok_or("A download pattern must start with https://.")?.split(['/', '?']).next().unwrap_or_default();
    if authority.contains('*') || u.host_str().is_some_and(|h| h.contains('*')) {
        return Err("A download pattern names an exact host; * is only allowed after it.".into());
    }
    Ok(())
}

fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut i, mut j, mut star, mut after) = (0, 0, None, 0);
    while j < t.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some(i);
            i += 1;
            after = j;
        } else if i < p.len() && p[i] == t[j] {
            i += 1;
            j += 1;
        } else if let Some(s) = star {
            after += 1;
            j = after;
            i = s + 1;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == b'*' { i += 1; }
    i == p.len()
}

pub fn permits(patterns: &[String], text: &str) -> bool {
    let Ok(u) = address(text) else { return false };
    patterns.iter().any(|p| {
        if check_pattern(p).is_err() { return false; }
        let Ok(pattern) = address(p) else { return false };
        pattern.origin() == u.origin() && glob(&pattern[url::Position::BeforePath..], &u[url::Position::BeforePath..])
    })
}

/// Portable path parts, shared with the tar reader. Empty, absolute,
/// traversal, Windows device/stream and ambiguous names are refused.
pub(crate) fn relative_parts(name: &str) -> Result<Vec<String>, String> {
    let bad = || "A download path must stay inside its data folder, with plain relative names.".to_string();
    if name.is_empty() || name.len() > 1000 || name.starts_with('/') || name.contains(['\\', ':']) || name.chars().any(char::is_control) {
        return Err(bad());
    }
    let parts: Vec<String> = name.split('/').map(str::to_string).collect();
    if parts.len() > 32 { return Err(bad()); }
    for p in &parts {
        let stem = p.split('.').next().unwrap_or_default().to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
        if p.is_empty() || matches!(p.as_str(), "." | "..") || p.ends_with(['.', ' ']) || device || p.contains(['<', '>', '"', '|', '?', '*']) {
            return Err(bad());
        }
    }
    Ok(parts)
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

/// Fetch and verify before creating any destination. Unpack in a fresh
/// staging directory with Pitwall's own readers; publish only after all
/// validation succeeds. Existing destinations and symlink parents are
/// refused. The host must serialize installs for an extension and ensure
/// its data root is the extension's private directory.
pub fn download(data_root: &Path, allowed: &[String], req: &Request, fetch: &dyn Fetcher) -> Result<Installed, String> {
    let parts = relative_parts(&req.to)?;
    if req.sha256.len() != 64 || !req.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("A download needs its pinned SHA-256 (64 hexadecimal digits).".into());
    }
    if !permits(allowed, &req.url) {
        return Err("The download address isn't allowed by its programs.downloads patterns.".into());
    }
    if let Some(hash) = &req.unpacked_sha256 {
        if req.unpack != Unpack::Gzip || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("A reusable runtime needs gzip and its pinned installed SHA-256.".into()); }
        if let Some(installed) = cached_runtime(data_root, &parts, hash, fetch)? { return Ok(installed); }
    }
    live(fetch)?;
    let body = fetch.get(&req.url, allowed, MAX_BYTES)?;
    live(fetch)?;
    if body.len() as u64 > MAX_BYTES { return Err("The download is larger than 50 MiB.".into()); }
    if !package::sha256(&body).eq_ignore_ascii_case(&req.sha256) {
        return Err("The download doesn't match its pinned SHA-256; nothing was installed.".into());
    }
    if !std::fs::symlink_metadata(data_root).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
        return Err("The extension's data folder isn't a plain directory.".into());
    }
    let root = data_root.canonicalize().map_err(|e| e.to_string())?;
    let stage_path = root.join(format!(".download-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&stage_path).map_err(|e| e.to_string())?;
    let stage = Stage(stage_path);
    let payload = stage.0.join("payload");
    match req.unpack {
        Unpack::None => write_new(&payload, &body, true)?,
        Unpack::Gzip => {
            let mut decoded = Vec::new();
            flate2::read::GzDecoder::new(body.as_slice()).take(MAX_GZIP_BYTES + 1).read_to_end(&mut decoded).map_err(|e| format!("The gzip file is damaged: {e}"))?;
            if decoded.len() as u64 > MAX_GZIP_BYTES { return Err("The runtime is larger than 128 MiB unpacked.".into()); }
            if req.unpacked_sha256.as_ref().is_some_and(|expected| !package::sha256(&decoded).eq_ignore_ascii_case(expected)) { return Err("The runtime doesn't match its pinned installed SHA-256.".into()); }
            write_new(&payload, &decoded, true)?;
        }
        Unpack::TarGz => super::npm::unpack_program(&body, &payload)?,
        Unpack::Zip => {
            let entries = zip::list(&body, zip::Limits { packed: MAX_BYTES, unpacked: MAX_BYTES, files: MAX_FILES, entry: MAX_BYTES }, &|n| relative_parts(n).map(|_| ()))?;
            std::fs::create_dir(&payload).map_err(|e| e.to_string())?;
            for entry in &entries {
                let bytes = zip::read(&body, entry)?;
                let to = payload.join(&entry.name);
                std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
                write_new(&to, &bytes, entry.executable)?;
            }
        }
    }
    let bytes = installed_size(&payload)?;
    live(fetch)?;
    let mut parent = root;
    for part in &parts[..parts.len() - 1] {
        parent.push(part);
        match std::fs::symlink_metadata(&parent) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
            Ok(_) => return Err("A download's parent isn't a plain directory.".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&parent).map_err(|e| e.to_string())?,
            Err(e) => return Err(e.to_string()),
        }
    }
    let dest = parent.join(parts.last().unwrap());
    match std::fs::symlink_metadata(&dest) {
        Ok(_) => return Err("A download never replaces an existing path; choose a new version's path.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    live(fetch)?;
    crate::platform::rename_new(&payload, &dest).map_err(|e| format!("The download couldn't be installed: {e}"))?;
    Ok(Installed { path: req.to.clone(), bytes })
}

/// Walk every component without following links, then hash a bounded plain file.
/// A modified existing executable is refused; it is never silently overwritten.
fn cached_runtime(root: &Path, parts: &[String], expected: &str, fetch: &dyn Fetcher) -> Result<Option<Installed>, String> {
    live(fetch)?;
    let mut path = root.to_path_buf();
    let root_meta = std::fs::symlink_metadata(root).map_err(|e| e.to_string())?;
    if !root_meta.is_dir() || root_meta.file_type().is_symlink() { return Err("The runtime data root isn't a plain directory.".into()); }
    for (index, part) in parts.iter().enumerate() {
        path.push(part);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if meta.file_type().is_symlink() || (index + 1 < parts.len() && !meta.is_dir()) { return Err("A runtime path must not follow a link or a non-directory parent.".into()); }
        if index + 1 == parts.len() && (!meta.is_file() || meta.len() > MAX_GZIP_BYTES) { return Err("The existing runtime isn't a bounded plain file.".into()); }
    }
    use sha2::{Digest, Sha256};
    let mut input = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new(); let mut bytes = 0u64; let mut buffer = [0u8; 65536];
    loop {
        live(fetch)?;
        let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        bytes += n as u64;
        if bytes > MAX_GZIP_BYTES { return Err("The existing runtime is larger than 128 MiB.".into()); }
        hash.update(&buffer[..n]);
    }
    if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) { return Err("The private runtime was changed; it was not used or overwritten.".into()); }
    live(fetch)?;
    Ok(Some(Installed { path: parts.join("/"), bytes }))
}

fn write_new(path: &Path, bytes: &[u8], executable: bool) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(|e| e.to_string())?;
    drop(f);
    if executable { crate::platform::make_executable(path).map_err(|e| e.to_string())?; }
    Ok(())
}

fn installed_size(path: &Path) -> Result<u64, String> {
    let m = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if m.is_file() { return Ok(m.len()); }
    std::fs::read_dir(path).map_err(|e| e.to_string())?.map(|e| installed_size(&e.map_err(|e| e.to_string())?.path())).sum()
}

#[cfg(test)]
mod tests;
