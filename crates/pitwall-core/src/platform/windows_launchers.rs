//! Read-only checks before Windows discovery probes a launcher. npm can leave
//! a text placeholder named `claude.exe`; starting it opens an OS error dialog.
//! Keep this module portable so the broken-install cases run on every CI host.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Windows native images, rather than DOS/16-bit files or npm text stubs.
/// This validates bounded PE headers/sections, not whether a program will run
/// successfully (its dependencies, signature and CPU support are Windows' job).
fn native_image(path: &Path) -> bool {
    fn check(path: &Path) -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut dos = [0; 64];
        file.read_exact(&mut dos)?;
        if &dos[..2] != b"MZ" {
            return Ok(false);
        }
        let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap()) as u64;
        if !(64..=1024 * 1024).contains(&offset) || offset + 24 > len {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0; 24];
        file.read_exact(&mut header)?;
        if &header[..4] != b"PE\0\0" {
            return Ok(false);
        }
        let sections = u16::from_le_bytes([header[6], header[7]]) as u64;
        let optional = u16::from_le_bytes([header[20], header[21]]) as u64;
        let flags = u16::from_le_bytes([header[22], header[23]]);
        if sections == 0
            || sections > 96
            || !(96..=4096).contains(&optional)
            || flags & 2 == 0
            || flags & 0x2000 != 0
            || offset + 24 + optional + sections * 40 > len
        {
            return Ok(false);
        }
        let mut magic = [0; 2];
        file.read_exact(&mut magic)?;
        if !matches!(u16::from_le_bytes(magic), 0x10b | 0x20b) {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(offset + 24 + optional))?;
        for _ in 0..sections {
            let mut section = [0; 40];
            file.read_exact(&mut section)?;
            let size = u32::from_le_bytes(section[16..20].try_into().unwrap()) as u64;
            let start = u32::from_le_bytes(section[20..24].try_into().unwrap()) as u64;
            if size > 0 && (start == 0 || start + size > len) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    check(path).unwrap_or(false)
}

pub(crate) fn usable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "exe" | "com" => native_image(path),
        "cmd" | "bat" | "ps1" => {
            // npm's launcher forwards directly to this package-relative image.
            // Old Node/cli.js shims and unrelated command scripts stay valid.
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_ascii_lowercase());
            if name.as_deref() != Some("claude") {
                return true;
            }
            let text = File::open(path)
                .ok()
                .and_then(|file| {
                    let mut bytes = Vec::new();
                    file.take(64 * 1024).read_to_end(&mut bytes).ok()?;
                    String::from_utf8(bytes).ok()
                })
                .unwrap_or_default()
                .replace('/', "\\")
                .to_ascii_lowercase();
            if text.contains("@anthropic-ai\\claude-code\\bin\\claude.exe")
                && (text.contains("%dp0%") || text.contains("%~dp0") || text.contains("$basedir"))
            {
                return path.parent().is_some_and(|root| {
                    native_image(
                        &root
                            .join("node_modules")
                            .join("@anthropic-ai")
                            .join("claude-code")
                            .join("bin")
                            .join("claude.exe"),
                    )
                });
            }
            true
        }
        // PATHEXT may include user-provided script types; the shell owns those.
        _ => true,
    }
}

/// Preserve PATH ordering while rejecting entries Windows cannot execute.
pub(super) fn pick_where(out: &str, exts: &[String]) -> Option<String> {
    out.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            exts.iter().any(|e| lower.ends_with(e)) && usable(Path::new(line))
        })
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn image(path: &Path) {
        let mut bytes = vec![0; 1024];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&128u32.to_le_bytes());
        bytes[128..132].copy_from_slice(b"PE\0\0");
        bytes[132..134].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes[134..136].copy_from_slice(&1u16.to_le_bytes());
        bytes[148..150].copy_from_slice(&240u16.to_le_bytes());
        bytes[150..152].copy_from_slice(&2u16.to_le_bytes());
        bytes[152..154].copy_from_slice(&0x20bu16.to_le_bytes());
        bytes[408..412].copy_from_slice(&128u32.to_le_bytes());
        bytes[412..416].copy_from_slice(&512u32.to_le_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn rejects_text_dos_and_truncated_images_without_running_them() {
        let dir = TempDir::new("windows-launchers");
        let exe = dir.path().join("claude.exe");
        std::fs::write(&exe, "#!/bin/sh\necho native binary not installed\n").unwrap();
        assert!(!usable(&exe));
        std::fs::write(&exe, vec![0; 500]).unwrap();
        assert!(!usable(&exe));
        image(&exe);
        assert!(usable(&exe));
        let mut bytes = std::fs::read(&exe).unwrap();
        bytes[128..132].copy_from_slice(b"NE\0\0");
        std::fs::write(&exe, &bytes).unwrap();
        assert!(!usable(&exe));
        image(&exe);
        let file = std::fs::OpenOptions::new().write(true).open(&exe).unwrap();
        file.set_len(600).unwrap();
        assert!(!usable(&exe), "truncated section payload is not runnable");
    }

    #[test]
    fn npm_native_shim_requires_a_real_image_but_legacy_js_shims_work() {
        let dir = TempDir::new("windows-launchers");
        let cmd = dir.path().join("claude.cmd");
        let target = dir
            .path()
            .join("node_modules/@anthropic-ai/claude-code/bin/claude.exe");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        for suffix in [
            r"\node_modules\@anthropic-ai\claude-code\bin\claude.exe",
            "/node_modules/@anthropic-ai/claude-code/bin/claude.exe",
        ] {
            std::fs::write(
                &cmd,
                format!("@ECHO off\nSET dp0=%~dp0\n\"%dp0%{suffix}\" %*\n"),
            )
            .unwrap();
            assert!(!usable(&cmd), "missing native npm payload");
            std::fs::write(&target, "#!/bin/sh\necho missing\n").unwrap();
            assert!(!usable(&cmd));
            image(&target);
            assert!(usable(&cmd));
            std::fs::remove_file(&target).unwrap();
        }
        std::fs::write(
            &cmd,
            r#"node "%~dp0\node_modules\@anthropic-ai\claude-code\cli.js" %*"#,
        )
        .unwrap();
        assert!(usable(&cmd));
        let ps1 = dir.path().join("claude.ps1");
        std::fs::write(
            &ps1,
            r#"& "$basedir/node_modules/@anthropic-ai/claude-code/bin/claude.exe" $args"#,
        )
        .unwrap();
        assert!(!usable(&ps1));
        std::fs::write(&target, "native binary not installed").unwrap();
        assert!(!usable(&ps1));
        image(&target);
        assert!(usable(&ps1));
        std::fs::write(
            &ps1,
            r#"& node "$basedir/node_modules/@anthropic-ai/claude-code/cli.js" $args"#,
        )
        .unwrap();
        assert!(usable(&ps1));
    }

    #[test]
    fn chooses_usable_fallback_in_path_order_and_never_extensionless_shim() {
        let dir = TempDir::new("windows-launchers");
        let bad = dir.path().join("bad");
        let good = dir.path().join("good");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::create_dir_all(&good).unwrap();
        let stub = bad.join("claude.exe");
        let valid = good.join("claude.exe");
        let shim = bad.join("claude");
        std::fs::write(&stub, "#!/bin/sh\n").unwrap();
        std::fs::write(&shim, "#!/bin/sh\n").unwrap();
        image(&valid);
        let out = format!(
            "{}\r\n{}\r\n{}\r\n",
            shim.display(),
            stub.display(),
            valid.display()
        );
        let exts = vec![".exe".into(), ".cmd".into()];
        assert_eq!(
            pick_where(&out, &exts),
            Some(valid.to_string_lossy().into_owned())
        );
        assert!(pick_where(&format!("{}\n{}", shim.display(), stub.display()), &exts).is_none());
        let cmd = bad.join("claude.cmd");
        std::fs::write(
            &cmd,
            r#"@echo off
"%~dp0\node_modules\@anthropic-ai\claude-code\bin\claude.exe" %*"#,
        )
        .unwrap();
        assert_eq!(
            pick_where(&format!("{}\n{}", cmd.display(), valid.display()), &exts),
            Some(valid.to_string_lossy().into_owned())
        );
        std::fs::write(&cmd, "@echo off\nnode cli.js %*\n").unwrap();
        assert_eq!(
            pick_where(&format!("{}\n{}", cmd.display(), valid.display()), &exts),
            Some(cmd.to_string_lossy().into_owned())
        );
    }
}
