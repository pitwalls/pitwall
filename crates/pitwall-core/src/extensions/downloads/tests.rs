use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use crate::testing::{npm::{gzip, tgz, TarItem}, TempDir};

const URL: &str = "https://releases.example.com/tool/v1/tool.gz";

struct Fetch { bytes: Vec<u8>, calls: AtomicUsize }
impl Fetch {
    fn new(bytes: Vec<u8>) -> Self { Self { bytes, calls: AtomicUsize::new(0) } }
}
impl Fetcher for Fetch {
    fn still_allowed(&self) -> bool { true }
    fn get(&self, url: &str, allowed: &[String], limit: u64) -> Result<Vec<u8>, String> {
        assert!(permits(allowed, url));
        assert_eq!(limit, MAX_BYTES);
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(self.bytes.clone())
    }
}

#[test]
fn a_revoke_before_publication_removes_the_staged_download() {
    struct Revoked(AtomicUsize);
    impl Fetcher for Revoked {
        fn get(&self, _: &str, _: &[String], _: u64) -> Result<Vec<u8>, String> { Ok(b"binary".to_vec()) }
        fn still_allowed(&self) -> bool { self.0.fetch_add(1, Ordering::Relaxed) < 2 }
    }
    let t = TempDir::new("download-revoked");
    let error = download(t.path(), &allowed(), &req(b"binary", Unpack::None), &Revoked(AtomicUsize::new(0))).unwrap_err();
    assert!(error.contains("revoked"));
    assert!(empty(t.path()));
}

fn req(bytes: &[u8], unpack: Unpack) -> Request {
    Request { url: URL.into(), sha256: package::sha256(bytes), to: "versions/v1".into(), unpack, unpacked_sha256: None }
}
fn allowed() -> Vec<String> { vec!["https://releases.example.com/tool/*".into()] }
fn empty(p: &Path) -> bool { std::fs::read_dir(p).unwrap().next().is_none() }

#[test]
fn patterns_keep_an_exact_https_origin_and_match_the_path() {
    let patterns = allowed();
    assert!(permits(&patterns, URL));
    assert!(permits(&["https://releases.example.com/*/tool*?v=*".into()], "https://releases.example.com/v2/tool.zip?v=2"));
    for url in ["http://releases.example.com/tool/a", "https://releases.example.com.evil.test/tool/a", "https://evil.test/tool/a", "https://releases.example.com:444/tool/a", "https://user@releases.example.com/tool/a", "https://releases.example.com/other/a", "https://releases.example.com/tool/a#x"] {
        assert!(!permits(&patterns, url), "{url}");
    }
    for p in ["http://example.com/*", "https://*.example.com/a", "https://example.*/a", "https://user:password@example.com/a", "https://example.com/a\\b"] {
        assert!(check_pattern(p).is_err(), "{p}");
    }
}

#[test]
fn a_hash_mismatch_or_unlisted_url_leaves_nothing() {
    let t = TempDir::new("download-integrity");
    let fetch = Fetch::new(b"binary".to_vec());
    let mut r = req(&fetch.bytes, Unpack::None);
    r.url = "https://other.example.com/tool".into();
    assert!(download(t.path(), &allowed(), &r, &fetch).unwrap_err().contains("isn't allowed"));
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 0);
    r.url = URL.into();
    r.sha256 = "0".repeat(64);
    assert!(download(t.path(), &allowed(), &r, &fetch).unwrap_err().contains("SHA-256"));
    assert!(empty(t.path()));
    r.sha256 = "invalid".into();
    assert!(download(t.path(), &allowed(), &r, &fetch).is_err());
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 1);
}

#[test]
fn plain_and_gzip_files_install_and_existing_files_stay() {
    for kind in [Unpack::None, Unpack::Gzip] {
        let t = TempDir::new("download-file");
        let bytes = if kind == Unpack::Gzip { gzip(b"program") } else { b"program".to_vec() };
        let fetch = Fetch::new(bytes);
        let r = req(&fetch.bytes, kind);
        let out = download(t.path(), &allowed(), &r, &fetch).unwrap();
        assert_eq!(out, Installed { path: "versions/v1".into(), bytes: 7 });
        assert_eq!(std::fs::read(t.path().join(&out.path)).unwrap(), b"program");
        assert!(download(t.path(), &allowed(), &r, &fetch).unwrap_err().contains("existing"));
        assert_eq!(std::fs::read(t.path().join(&out.path)).unwrap(), b"program");
        assert!(std::fs::read_dir(t.path()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(".download-")));
    }
}

#[test]
fn zip_and_tar_unpack_with_their_own_readers() {
    let files = vec![("bin/tool".into(), b"program".to_vec()), ("README".into(), b"readme".to_vec())];
    let tar = tgz(&[TarItem::file("bin/tool", b"program"), TarItem::file("README", b"readme")]);
    for (kind, bytes) in [(Unpack::Zip, zip::write(&files)), (Unpack::TarGz, tar)] {
        let t = TempDir::new("download-archive");
        let fetch = Fetch::new(bytes);
        let out = download(t.path(), &allowed(), &req(&fetch.bytes, kind), &fetch).unwrap();
        assert_eq!(out.bytes, 13);
        assert_eq!(std::fs::read(t.path().join("versions/v1/bin/tool")).unwrap(), b"program");
    }
}

#[test]
fn hostile_archives_never_publish_their_partial_files() {
    let bad_names = ["../outside", "/absolute", "C:/outside", "a/../../outside", "a\\outside", "NUL", "a/CON.txt", "a./file"];
    for name in bad_names {
        let z = zip::write(&[("good".into(), b"good".to_vec()), (name.into(), b"bad".to_vec())]);
        let tar = tgz(&[TarItem::file("good", b"good"), TarItem::file(name, b"bad")]);
        for (kind, bytes) in [(Unpack::Zip, z), (Unpack::TarGz, tar)] {
            let t = TempDir::new("download-hostile");
            let fetch = Fetch::new(bytes);
            assert!(download(t.path(), &allowed(), &req(&fetch.bytes, kind), &fetch).is_err(), "{kind:?} {name}");
            assert!(empty(t.path()), "{kind:?} {name}");
        }
    }
}

#[test]
fn paths_duplicates_links_and_damaged_archives_are_refused() {
    let t = TempDir::new("download-paths");
    let fetch = Fetch::new(b"ok".to_vec());
    for to in ["", ".", "../outside", "/outside", "a//b", "a/../b", "a/./b", "NUL", "C:relative", "x."] {
        let mut r = req(&fetch.bytes, Unpack::None);
        r.to = to.into();
        assert!(download(t.path(), &allowed(), &r, &fetch).is_err(), "{to}");
    }
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 0);
    let duplicate = tgz(&[TarItem::file("Tool", b"1"), TarItem::file("tool", b"2")]);
    let link = tgz(&[TarItem::link(b'2', "link", "../outside")]);
    let mut corrupt = gzip(b"binary");
    let n = corrupt.len(); corrupt[n - 8] ^= 1;
    for (kind, bytes) in [(Unpack::TarGz, duplicate), (Unpack::TarGz, link), (Unpack::Gzip, corrupt)] {
        let fetch = Fetch::new(bytes);
        assert!(download(t.path(), &allowed(), &req(&fetch.bytes, kind), &fetch).is_err());
        assert!(empty(t.path()));
    }
}

#[test]
fn an_existing_symlink_parent_cannot_redirect_an_install() {
    let t = TempDir::new("download-parent");
    let outside = TempDir::new("download-outside");
    // Windows without Developer Mode may not permit creating a symlink.
    if crate::platform::symlink(outside.path(), &t.path().join("versions")).is_err() { return; }
    let fetch = Fetch::new(b"program".to_vec());
    assert!(download(t.path(), &allowed(), &req(&fetch.bytes, Unpack::None), &fetch).unwrap_err().contains("parent"));
    assert!(empty(outside.path()));
}

#[test]
fn archive_special_files_and_broken_gzip_trailers_are_refused() {
    let t = TempDir::new("download-special");
    let mut archives = vec![
        tgz(&[TarItem::link(b'1', "hard", "outside")]),
        tgz(&[TarItem::special(b'6', "pipe")]),
        tgz(&[TarItem::dir("/")]),
    ];
    let mut damaged = tgz(&[TarItem::file("binary", b"ok")]);
    let n = damaged.len(); damaged[n - 8] ^= 1;
    archives.push(damaged);
    for bytes in archives {
        let fetch = Fetch::new(bytes);
        assert!(download(t.path(), &allowed(), &req(&fetch.bytes, Unpack::TarGz), &fetch).is_err());
        assert!(empty(t.path()));
    }
}

#[test]
fn a_small_compressed_file_cannot_expand_past_the_limit() {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let chunk = [0u8; 64 * 1024];
    for _ in 0..(MAX_GZIP_BYTES / chunk.len() as u64 + 1) { encoder.write_all(&chunk).unwrap(); }
    let fetch = Fetch::new(encoder.finish().unwrap());
    let t = TempDir::new("download-bomb");
    assert!(download(t.path(), &allowed(), &req(&fetch.bytes, Unpack::Gzip), &fetch).unwrap_err().contains("128 MiB"));
    assert!(empty(t.path()));
}

#[test]
fn archive_executables_keep_only_the_executable_bits() {
    let mut zip = zip::write(&[("bin/tool.exe".into(), b"program".to_vec())]);
    let at = zip.windows(4).position(|b| b == b"PK\x01\x02").unwrap();
    zip[at + 38..at + 42].copy_from_slice(&(0o104755u32 << 16).to_le_bytes());
    let tar = tgz(&[TarItem::exe("bin/tool.exe", b"program")]);
    for (kind, bytes) in [(Unpack::Zip, zip), (Unpack::TarGz, tar)] {
        let t = TempDir::new("download-executable");
        let fetch = Fetch::new(bytes);
        download(t.path(), &allowed(), &req(&fetch.bytes, kind), &fetch).unwrap();
        assert!(crate::platform::is_executable(&t.path().join("versions/v1/bin/tool.exe")));
    }
}

#[test]
fn a_pinned_single_runtime_can_expand_beyond_the_archive_limit() {
    let data = vec![0u8; (MAX_BYTES + 1) as usize];
    let fetch = Fetch::new(gzip(&data));
    drop(data);
    let temp = TempDir::new("large-native-runtime");
    let installed = download(temp.path(), &allowed(), &req(&fetch.bytes, Unpack::Gzip), &fetch).unwrap();
    assert_eq!(installed.bytes, MAX_BYTES + 1);
    assert_eq!(std::fs::metadata(temp.path().join(installed.path)).unwrap().len(), MAX_BYTES + 1);
}

#[test]
fn a_private_runtime_is_reused_only_with_the_pinned_installed_hash() {
    let temp = TempDir::new("runtime-cache");
    let bytes = gzip(b"verified runtime");
    let fetch = Fetch::new(bytes.clone());
    let mut request = req(&bytes, Unpack::Gzip);
    request.unpacked_sha256 = Some(package::sha256(b"verified runtime"));
    let first = download(temp.path(), &allowed(), &request, &fetch).unwrap();
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 1);
    let second = download(temp.path(), &allowed(), &request, &fetch).unwrap();
    assert_eq!(first, second);
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 1, "verified reuse makes no network request");
    std::fs::write(temp.path().join(&first.path), b"modified").unwrap();
    assert!(download(temp.path(), &allowed(), &request, &fetch).unwrap_err().contains("changed"));
    assert_eq!(std::fs::read(temp.path().join(first.path)).unwrap(), b"modified");
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 1);
}

#[test]
fn a_runtime_with_the_wrong_installed_hash_is_never_published() {
    let temp = TempDir::new("runtime-wrong-installed-hash");
    let bytes = gzip(b"runtime"); let fetch = Fetch::new(bytes.clone());
    let mut request = req(&bytes, Unpack::Gzip);
    request.unpacked_sha256 = Some(package::sha256(b"different runtime"));
    assert!(download(temp.path(), &allowed(), &request, &fetch).unwrap_err().contains("installed SHA-256"));
    assert!(empty(temp.path()));
}

#[test]
fn a_cached_runtime_never_follows_a_link() {
    let temp = TempDir::new("runtime-cache-links");
    let outside = TempDir::new("runtime-cache-outside");
    std::fs::write(outside.path().join("node"), b"runtime").unwrap();
    std::fs::create_dir_all(temp.path().join("versions")).unwrap();
    if crate::platform::symlink(&outside.path().join("node"), &temp.path().join("versions/v1")).is_err() { return; }
    let bytes = gzip(b"runtime"); let fetch = Fetch::new(bytes.clone());
    let mut request = req(&bytes, Unpack::Gzip);
    request.unpacked_sha256 = Some(package::sha256(b"runtime"));
    assert!(download(temp.path(), &allowed(), &request, &fetch).unwrap_err().contains("link"));
    assert_eq!(fetch.calls.load(Ordering::Relaxed), 0);
    assert_eq!(std::fs::read(outside.path().join("node")).unwrap(), b"runtime");
}
