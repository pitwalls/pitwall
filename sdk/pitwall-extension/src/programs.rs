//! Native programs the user explicitly allows (the `programs`
//! permission). Every exact command asks Run / Always / Deny; a tile
//! never receives PATH or a secret's value. Completion arrives through
//! [`Event::ProgramFinished`](crate::Event::ProgramFinished).

use std::time::Duration;

use crate::bindings::pitwall::tile::programs as wit;
use crate::HostError;

/// A command and its arguments, without a shell. `{data}` names this
/// extension's data folder; `{setting:KEY}` fills a plain setting.
#[derive(Debug, Clone)]
pub struct Command {
    program: String,
    args: Vec<String>,
    env: Vec<(String, Value)>,
    cwd: Option<String>,
    private_output: bool,
}

#[derive(Debug, Clone)]
enum Value { Text(String), Secret(String) }

impl Command {
    pub fn new(program: impl Into<String>) -> Self {
        Self { program: program.into(), args: vec![], env: vec![], cwd: None, private_output: false }
    }
    pub fn arg(mut self, value: impl Into<String>) -> Self { self.args.push(value.into()); self }
    pub fn args<I, S>(mut self, values: I) -> Self where I: IntoIterator<Item = S>, S: Into<String> { self.args.extend(values.into_iter().map(Into::into)); self }
    pub fn env(mut self, name: impl Into<String>, value: impl Into<String>) -> Self { self.env.push((name.into(), Value::Text(value.into()))); self }
    /// A secret setting's key, resolved by the host only after approval.
    pub fn env_secret(mut self, name: impl Into<String>, key: impl Into<String>) -> Self { self.env.push((name.into(), Value::Secret(key.into()))); self }
    /// A folder relative to `{data}`; it must already exist and stay in it.
    pub fn cwd(mut self, path: impl Into<String>) -> Self { self.cwd = Some(path.into()); self }

    /// Keep native output transient: returned once to the component, never
    /// logged or included in Debug. Use for one-time links or credentials.
    pub fn private_output(mut self) -> Self { self.private_output = true; self }

    fn wit(&self) -> wit::Command {
        wit::Command { program: self.program.clone(), args: self.args.clone(), cwd: self.cwd.clone(), private_output: self.private_output, env: self.env.iter().map(|(name, value)| wit::EnvVar { name: name.clone(), value: match value { Value::Text(t) => wit::EnvValue::Text(t.clone()), Value::Secret(k) => wit::EnvValue::Secret(k.clone()) } }).collect() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State { Asking, Starting, Running, Exited, Failed, Stopped, Denied }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    pub pid: Option<u32>,
    pub exit: Option<i32>,
    pub why: Option<String>,
}

impl From<wit::Info> for Status {
    fn from(s: wit::Info) -> Self {
        Self { state: match s.state { wit::State::Asking => State::Asking, wit::State::Starting => State::Starting, wit::State::Running => State::Running, wit::State::Exited => State::Exited, wit::State::Failed => State::Failed, wit::State::Stopped => State::Stopped, wit::State::Denied => State::Denied }, pid: s.pid, exit: s.exit, why: s.why }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed { pub name: String, pub status: Status }
impl From<wit::Changed> for Changed {
    fn from(c: wit::Changed) -> Self { Self { name: c.name, status: c.status.into() } }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Finished { pub task: u32, pub exit: Option<i32>, pub stdout: String, pub stderr: String, pub private_output: bool }
impl std::fmt::Debug for Finished {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Finished").field("task", &self.task).field("exit", &self.exit).field("stdout", if self.private_output { &"[private]" } else { &self.stdout }).field("stderr", if self.private_output { &"[private]" } else { &self.stderr }).finish()
    }
}
impl From<wit::Finished> for Finished {
    fn from(f: wit::Finished) -> Self { Self { task: f.task, exit: f.exit, stdout: f.stdout, stderr: f.stderr, private_output: f.private_output } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded { pub task: u32, pub outcome: Result<String, String> }
impl From<wit::Downloaded> for Downloaded {
    fn from(d: wit::Downloaded) -> Self { Self { task: d.task, outcome: d.outcome } }
}

/// Host-owned local HTTPS preparation. No private key or arbitrary CA path is
/// accepted or returned. Requires the host released with this additive API.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum LocalHttpsPhase {Unset,Preparing,Approval,Trust,Ready,Unsupported,Denied,Failed}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct LocalHttpsInfo {pub phase:LocalHttpsPhase,pub origin:Option<String>,pub listen:Option<String>,pub ca_fingerprint:Option<String>,pub message:Option<String>}
impl From<wit::LocalHttpsInfo> for LocalHttpsInfo {
    fn from(i:wit::LocalHttpsInfo)->Self{Self{phase:match i.phase{wit::LocalHttpsPhase::Unset=>LocalHttpsPhase::Unset,wit::LocalHttpsPhase::Preparing=>LocalHttpsPhase::Preparing,wit::LocalHttpsPhase::Approval=>LocalHttpsPhase::Approval,wit::LocalHttpsPhase::Trust=>LocalHttpsPhase::Trust,wit::LocalHttpsPhase::Ready=>LocalHttpsPhase::Ready,wit::LocalHttpsPhase::Unsupported=>LocalHttpsPhase::Unsupported,wit::LocalHttpsPhase::Denied=>LocalHttpsPhase::Denied,wit::LocalHttpsPhase::Failed=>LocalHttpsPhase::Failed},origin:i.origin,listen:i.listen,ca_fingerprint:i.ca_fingerprint,message:i.message}}
}
pub fn prepare_local_https(name:&str,port:u16,origin_setting:&str,listen_setting:&str)->Result<(),HostError>{wit::prepare_local_https(name,port,origin_setting,listen_setting).map_err(HostError::from)}
pub fn local_https_status(name:&str)->Result<LocalHttpsInfo,HostError>{wit::local_https_status(name).map(Into::into).map_err(HostError::from)}
/// The existing Event shape is preserved for signed 0.1-world components. This
/// reserved marker is not an operating-system process or a supervision status.
pub fn is_local_https_event(change:&Changed,name:&str)->bool{change.name==format!("/local-https/{name}")}

/// Native host target, such as `macos-aarch64` or `windows-x86_64`.
/// Use it to select a hash-pinned runtime without running detection commands.
/// Requires Programs permission and a host with this additive API.
pub fn platform() -> Result<String, HostError> { wit::platform().map_err(Into::into) }

/// Run once, up to ten minutes. At most four one-shot runs/downloads
/// wait or run at once; output is redacted and bounded to 1 MiB a stream.
pub fn run(command: &Command, timeout: Duration) -> Result<u32, HostError> {
    wit::run(&command.wit(), timeout.as_millis().clamp(1, 600_000) as u32).map_err(Into::into)
}

/// Keep a named process group running. Its listen address must be
/// loopback; HTTP access to it ends when the program stops.
pub fn start(name: &str, command: &Command, listen: Option<&str>) -> Result<(), HostError> {
    wit::start(name, &command.wit(), listen).map_err(Into::into)
}

pub fn stop(name: &str) { wit::stop(name); }
pub fn status(name: &str) -> Status { wit::status(name).into() }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unpack { None, Zip, TarGz, Gzip }

/// Download a pinned file, optionally unpacking, to a new relative
/// destination under `{data}`. No shell, archive links or paths out.
pub fn download(url: &str, sha256: &str, to: &str, unpack: Unpack) -> Result<u32, HostError> {
    let unpack = match unpack { Unpack::None => wit::Unpack::None, Unpack::Zip => wit::Unpack::Zip, Unpack::TarGz => wit::Unpack::TarGz, Unpack::Gzip => wit::Unpack::Gzip };
    wit::download(url, sha256, to, unpack).map_err(Into::into)
}

/// Prepare a private gzip executable, reusing it only when its installed bytes
/// match `unpacked_sha256`. Hashing, downloading and unpacking happen off the UI
/// thread; completion is `DownloadFinished`. Requires Pitwall 0.9.3 or later.
pub fn ensure_download(url: &str, sha256: &str, unpacked_sha256: &str, to: &str) -> Result<u32, HostError> {
    wit::ensure_download(url, sha256, unpacked_sha256, to).map_err(Into::into)
}
