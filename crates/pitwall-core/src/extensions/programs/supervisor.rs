//! Process groups for approved program requests. The caller owns the
//! approval; this module only accepts a resolved `Prepared` command.
//! Dropping or stopping a supervisor stops its groups, including children.

use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{EnvValue, Prepared, MAX_PROGRAMS, OUTPUT_BYTES};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    Asking,
    Starting,
    Running,
    Exited,
    Failed,
    #[default]
    Stopped,
    Denied,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    pub pid: Option<u32>,
    pub exit: Option<i32>,
    pub why: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Event {
    Changed { name: String, status: Status },
    Finished { task: u32, exit: Option<i32>, stdout: String, stderr: String, private_output: bool },
    Log { name: String, text: String, stderr: bool },
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Changed { name, status } => f.debug_struct("Changed").field("name", name).field("status", status).finish(),
            Self::Log { name, text, stderr } => f.debug_struct("Log").field("name", name).field("text", text).field("stderr", stderr).finish(),
            Self::Finished { task, exit, stdout, stderr, private_output } => f.debug_struct("Finished").field("task", task).field("exit", exit).field("stdout", if *private_output { &"[private]" } else { stdout }).field("stderr", if *private_output { &"[private]" } else { stderr }).finish(),
        }
    }
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// The secure store, scoped by the app to this extension. Values only
/// exist in the launching worker and are scrubbed from all output.
pub trait Secrets: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
}

struct Job {
    stop: AtomicBool,
    done: AtomicBool,
    status: Mutex<Status>,
    command: Prepared,
    listen: Option<SocketAddr>,
    supervised: bool,
    schedule: Schedule,
}

#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    pub backoff: [Duration; 3],
    pub grace: Duration,
}

impl Default for Schedule {
    fn default() -> Self {
        Self { backoff: [Duration::from_secs(1), Duration::from_secs(5), Duration::from_secs(30)], grace: Duration::from_secs(3) }
    }
}

#[derive(Default)]
pub struct Supervisor {
    jobs: Arc<Mutex<BTreeMap<String, Arc<Job>>>>,
    schedule: Schedule,
    activities: Arc<AtomicUsize>,
}

/// A host download belongs to the same stop-before-data-change barrier.
pub struct Activity(Arc<AtomicUsize>);
impl Drop for Activity { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::AcqRel); } }

impl Supervisor {
    pub fn new() -> Self { Self::default() }

    /// Same state machine with shorter waits for headless process tests.
    pub fn with_schedule(schedule: Schedule) -> Self { Self { schedule, jobs: Arc::new(Mutex::new(BTreeMap::new())), activities: Arc::new(AtomicUsize::new(0)) } }

    pub fn status(&self, name: &str) -> Status {
        self.jobs.lock().unwrap().get(name).map(|j| j.status.lock().unwrap().clone()).unwrap_or_default()
    }

    /// The addresses of programs still running; grants disappear as soon
    /// as stop is requested, before waiting for the process group.
    pub fn listening(&self) -> Vec<SocketAddr> {
        self.jobs.lock().unwrap().values().filter(|j| !j.stop.load(Ordering::Acquire) && j.status.lock().unwrap().state == State::Running).filter_map(|j| j.listen).collect()
    }

    pub fn stop(&self, name: &str) {
        if let Some(j) = self.jobs.lock().unwrap().get(name) { j.stop.store(true, Ordering::Release); }
    }

    pub fn stop_all(&self) {
        for j in self.jobs.lock().unwrap().values() { j.stop.store(true, Ordering::Release); }
    }

    pub fn settled_name(&self, name: &str) -> bool {
        self.jobs.lock().unwrap().get(name).is_none_or(|j| j.done.load(Ordering::Acquire))
    }

    pub fn settled(&self) -> bool {
        self.activities.load(Ordering::Acquire) == 0 && self.jobs.lock().unwrap().values().all(|j| j.done.load(Ordering::Acquire))
    }

    pub fn track_activity(&self) -> Activity {
        self.activities.fetch_add(1, Ordering::AcqRel);
        Activity(self.activities.clone())
    }

    /// Start once or supervised. The caller has checked the current
    /// grant, resolved the command and received the user's approval.
    /// Return false for an identical supervised command already running.
    #[allow(clippy::too_many_arguments)]
    pub fn launch(&self, name: String, task: Option<u32>, command: Prepared, listen: Option<SocketAddr>, timeout: Duration, login_path: String, secrets: Arc<dyn Secrets>, sink: Sink) -> Result<bool, String> {
        let supervised = task.is_none();
        if supervised && !super::valid_name(&name) { return Err("A program name needs 1 to 64 letters, digits, dots, dashes or underscores.".into()); }
        if listen.is_some_and(|a| !a.ip().is_loopback()) { return Err("A program may listen only on a loopback address.".into()); }
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(old) = jobs.get(&name).filter(|j| !j.done.load(Ordering::Acquire)) {
            if old.supervised && old.command == command && old.listen == listen && !old.stop.load(Ordering::Acquire) { return Ok(false); }
            return Err("A program with that name is still running or stopping. Stop it first.".into());
        }
        jobs.retain(|n, j| n == &name || !j.done.load(Ordering::Acquire));
        if jobs.values().filter(|j| j.supervised == supervised && !j.done.load(Ordering::Acquire)).count() >= MAX_PROGRAMS { return Err("At most four programs of this kind may run at once.".into()); }
        let job = Arc::new(Job { stop: AtomicBool::new(false), done: AtomicBool::new(false), status: Mutex::new(Status { state: State::Starting, ..Default::default() }), command, listen, supervised, schedule: self.schedule });
        jobs.insert(name.clone(), job.clone());
        drop(jobs);
        let timeout = timeout.clamp(Duration::from_millis(1), Duration::from_secs(600));
        let worker_job = job.clone();
        let worker_name = name.clone();
        if let Err(e) = std::thread::Builder::new().name("extension-program".into()).spawn(move || {
            run(&worker_name, task, &worker_job, timeout, &login_path, secrets.as_ref(), &sink);
            worker_job.done.store(true, Ordering::Release);
        }) {
            job.done.store(true, Ordering::Release);
            self.jobs.lock().unwrap().remove(&name);
            return Err(format!("Can't start the program worker: {e}"));
        }
        Ok(true)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) { self.stop_all(); }
}

fn changed(name: &str, job: &Job, status: Status, sink: &Sink) {
    *job.status.lock().unwrap() = status.clone();
    sink(Event::Changed { name: name.to_string(), status });
}

fn cut(mut text: String, limit: usize) -> String {
    if text.len() > limit {
        let mut end = limit;
        while !text.is_char_boundary(end) { end -= 1; }
        text.truncate(end);
    }
    text
}

fn redact(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        if !secret.is_empty() { out = out.replace(secret, "[secret]"); }
        for part in secret.lines().filter(|p| !p.is_empty()) { out = out.replace(part, "[secret]"); }
    }
    out
}

/// Drain continuously, including past the returned-output cap, so a noisy
/// child cannot block waiting for its pipe. A huge line is omitted from
/// Log rather than leaking part of a secret across a truncation boundary.
fn output(mut source: super::super::process::Output, name: String, stderr: bool, secrets: Vec<String>, private_output: bool, sink: Sink) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut line = Vec::new();
        let mut long = false;
        let mut buf = [0u8; 4096];
        while let Ok(n) = source.read(&mut buf) {
            if n == 0 { break; }
            let room = OUTPUT_BYTES.saturating_sub(kept.len());
            kept.extend_from_slice(&buf[..n.min(room)]);
            for b in &buf[..n] {
                if *b == b'\n' {
                    let text = if long { "[output line too long]".into() } else { cut(redact(&String::from_utf8_lossy(&line), &secrets), 4096) };
                    if !private_output { sink(Event::Log { name: name.clone(), text, stderr }); }
                    line.clear(); long = false;
                } else if line.len() < OUTPUT_BYTES { line.push(*b); } else { long = true; }
            }
        }
        if !line.is_empty() || long {
            let text = if long { "[output line too long]".into() } else { cut(redact(&String::from_utf8_lossy(&line), &secrets), 4096) };
            if !private_output { sink(Event::Log { name, text, stderr }); }
        }
        // If the cap split a secret, omit the partial last line.
        if kept.len() == OUTPUT_BYTES {
            kept.truncate(kept.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1));
        }
        let _ = tx.send(cut(redact(&String::from_utf8_lossy(&kept), &secrets), OUTPUT_BYTES));
    });
    rx
}

fn pause(stop: &AtomicBool, duration: Duration) -> bool {
    let end = Instant::now() + duration;
    while !stop.load(Ordering::Acquire) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20).min(end.saturating_duration_since(Instant::now())));
    }
    !stop.load(Ordering::Acquire)
}

// A task always finishes, including missing secrets, pre-spawn cancellation
// and native spawn errors. Otherwise its shared host slot would never free.
struct Completion { task: Option<u32>, sink: Sink, private_output: bool, error: String }
impl Drop for Completion {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() { (self.sink)(Event::Finished { task, exit: None, stdout: String::new(), stderr: std::mem::take(&mut self.error), private_output: self.private_output }); }
    }
}

fn run(name: &str, task: Option<u32>, job: &Job, timeout: Duration, login_path: &str, secrets: &dyn Secrets, sink: &Sink) {
    let mut completion = Completion { task, sink: sink.clone(), private_output: job.command.private_output, error: "The program stopped before it could finish.".into() };
    let fail = |why: String| changed(name, job, Status { state: State::Failed, why: Some(why), ..Default::default() }, sink);
    let mut attempts = 0;
    loop {
        if job.stop.load(Ordering::Acquire) { changed(name, job, Status::default(), sink); return; }
        let mut env = super::super::service::minimal_env(std::env::vars(), Some(login_path));
        let mut hidden = Vec::new();
        for (key, value) in &job.command.env {
            let value = match value {
                EnvValue::Text(value) => value.clone(),
                EnvValue::Secret(key) => match secrets.get(key) {
                    Some(value) if !value.is_empty() => { hidden.push(value.clone()); value },
                    _ => { completion.error = format!("Secret “{key}” is not saved. Nothing was run."); fail(completion.error.clone()); return; }
                },
            };
            env.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
            env.push((key.clone(), value));
        }
        if job.stop.load(Ordering::Acquire) { changed(name, job, Status::default(), sink); return; }
        if job.listen.is_some_and(super::super::service::taken) {
            changed(name, job, Status { state: State::Running, why: Some("Running elsewhere; Pitwall did not start it and will not stop it.".into()), ..Default::default() }, sink);
            while pause(&job.stop, Duration::from_millis(100)) {}
            changed(name, job, Status::default(), sink); return;
        }
        if job.stop.load(Ordering::Acquire) { changed(name, job, Status::default(), sink); return; }
        changed(name, job, Status { state: State::Starting, ..Default::default() }, sink);
        let (mut process, stdout, stderr) = match super::super::process::start_service(&job.command.program, &job.command.args, &job.command.cwd, &env) {
            Ok(p) => p,
            Err(e) => { completion.error = format!("Couldn't start its program: {e}"); fail(completion.error.clone()); return; }
        };
        let out = output(stdout, name.into(), false, hidden.clone(), job.command.private_output, sink.clone());
        let err = output(stderr, name.into(), true, hidden, job.command.private_output, sink.clone());
        changed(name, job, Status { state: State::Running, pid: Some(process.id()), ..Default::default() }, sink);
        let started = Instant::now();
        let mut timed_out = false;
        let exit = loop {
            if let Some(exit) = process.exited() { break exit; }
            if job.stop.load(Ordering::Acquire) || (task.is_some() && started.elapsed() >= timeout) {
                timed_out = !job.stop.load(Ordering::Acquire);
                process.terminate();
                let end = Instant::now() + job.schedule.grace;
                while process.exited().is_none() && Instant::now() < end { std::thread::sleep(Duration::from_millis(20)); }
                process.stop();
                break process.exited().flatten();
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        // Reap or stop descendants retaining a pipe after the leader exits.
        process.stop();
        let stdout = out.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
        let stderr = err.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
        if let Some(task) = task {
            let stopped = job.stop.load(Ordering::Acquire);
            changed(name, job, Status { state: if stopped { State::Stopped } else if timed_out { State::Failed } else { State::Exited }, pid: None, exit, why: timed_out.then(|| "It took longer than its time limit and was stopped.".into()) }, sink);
            completion.task = None;
            sink(Event::Finished { task, exit, stdout, stderr, private_output: job.command.private_output }); return;
        }
        if job.stop.load(Ordering::Acquire) { changed(name, job, Status::default(), sink); return; }
        if started.elapsed() >= Duration::from_secs(600) { attempts = 0; }
        let Some(delay) = job.schedule.backoff.get(attempts).copied() else {
            changed(name, job, Status { state: State::Failed, exit, why: Some("It stopped four times; restart it from Programs.".into()), ..Default::default() }, sink); return;
        };
        attempts += 1;
        changed(name, job, Status { state: State::Starting, exit, why: Some(format!("It stopped; trying again in {} s.", delay.as_secs())), ..Default::default() }, sink);
        if !pause(&job.stop, delay) { changed(name, job, Status::default(), sink); return; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Saved;
    impl Secrets for Saved {
        fn get(&self, key: &str) -> Option<String> { (key == "token").then(|| "fixture-token-123".into()) }
    }

    // An ordinary, portable child program. Test subprocesses run this
    // one test with a clean environment, never a user's shell or helper.
    #[test]
    fn program_fixture() {
        let Ok(mode) = std::env::var("PROGRAM_TEST_MODE") else { return };
        println!("Inherited cargo: {}", std::env::var("CARGO_PKG_NAME").unwrap_or("none".into()));
        println!("Token: {}", std::env::var("PROGRAM_TOKEN").unwrap_or_default());
        eprintln!("Error token: {}", std::env::var("PROGRAM_TOKEN").unwrap_or_default());
        if mode == "private" { println!("https://login.example.com/once?code=fixture-link-credential"); }
        if mode == "wait" { std::thread::sleep(Duration::from_secs(10)); }
    }

    fn command(mode: &str, root: &std::path::Path) -> Prepared {
        Prepared { program: std::env::current_exe().unwrap(), args: vec!["--exact".into(), "extensions::programs::supervisor::tests::program_fixture".into(), "--nocapture".into()], env: vec![("PROGRAM_TEST_MODE".into(), EnvValue::Text(mode.into())), ("PROGRAM_TOKEN".into(), EnvValue::Secret("token".into()))], cwd: root.into(), private_output: false }
    }

    fn sink() -> (Sink, std::sync::mpsc::Receiver<Event>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Arc::new(move |e| { let _ = tx.send(e); }), rx)
    }

    fn wait_settled(supervisor: &Supervisor, name: &str) {
        let end = Instant::now() + Duration::from_secs(5);
        while !supervisor.settled_name(name) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(supervisor.settled_name(name), "program worker did not settle");
    }

    #[test]
    fn run_has_a_clean_environment_and_secrets_never_reach_output() {
        let t = crate::testing::TempDir::new("program-once");
        let supervisor = Supervisor::new();
        let (sink, rx) = sink();
        supervisor.launch("task/1".into(), Some(1), command("exit", t.path()), None, Duration::from_secs(5), String::new(), Arc::new(Saved), sink).unwrap();
        loop {
            let event = rx.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(!format!("{event:?}").contains("fixture-token-123"));
            if let Event::Finished { exit, stdout, stderr, .. } = event {
                assert_eq!(exit, Some(0));
                assert!(stdout.contains("Inherited cargo: none"), "{stdout}");
                assert!(stdout.contains("Token: [secret]"), "{stdout}");
                assert!(stderr.contains("Error token: [secret]"));
                break;
            }
        }
    }

    #[test]
    fn pending_download_activity_keeps_the_update_barrier_closed() {
        let s = Supervisor::new();
        let download = s.track_activity();
        s.stop_all();
        assert!(!s.settled(), "cancelled downloads must finish cleaning their staged files before backup/removal");
        drop(download);
        assert!(s.settled());
    }

    #[test]
    fn failed_run_delivers_completion_and_releases_its_task() {
        let root = crate::testing::TempDir::new("program-failure");
        let supervisor = Supervisor::new();
        let (sink, events) = sink();
        let mut cmd = command("once", root.path());
        cmd.program = root.path().join("not-installed");
        supervisor.launch("task/1".into(), Some(1), cmd, None, Duration::from_secs(1), String::new(), Arc::new(Saved), sink).unwrap();
        let event = loop { let e = events.recv_timeout(Duration::from_secs(3)).unwrap(); if matches!(e, Event::Finished { .. }) { break e; } };
        assert!(matches!(event, Event::Finished { task: 1, exit: None, ref stderr, .. } if stderr.contains("Couldn't start")));
    }

    #[test]
    fn timed_out_and_stopped_programs_end_and_restarts_are_bounded() {
        let t = crate::testing::TempDir::new("program-stop");
        let supervisor = Supervisor::with_schedule(Schedule { backoff: [Duration::from_millis(1); 3], grace: Duration::from_millis(50) });
        let (sink, rx) = sink();
        supervisor.launch("task/1".into(), Some(1), command("wait", t.path()), None, Duration::from_millis(50), String::new(), Arc::new(Saved), sink.clone()).unwrap();
        while !matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Event::Finished { .. }) {}
        assert_eq!(supervisor.status("task/1").state, State::Failed);
        supervisor.launch("server".into(), None, command("exit", t.path()), None, Duration::ZERO, String::new(), Arc::new(Saved), sink.clone()).unwrap();
        let mut starts = 0;
        loop {
            if let Event::Changed { name, status } = rx.recv_timeout(Duration::from_secs(5)).unwrap() {
                if name != "server" { continue; }
                if status.state == State::Running { starts += 1; }
                if status.state == State::Failed { break; }
            }
        }
        assert_eq!(starts, 4);
        // Failed is published by the worker before it returns and releases
        // the name. Wait for that barrier before requesting its replacement.
        wait_settled(&supervisor, "server");
        supervisor.launch("server".into(), None, command("wait", t.path()), None, Duration::ZERO, String::new(), Arc::new(Saved), sink).unwrap();
        while !matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Event::Changed { status: Status { state: State::Running, .. }, .. }) {}
        supervisor.stop_all();
        while !matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Event::Changed { status: Status { state: State::Stopped, .. }, .. }) {}
        assert!(supervisor.listening().is_empty());
    }

    #[test]
    fn a_terminal_status_does_not_release_the_program_name_until_the_worker_returns() {
        let t = crate::testing::TempDir::new("program-settlement");
        let supervisor = Supervisor::new();
        let (failed, observed) = std::sync::mpsc::channel();
        let (release, resume) = std::sync::mpsc::channel();
        let resume = Mutex::new(resume);
        let sink: Sink = Arc::new(move |event| {
            if matches!(event, Event::Changed { status: Status { state: State::Failed, .. }, .. }) {
                failed.send(()).unwrap();
                resume.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
            }
        });
        let mut missing = command("exit", t.path());
        missing.program = t.path().join("not-installed");
        supervisor.launch("server".into(), None, missing, None, Duration::ZERO, String::new(), Arc::new(Saved), sink).unwrap();
        observed.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(supervisor.status("server").state, State::Failed);
        assert!(!supervisor.settled_name("server"), "status publication precedes worker completion");
        let (sink, _) = self::sink();
        let error = supervisor.launch("server".into(), None, command("exit", t.path()), None, Duration::ZERO, String::new(), Arc::new(Saved), sink.clone()).unwrap_err();
        assert!(error.contains("still running or stopping"), "{error}");

        release.send(()).unwrap();
        wait_settled(&supervisor, "server");
        assert!(supervisor.launch("server".into(), Some(2), command("exit", t.path()), None, Duration::from_secs(5), String::new(), Arc::new(Saved), sink).unwrap());
        wait_settled(&supervisor, "server");
    }

    #[test]
    fn a_program_running_elsewhere_is_not_started_or_stopped() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let t = crate::testing::TempDir::new("program-elsewhere");
        let supervisor = Supervisor::new();
        let (sink, rx) = sink();
        supervisor.launch("server".into(), None, command("wait", t.path()), Some(addr), Duration::ZERO, String::new(), Arc::new(Saved), sink).unwrap();
        let Event::Changed { status, .. } = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!("no status") };
        assert_eq!(status.state, State::Running);
        assert_eq!(status.pid, None);
        assert_eq!(supervisor.listening(), [addr]);
        supervisor.stop_all();
        assert!(supervisor.listening().is_empty(), "reach ends immediately");
        while !matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Event::Changed { status: Status { state: State::Stopped, .. }, .. }) {}
        assert!(std::net::TcpStream::connect(addr).is_ok(), "an external server is left alone");
    }

    #[test]
    fn private_output_is_delivered_once_without_logs_or_debug_disclosure() {
        let t = crate::testing::TempDir::new("program-private");
        let supervisor = Supervisor::new();
        let (sink, rx) = sink();
        let mut cmd = command("private", t.path());
        cmd.private_output = true;
        supervisor.launch("task/1".into(), Some(1), cmd, None, Duration::from_secs(5), String::new(), Arc::new(Saved), sink).unwrap();
        let mut count = 0;
        loop {
            let event = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(!format!("{event:?}").contains("fixture-link-credential"));
            assert!(!matches!(event, Event::Log { .. }), "private output has no Log events");
            if let Event::Finished { stdout, private_output, .. } = event {
                assert!(private_output);
                assert!(stdout.contains("fixture-link-credential"), "the component receives it transiently");
                count += 1; break;
            }
        }
        assert_eq!(count, 1);
        assert!(!format!("{:?}", supervisor.status("task/1")).contains("fixture-link-credential"));
    }
}
