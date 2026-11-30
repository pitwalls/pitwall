//! [`Exec`] on this machine: `std::process` and `std::fs`. The only place in
//! the core (besides `platform/`) that starts processes.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{Cmd, DirEntry, Exec, FileKind, OnChange, Out, PwError, Result, Stat, WatchSpec, Watching};
use crate::platform;

/// This machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalExec;

fn err(path: &str, e: std::io::Error) -> PwError {
    PwError::from(e).context(path)
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    })
}

impl Exec for LocalExec {
    fn run(&self, cmd: &Cmd) -> Result<Out> {
        let (program, args) = cmd.argv.split_first().ok_or("empty command")?;
        super::assert_off_ui(program);
        // The PATH it will run with (the command's own, else the app's),
        // and the program on it (`platform::on_path`: why).
        let path = cmd.env.iter().rev().find(|(k, _)| *k == "PATH").map(|(_, v)| v.to_string());
        let path = path.or_else(crate::shell::spawn_path);
        let found = path.as_deref().and_then(|p| platform::on_path(program, p));
        let mut c = Command::new(found.as_deref().unwrap_or(program));
        platform::hide_console(&mut c);
        c.args(args)
            .stdin(if cmd.stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = cmd.cwd {
            c.current_dir(dir);
        }
        // The app's PATH for what it starts (shell::adopt_login_path);
        // the command's own environment still wins.
        if let Some(path) = crate::shell::spawn_path() {
            c.env("PATH", path);
        }
        for (k, v) in cmd.env {
            c.env(k, v);
        }
        let mut child = c.spawn().map_err(|e| PwError::from(e).context(program))?;
        let writer = cmd.stdin.zip(child.stdin.take()).map(|(bytes, mut pipe)| {
            let bytes = bytes.to_vec();
            std::thread::spawn(move || {
                let _ = pipe.write_all(&bytes);
            })
        });
        let stdout = drain(child.stdout.take());
        let stderr = drain(child.stderr.take());
        // `None`: no deadline (a timeout too large to add).
        let deadline = Instant::now().checked_add(cmd.timeout);
        let mut nap = Duration::from_millis(1);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if !cmd.cancelled() && deadline.is_none_or(|d| Instant::now() < d) => {
                    std::thread::sleep(nap);
                    nap = (nap * 2).min(Duration::from_millis(25));
                }
                res => {
                    // Only ever the child we spawned ourselves.
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(match res {
                        Err(e) => PwError::from(e).context(program),
                        _ if cmd.cancelled() => PwError::other(format!("{program}: cancelled")),
                        _ => PwError::other(format!("{program}: timed out after {}s", cmd.timeout.as_secs_f32())),
                    });
                }
            }
        };
        if let Some(w) = writer {
            let _ = w.join();
        }
        Ok(Out {
            status: status.code().unwrap_or(-1),
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }

    fn read_file(&self, path: &str, max: u64) -> Result<Option<Vec<u8>>> {
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(err(path, e)),
        };
        let mut buf = Vec::new();
        file.take(max).read_to_end(&mut buf).map_err(|e| err(path, e))?;
        Ok(Some(buf))
    }

    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<()> {
        if let Some(dir) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| err(&dir.to_string_lossy(), e))?;
        }
        std::fs::write(path, bytes).map_err(|e| err(path, e))
    }

    fn remove_file(&self, path: &str) -> Result<()> {
        std::fs::remove_file(path).map_err(|e| err(path, e))
    }

    fn remove_dir(&self, path: &str) -> Result<()> {
        std::fs::remove_dir(path).map_err(|e| err(path, e))
    }

    fn copy_file(&self, from: &str, to: &str) -> Result<()> {
        std::fs::copy(from, to).map(|_| ()).map_err(|e| err(from, e))
    }

    fn stat(&self, path: &str) -> Result<Option<Stat>> {
        match std::fs::symlink_metadata(path) {
            Ok(m) => {
                let kind = kind_of(m.file_type());
                Ok(Some(Stat { kind, len: m.len() }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(path, e)),
        }
    }

    fn real_path(&self, path: &str) -> Result<String> {
        platform::canonicalize(std::path::Path::new(path))
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|e| err(path, e))
    }

    fn temp_dir(&self) -> Result<String> {
        Ok(std::env::temp_dir().to_string_lossy().into_owned())
    }

    fn home(&self) -> Result<String> {
        Ok(platform::home_dir().to_string_lossy().into_owned())
    }

    fn watch(&self, spec: &WatchSpec, on_change: OnChange) -> Result<Box<dyn Watching>> {
        super::watch::watch(spec, on_change)
    }

    fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(path).map_err(|e| err(path, e))? {
            let entry = entry.map_err(|e| err(path, e))?;
            let kind = entry.file_type().map_or(FileKind::Other, kind_of);
            out.push(DirEntry { name: entry.file_name().to_string_lossy().into_owned(), kind });
        }
        Ok(out)
    }
}

impl LocalExec {
    /// A bounded stdio exchange with a local helper. The helper and its
    /// descendants are stopped on success, failure, cancellation or timeout.
    /// The exchange runs off the caller so a blocked pipe cannot defeat the
    /// deadline. Callers must bound the messages they retain from stdout.
    pub fn interact<T: Send + 'static>(
        &self,
        cmd: &Cmd,
        exchange: impl FnOnce(&mut dyn Write, &mut dyn BufRead) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (program, args) = cmd.argv.split_first().ok_or("empty command")?;
        super::assert_off_ui(program);
        let path = cmd.env.iter().rev().find(|(k, _)| *k == "PATH").map(|(_, v)| v.to_string()).or_else(crate::shell::spawn_path);
        let found = path.as_deref().and_then(|p| platform::on_path(program, p));
        let mut command = Command::new(found.as_deref().unwrap_or(program));
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(cwd) = cmd.cwd { command.current_dir(cwd); }
        if let Some(path) = crate::shell::spawn_path() { command.env("PATH", path); }
        command.envs(cmd.env.iter().copied());
        let (mut process, stdin, stdout, mut stderr) = platform::spawn_in_group(command).map_err(|e| PwError::from(e).context(program))?;
        let Some(mut stdin) = stdin else {
            process.kill_group();
            return Err(PwError::other("the helper has no input pipe"));
        };
        // Keep stderr draining without retaining potentially secret output.
        std::thread::spawn(move || { let _ = std::io::copy(&mut stderr, &mut std::io::sink()); });
        let (sent, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = exchange(&mut stdin, &mut BufReader::new(stdout));
            let _ = sent.send(result);
        });
        let deadline = Instant::now().checked_add(cmd.timeout);
        let result = loop {
            if cmd.cancelled() { break Err(PwError::other(format!("{program}: cancelled"))); }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break Err(PwError::other(format!("{program}: timed out after {}s", cmd.timeout.as_secs_f32())));
            }
            match received.recv_timeout(Duration::from_millis(20)) {
                Ok(result) => break result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {},
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Err(PwError::other(format!("{program}: the exchange ended without a result"))),
            }
        };
        process.kill_group();
        result
    }
}

/// What a (not followed) entry is.
fn kind_of(t: std::fs::FileType) -> FileKind {
    if t.is_symlink() {
        FileKind::Symlink
    } else if t.is_dir() {
        FileKind::Dir
    } else if t.is_file() {
        FileKind::File
    } else {
        FileKind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::super::{exists, is_dir, join};
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn interactive_fixture() {
        let Ok(mode) = std::env::var("PITWALL_INTERACT_FIXTURE") else { return };
        if mode == "exchange" {
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).unwrap();
            assert_eq!(line, "hello\n");
            // More than a pipe buffer: stderr must be drained concurrently.
            std::io::stderr().write_all(&vec![b'x'; 128 * 1024]).unwrap();
            println!("PW_REPLY:{}|{}", std::env::var("PW_EXCHANGE_VALUE").unwrap(), std::env::current_dir().unwrap().display());
            std::io::stdout().flush().unwrap();
        }
        std::thread::sleep(Duration::from_secs(10));
    }

    fn fixture_argv() -> Vec<String> {
        vec![std::env::current_exe().unwrap().to_string_lossy().into_owned(), "--exact".into(), "exec::local::tests::interactive_fixture".into(), "--nocapture".into()]
    }

    #[test]
    fn interactive_exchange_preserves_cwd_env_and_stops_the_helper() {
        let dir = TempDir::new("interactive-exec");
        let cwd = LocalExec.real_path(&dir.path().to_string_lossy()).unwrap();
        let argv = fixture_argv();
        let refs: Vec<_> = argv.iter().map(String::as_str).collect();
        let started = Instant::now();
        let result = LocalExec.interact(&Cmd::new(&refs).cwd(&cwd).env(&[("PITWALL_INTERACT_FIXTURE", "exchange"), ("PW_EXCHANGE_VALUE", "an account value")]).timeout(Duration::from_secs(3)), |input, output| {
            input.write_all(b"hello\n")?;
            input.flush()?;
            loop {
                let mut line = String::new();
                if output.read_line(&mut line)? == 0 { return Err("helper closed".into()); }
                if let Some(value) = line.strip_prefix("PW_REPLY:") { return Ok(value.trim_end().to_string()); }
            }
        }).unwrap();
        assert_eq!(result, format!("an account value|{cwd}"));
        assert!(started.elapsed() < Duration::from_secs(3), "the still-running helper must be killed after the result");
    }

    #[test]
    fn interactive_deadline_and_cancellation_bound_blocked_pipe_reads() {
        let argv = fixture_argv();
        let refs: Vec<_> = argv.iter().map(String::as_str).collect();
        let stalled = |_: &mut dyn Write, output: &mut dyn BufRead| -> Result<()> {
            let mut text = String::new();
            output.read_to_string(&mut text)?;
            Ok(())
        };
        let started = Instant::now();
        let error = LocalExec.interact(&Cmd::new(&refs).env(&[("PITWALL_INTERACT_FIXTURE", "stall")]).timeout(Duration::from_millis(100)), stalled).unwrap_err();
        assert!(error.contains("timed out"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(3));
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let error = LocalExec.interact(&Cmd::new(&refs).env(&[("PITWALL_INTERACT_FIXTURE", "stall")]).cancel(&cancel), stalled).unwrap_err();
        assert!(error.contains("cancelled"), "{error}");
    }

    /// Debug builds refuse to start programs on the UI thread (it would
    /// freeze the window); other threads are unaffected.
    #[cfg(debug_assertions)]
    #[test]
    fn programs_never_run_on_the_ui_thread() {
        let off = std::thread::spawn(|| LocalExec.run(&Cmd::new(&["true"])).is_ok()).join().unwrap();
        assert!(off);
        let on = std::thread::spawn(|| {
            super::super::mark_ui_thread();
            std::panic::catch_unwind(|| LocalExec.run(&Cmd::new(&["true"]))).is_err()
        })
        .join()
        .unwrap();
        assert!(on, "running a program on the UI thread panics in debug builds");
    }

    #[test]
    fn runs_with_args_cwd_env_and_stdin() {
        let dir = TempDir::new("exec");
        let cwd = LocalExec.real_path(&dir.path().to_string_lossy()).unwrap();
        let out = LocalExec
            .run(&Cmd::new(&["sh", "-c", "pwd; printf %s \"$PW_X\"; cat; echo oops >&2; exit 3"])
                .cwd(&cwd)
                .env(&[("PW_X", "x=1")])
                .stdin(b"in\n"))
            .unwrap();
        assert_eq!(out.status, 3);
        assert!(!out.ok());
        assert_eq!(out.stdout_text(), format!("{cwd}\nx=1in\n"));
        assert_eq!(out.stderr_text(), "oops");
        assert!(LocalExec.run(&Cmd::new(&[])).is_err());
        assert!(LocalExec.run(&Cmd::new(&["/no/such/program"])).unwrap_err().starts_with("/no/such/program: "));
    }

    #[test]
    fn kills_its_own_child_on_timeout() {
        let started = Instant::now();
        let res = LocalExec.run(&Cmd::new(&["sleep", "5"]).timeout(Duration::from_millis(100)));
        assert!(res.unwrap_err().contains("timed out"));
        assert!(started.elapsed() < Duration::from_secs(3));
        // A timeout too large for a deadline means none.
        assert!(LocalExec.run(&Cmd::new(&["true"]).timeout(Duration::MAX)).unwrap().ok());
    }

    #[test]
    fn cancel_kills_its_own_child() {
        let flag = std::sync::atomic::AtomicBool::new(false);
        let started = Instant::now();
        let res = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            });
            LocalExec.run(&Cmd::new(&["sleep", "5"]).cancel(&flag))
        });
        assert!(res.unwrap_err().contains("cancelled"));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn lists_a_folder_without_following_links() {
        let dir = TempDir::new("exec-list");
        let root = dir.path().to_string_lossy().into_owned();
        LocalExec.write_file(&join(&root, "a.txt"), b"a").unwrap();
        LocalExec.write_file(&join(&root, "sub/b.txt"), b"b").unwrap();
        let mut got = LocalExec.list_dir(&root).unwrap();
        got.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(got, [
            DirEntry { name: "a.txt".into(), kind: FileKind::File },
            DirEntry { name: "sub".into(), kind: FileKind::Dir }
        ]);
        assert!(LocalExec.list_dir(&join(&root, "a.txt")).is_err(), "not a folder");
        assert!(LocalExec.list_dir(&join(&root, "gone")).is_err());
    }

    #[test]
    fn files_round_trip() {
        let dir = TempDir::new("exec-files");
        let root = dir.path().to_string_lossy().into_owned();
        let f = join(&root, "a/b/c.txt");
        assert_eq!(LocalExec.read_file(&f, 10).unwrap(), None);
        assert_eq!(LocalExec.stat(&f).unwrap(), None);
        LocalExec.write_file(&f, b"hello world").unwrap();
        assert_eq!(LocalExec.read_file(&f, 100).unwrap().as_deref(), Some(&b"hello world"[..]));
        assert_eq!(LocalExec.read_file(&f, 5).unwrap().as_deref(), Some(&b"hello"[..]), "cut at max");
        assert_eq!(LocalExec.stat(&f).unwrap(), Some(Stat { kind: FileKind::File, len: 11 }));
        assert!(is_dir(&LocalExec, &join(&root, "a/b")) && !is_dir(&LocalExec, &f));
        let g = join(&root, "copy.txt");
        LocalExec.copy_file(&f, &g).unwrap();
        assert!(exists(&LocalExec, &g));
        assert!(LocalExec.remove_dir(&join(&root, "a/b")).is_err(), "not empty");
        LocalExec.remove_file(&f).unwrap();
        LocalExec.remove_dir(&join(&root, "a/b")).unwrap();
        assert!(!exists(&LocalExec, &join(&root, "a/b")));
        assert!(LocalExec.real_path(&join(&root, "gone")).is_err());
        assert!(!LocalExec.temp_dir().unwrap().is_empty() && !LocalExec.home().unwrap().is_empty());
    }
}
