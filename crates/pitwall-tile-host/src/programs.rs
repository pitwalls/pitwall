//! Program requests leave the Wasm worker without blocking it. The app
//! resolves PATH, asks for the exact command and supervises its group;
//! tests answer the same requests with their fake program table.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use pitwall_core::extensions::permissions::PROGRAMS;
use pitwall_core::extensions::programs::{self as core, supervisor};

use crate::bindings::pitwall::tile::programs as wit;
use crate::host::{HostState, Pending};
use crate::ui::{Event, HostError};
use crate::{LogLevel, UiRequest};

pub use core::Request;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Event(supervisor::Event),
    Listening(Vec<std::net::SocketAddr>),
    Downloaded { task: u32, outcome: Result<String, String> },
    LocalHttps {name:String,info:pitwall_core::extensions::local_https::Info},
    LocalHttpsAuthorities(Vec<pitwall_core::extensions::local_https::Authority>),
}

#[derive(Default)]
pub(crate) struct Programs {
    pub permission: Option<core::Permission>,
    pub data: PathBuf,
    pub statuses: BTreeMap<String, supervisor::Status>,
    pub tasks: BTreeSet<u32>,
    pub next: u32,
    pub local_https:BTreeMap<String,pitwall_core::extensions::local_https::Info>,
}

fn command(cmd: wit::Command) -> core::Command {
    core::Command { program: cmd.program, args: cmd.args, env: cmd.env.into_iter().map(|e| (e.name, match e.value { wit::EnvValue::Text(t) => core::EnvValue::Text(t), wit::EnvValue::Secret(k) => core::EnvValue::Secret(k) })).collect(), cwd: cmd.cwd, private_output: cmd.private_output }
}

pub fn status(s: supervisor::Status) -> wit::Info {
    use supervisor::State as S;
    wit::Info { state: match s.state { S::Asking => wit::State::Asking, S::Starting => wit::State::Starting, S::Running => wit::State::Running, S::Exited => wit::State::Exited, S::Failed => wit::State::Failed, S::Stopped => wit::State::Stopped, S::Denied => wit::State::Denied }, pid: s.pid, exit: s.exit, why: s.why }
}

impl HostState {
    fn program_grant(&mut self) -> Result<(), HostError> {
        if !self.grants.has(PROGRAMS) || self.programs.permission.is_none() {
            self.host_log(LogLevel::Info, "programs: refused because its permission is not granted".into());
            return Err(HostError::Denied);
        }
        if !self.count_call() { return Err(HostError::Busy); }
        Ok(())
    }

    fn program_check(&mut self, cmd: &core::Command) -> Result<(), HostError> {
        self.program_grant()?;
        let p = self.programs.permission.as_ref().unwrap();
        match p.permits(cmd, &self.programs.data, &self.setting_defs, &self.settings).map_err(HostError::Invalid)? {
            true => Ok(()),
            false => { self.host_log(LogLevel::Warn, "programs: the requested command is outside its declared patterns; nothing was run".into()); Err(HostError::Denied) }
        }
    }

    fn program_task(&mut self) -> Result<u32, HostError> {
        if self.programs.tasks.len() >= core::MAX_PROGRAMS { return Err(HostError::Busy); }
        self.programs.next = self.programs.next.wrapping_add(1).max(1);
        let task = self.programs.next;
        self.programs.tasks.insert(task);
        Ok(task)
    }

    /// A late reply cannot resurrect grants or leak a completed request
    /// to a component after `programs` was revoked.
    pub(crate) fn program_reply(&mut self, reply: Reply) -> Option<Event> {
        if !self.grants.has(PROGRAMS) { return None; }
        match reply {
            Reply::LocalHttpsAuthorities(authorities)=>{
                let grants=self.grants.clone().with_local_https(authorities);let dropped=self.set_grants(grants);
                for(id,host)in dropped{let _=self.done.send(crate::worker::Msg::Fetched(crate::net::Fetched{id,outcome:Err(crate::net::FetchError::Denied(host))}));}None
            }
            Reply::LocalHttps{name,info}=>{
                if !self.programs.local_https.contains_key(&name){return None;}
                use pitwall_core::extensions::local_https::Phase;
                let state=match info.phase{Phase::Unset=>supervisor::State::Stopped,Phase::Preparing=>supervisor::State::Starting,Phase::Approval|Phase::Trust=>supervisor::State::Asking,Phase::Ready=>supervisor::State::Exited,Phase::Unsupported|Phase::Failed=>supervisor::State::Failed,Phase::Denied=>supervisor::State::Denied};
                let why=info.message.clone();self.programs.local_https.insert(name.clone(),info);
                Some(Event::ProgramChanged(wit::Changed{name:pitwall_core::extensions::local_https::event_name(&name),status:status(supervisor::Status{state,why,..Default::default()})}))
            }
            Reply::Listening(addresses) => {
                let grants = self.grants.clone().with_program_servers(addresses);
                let dropped = self.set_grants(grants);
                for (id, host) in dropped {
                    let _ = self.done.send(crate::worker::Msg::Fetched(crate::net::Fetched { id, outcome: Err(crate::net::FetchError::Denied(host)) }));
                }
                None
            }
            Reply::Event(supervisor::Event::Changed { name, status: s }) => {
                if !name.starts_with("task/") {
                    if self.programs.statuses.len() >= 128 && !self.programs.statuses.get(&name).is_some_and(|s| matches!(s.state, supervisor::State::Asking | supervisor::State::Starting | supervisor::State::Running)) {
                        if let Some(old) = self.programs.statuses.iter().find(|(_, s)| !matches!(s.state, supervisor::State::Asking | supervisor::State::Starting | supervisor::State::Running)).map(|(n, _)| n.clone()) { self.programs.statuses.remove(&old); }
                    }
                    self.programs.statuses.insert(name.clone(), s.clone());
                }
                Some(Event::ProgramChanged(wit::Changed { name, status: status(s) }))
            }
            Reply::Event(supervisor::Event::Finished { task, exit, stdout, stderr, private_output }) => {
                if !self.programs.tasks.remove(&task) { return None; }
                Some(Event::ProgramFinished(wit::Finished { task, exit, stdout, stderr, private_output }))
            }
            Reply::Event(supervisor::Event::Log { name, text, stderr }) => {
                self.host_log(if stderr { LogLevel::Warn } else { LogLevel::Info }, format!("{name}: {text}")); None
            }
            Reply::Downloaded { task, outcome } => {
                if !self.programs.tasks.remove(&task) { return None; }
                Some(Event::DownloadFinished(wit::Downloaded { task, outcome }))
            }
        }
    }
}

impl wit::Host for HostState {
    fn platform(&mut self) -> Result<String, HostError> {
        self.program_grant()?;
        Ok(format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH))
    }

    fn ensure_download(&mut self, url: String, sha256: String, unpacked_sha256: String, to: String) -> Result<u32, HostError> {
        self.program_grant()?;
        if [&sha256, &unpacked_sha256].iter().any(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit())) { return Err(HostError::Invalid("A runtime needs both pinned SHA-256 hashes.".into())); }
        if !pitwall_core::extensions::downloads::permits(&self.programs.permission.as_ref().unwrap().downloads, &url) { return Err(HostError::Denied); }
        let task = self.program_task()?;
        self.pending.push(Pending::Ui(UiRequest::Program(Request::Download { task, url, sha256, to, unpack: "gzip".into(), unpacked_sha256: Some(unpacked_sha256) })));
        Ok(task)
    }

    fn prepare_local_https(&mut self,name:String,port:u16,origin_setting:String,listen_setting:String)->Result<(),HostError>{
        self.program_grant()?;
        let plan=pitwall_core::extensions::local_https::Plan::checked_parts(self.programs.permission.as_ref(),&self.setting_defs,&self.net_setting_hosts,&name,port,&origin_setting,&listen_setting).map_err(HostError::Invalid)?;
        use pitwall_core::extensions::local_https::{Info,Phase};
        if self.programs.local_https.values().filter(|i|matches!(i.phase,Phase::Preparing|Phase::Approval|Phase::Trust)).count()>=core::MAX_PROGRAMS || self.programs.local_https.get(&name).is_some_and(|i|matches!(i.phase,Phase::Preparing|Phase::Approval|Phase::Trust)){return Err(HostError::Busy);}
        if self.programs.local_https.len()>=128 && !self.programs.local_https.contains_key(&name){return Err(HostError::Busy);}
        self.programs.local_https.insert(name,Info{phase:Phase::Preparing,..Default::default()});
        self.pending.push(Pending::Ui(UiRequest::PrepareLocalHttps(plan)));Ok(())
    }
    fn local_https_status(&mut self,name:String)->Result<wit::LocalHttpsInfo,HostError>{
        self.program_grant()?;if !core::valid_name(&name){return Err(HostError::Invalid("Invalid local HTTPS program name.".into()));}
        let info=self.programs.local_https.get(&name).cloned().unwrap_or_default();use pitwall_core::extensions::local_https::Phase;
        Ok(wit::LocalHttpsInfo{phase:match info.phase{Phase::Unset=>wit::LocalHttpsPhase::Unset,Phase::Preparing=>wit::LocalHttpsPhase::Preparing,Phase::Approval=>wit::LocalHttpsPhase::Approval,Phase::Trust=>wit::LocalHttpsPhase::Trust,Phase::Ready=>wit::LocalHttpsPhase::Ready,Phase::Unsupported=>wit::LocalHttpsPhase::Unsupported,Phase::Denied=>wit::LocalHttpsPhase::Denied,Phase::Failed=>wit::LocalHttpsPhase::Failed},origin:info.origin,listen:info.listen,ca_fingerprint:info.ca_fingerprint,message:info.message})
    }

    fn run(&mut self, cmd: wit::Command, timeout_ms: u32) -> Result<u32, HostError> {
        let command = command(cmd);
        self.program_check(&command)?;
        let task = self.program_task()?;
        self.pending.push(Pending::Ui(UiRequest::Program(Request::Run { task, command, timeout_ms: timeout_ms.clamp(1, 600_000) })));
        Ok(task)
    }

    fn start(&mut self, name: String, cmd: wit::Command, listen: Option<String>) -> Result<(), HostError> {
        let command = command(cmd);
        self.program_check(&command)?;
        if !core::valid_name(&name) { return Err(HostError::Invalid("A program name needs 1 to 64 letters, digits, dots, dashes or underscores.".into())); }
        if self.programs.statuses.iter().filter(|(_, s)| matches!(s.state, supervisor::State::Asking | supervisor::State::Starting | supervisor::State::Running)).count() >= core::MAX_PROGRAMS && !self.programs.statuses.get(&name).is_some_and(|s| matches!(s.state, supervisor::State::Asking | supervisor::State::Starting | supervisor::State::Running)) { return Err(HostError::Busy); }
        if let Some(addr) = &listen { pitwall_core::extensions::service::loopback(addr).map_err(HostError::Invalid)?; }
        self.programs.statuses.insert(name.clone(), supervisor::Status { state: supervisor::State::Asking, ..Default::default() });
        self.pending.push(Pending::Ui(UiRequest::Program(Request::Start { name, command, listen })));
        Ok(())
    }

    fn stop(&mut self, name: String) {
        if self.program_grant().is_ok() {
            if let Some(origin)=self.programs.local_https.get(&name).and_then(|i|i.origin.as_deref()){self.grants.revoke_local_https(Some(origin));}
            self.pending.push(Pending::Ui(UiRequest::Program(Request::Stop { name })));
        }
    }

    fn status(&mut self, name: String) -> wit::Info {
        if self.program_grant().is_err() { return status(supervisor::Status { state: supervisor::State::Denied, ..Default::default() }); }
        status(self.programs.statuses.get(&name).cloned().unwrap_or_default())
    }

    fn download(&mut self, url: String, sha256: String, to: String, unpack: wit::Unpack) -> Result<u32, HostError> {
        self.program_grant()?;
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(HostError::Invalid("A download needs a 64-digit SHA-256 hash.".into())); }
        if !pitwall_core::extensions::downloads::permits(&self.programs.permission.as_ref().unwrap().downloads, &url) { return Err(HostError::Denied); }
        let task = self.program_task()?;
        let unpack = match unpack { wit::Unpack::None => "none", wit::Unpack::Zip => "zip", wit::Unpack::TarGz => "tar.gz", wit::Unpack::Gzip => "gzip" }.to_string();
        self.pending.push(Pending::Ui(UiRequest::Program(Request::Download { task, url, sha256, to, unpack, unpacked_sha256: None })));
        Ok(task)
    }
}
