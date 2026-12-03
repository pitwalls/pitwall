//! Fake program table: the real pattern, resolution and approval rules,
//! redacted outputs and virtual restarts. No native program is spawned.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use pitwall_core::extensions::programs::{Prepared, Request, supervisor::{Event, State, Status}};
use pitwall_tile_host::programs::Reply;

use crate::{Approval, Session};

#[derive(Debug, Clone, Default)]
pub struct Output { pub exit: i32, pub stdout: String, pub stderr: String }

pub(crate) struct Running {
    pub command: Prepared,
    pub status: Status,
    pub listen: Option<std::net::SocketAddr>,
    crashes: usize,
    restart_at: Option<Duration>,
}

pub(crate) struct Fake {
    pub outputs: BTreeMap<String, Output>,
    pub commands: BTreeMap<(String, Vec<String>), VecDeque<Output>>,
    pub approval: Approval,
    pub https_approval: Approval,
    pub https_supported: bool,
    pub previous_connection_secrets: BTreeMap<String,String>,
    pub always: BTreeSet<String>,
    pub asked: Vec<Prepared>,
    pub ran: Vec<Prepared>,
    pub running: BTreeMap<String, Running>,
    pub now: Duration,
    pub downloads: BTreeMap<String, Vec<u8>>,
    pub verified_downloads: BTreeSet<(String, String, String, String)>,
    pub elsewhere: BTreeSet<std::net::SocketAddr>,
}

impl Default for Fake {
    fn default() -> Self { Self { outputs: BTreeMap::new(), commands: BTreeMap::new(), approval: Approval::Once, https_approval: Approval::Once, https_supported: true, previous_connection_secrets:BTreeMap::new(), always: BTreeSet::new(), asked: vec![], ran: vec![], running: BTreeMap::new(), now: Duration::ZERO, downloads: BTreeMap::new(), verified_downloads: BTreeSet::new(), elsewhere: BTreeSet::new() } }
}

impl Session {
    /// Answer future exact-program approvals (separate from agent tools).
    pub fn approve_programs(&mut self, answer: Approval) -> &mut Self { self.programs.approval = answer; self }
    /// Fixture-only native HTTPS approval; never changes OS/browser trust.
    pub fn approve_local_https(&mut self, answer:Approval)->&mut Self{self.programs.https_approval=answer;self}
    pub fn local_https_supported(&mut self, supported:bool)->&mut Self{self.programs.https_supported=supported;self}
    pub(crate) fn prepare_local_https(&mut self,plan:pitwall_core::extensions::local_https::Plan){
        use pitwall_core::extensions::local_https::{Info,Phase};
        let (phase,message)=if !self.programs.https_supported{(Phase::Unsupported,Some("This fixture browser trust backend is unsupported; choose an existing HTTPS server.".into()))}
            else if self.programs.https_approval==Approval::Deny{(Phase::Denied,Some("Local HTTPS setup was declined. Nothing was trusted.".into()))}
            else{(Phase::Ready,None)};
        if phase==Phase::Ready{
            // A separate native connection starts with no old secure references.
            // Retain those old fixture values outside the new active map.
            self.programs.previous_connection_secrets.extend(std::mem::take(&mut *self.secrets.0.lock().unwrap()));
            self.store.set_setting(&plan.origin_setting,Some(&plan.origin())).unwrap();self.store.set_setting(&plan.listen_setting,Some(&plan.listen())).unwrap();
            self.handle.set_grants(self.grants_now(&self.ext));self.handle.setting_changed(&plan.origin_setting);self.handle.setting_changed(&plan.listen_setting);
        }
        self.program_reply(Reply::LocalHttps{name:plan.program.clone(),info:Info{phase,origin:Some(plan.origin()),listen:Some(plan.listen()),ca_fingerprint:Some("fixture-only-public-ca-no-os-trust".into()),message}});
    }

    pub fn program_approvals(&self) -> &[Prepared] { &self.programs.asked }
    pub fn programs_run(&self) -> &[Prepared] { &self.programs.ran }
    pub fn revoke_program_always(&mut self) -> &mut Self { self.programs.always.clear(); self }

    pub fn program_status(&self, name: &str) -> Status { self.programs.running.get(name).map(|r| r.status.clone()).unwrap_or_default() }

    /// A supervised fake exited. The same 1/5/30-second sequence as the
    /// real supervisor is advanced by `Session::advance`, never real time.
    pub fn crash_program(&mut self, name: &str) -> &mut Self {
        let r = self.programs.running.get_mut(name).expect("a running fake program");
        if let Some(seconds) = [1, 5, 30].get(r.crashes) {
            r.crashes += 1;
            r.restart_at = Some(self.programs.now + Duration::from_secs(*seconds));
            r.status = Status { state: State::Starting, why: Some(format!("Trying again in {seconds} s.")), ..Default::default() };
        } else {
            r.status = Status { state: State::Failed, why: Some("It stopped four times.".into()), ..Default::default() };
            r.restart_at = None;
        }
        let status = r.status.clone();
        self.program_reply(Reply::Event(Event::Changed { name: name.into(), status }));
        self.program_reach();
        self.settle()
    }

    pub(crate) fn advance_programs(&mut self, time: Duration) {
        self.programs.now += time;
        let due: Vec<String> = self.programs.running.iter().filter(|(_, r)| r.restart_at.is_some_and(|at| at <= self.programs.now)).map(|(n, _)| n.clone()).collect();
        for name in due {
            let r = self.programs.running.get_mut(&name).unwrap();
            r.restart_at = None;
            r.status = Status { state: State::Running, pid: Some(42), ..Default::default() };
            self.programs.ran.push(r.command.clone());
            let status = r.status.clone();
            self.program_reply(Reply::Event(Event::Changed { name, status }));
        }
        self.program_reach();
    }

    fn program_reply(&mut self, reply: Reply) {
        assert!(self.handle.program_reply(reply));
        self.sent = true;
    }

    fn program_reach(&mut self) {
        let addresses = self.programs.running.values().filter(|r| r.status.state == State::Running).filter_map(|r| r.listen).collect();
        self.program_reply(Reply::Listening(addresses));
    }

    pub(crate) fn stop_programs(&mut self) {
        let names: Vec<String> = self.programs.running.keys().cloned().collect();
        for name in names {
            let r = self.programs.running.get_mut(&name).unwrap();
            r.status = Status::default(); r.restart_at = None;
        }
        self.program_reach();
    }

    pub(crate) fn program_request(&mut self, request: Request) {
        if !self.grants.iter().any(|g| g == "programs") { return; }
        if let Request::Stop { name } = request {
            if let Some(r) = self.programs.running.get_mut(&name) { r.status = Status::default(); r.restart_at = None; }
            self.program_reply(Reply::Event(Event::Changed { name, status: Status::default() }));
            self.program_reach(); return;
        }
        let data = self._data.path().join("extension-data").join(self.ext.id());
        std::fs::create_dir_all(&data).unwrap();
        if let Request::Download { task, url, sha256, to, unpack, unpacked_sha256 } = request {
            // A transport double for large native runtimes, matched by both
            // pinned hashes and destination. Actual verifier behavior is covered
            // by core download tests; no native file or command is executed.
            if unpack == "gzip" && unpacked_sha256.as_ref().is_some_and(|raw| self.programs.verified_downloads.contains(&(url.clone(), sha256.clone(), raw.clone(), to.clone()))) {
                self.program_reply(Reply::Downloaded { task, outcome: Ok(to) }); return;
            }
            let unpack = match unpack.as_str() { "zip" => pitwall_core::extensions::downloads::Unpack::Zip, "tar.gz" => pitwall_core::extensions::downloads::Unpack::TarGz, "gzip" => pitwall_core::extensions::downloads::Unpack::Gzip, _ => pitwall_core::extensions::downloads::Unpack::None };
            struct Table<'a>(&'a BTreeMap<String, Vec<u8>>);
            impl pitwall_core::extensions::downloads::Fetcher for Table<'_> {
                fn get(&self, url: &str, _: &[String], _: u64) -> Result<Vec<u8>, String> { self.0.get(url).cloned().ok_or("No fake download at this address.".into()) }
                fn still_allowed(&self) -> bool { true }
            }
            let allowed = self.ext.manifest().programs.as_ref().unwrap().downloads.clone();
            let outcome = pitwall_core::extensions::downloads::download(&data, &allowed, &pitwall_core::extensions::downloads::Request { url, sha256, to, unpack, unpacked_sha256 }, &Table(&self.programs.downloads)).map(|i| i.path);
            self.program_reply(Reply::Downloaded { task, outcome }); return;
        }
        let (name, command) = match &request { Request::Run { task, command, .. } => (format!("task/{task}"), command), Request::Start { name, command, .. } => (name.clone(), command), _ => unreachable!() };
        let bin = data.join("fake-bin");
        std::fs::create_dir_all(&bin).unwrap();
        for name in self.programs.outputs.keys().chain(self.programs.commands.keys().map(|(name, _)| name)).filter(|n| !n.contains(['/', '\\', '{'])) {
            for file in [name.clone(), format!("{name}.exe")] { std::fs::write(bin.join(file), b"fake program; never executed").unwrap(); }
        }
        // Explicit fake entries under {data} model an already prepared private
        // executable. Never create a test file outside the session's data root.
        for name in self.programs.outputs.keys().chain(self.programs.commands.keys().map(|(name, _)| name)) {
            if let Some(relative) = name.strip_prefix("{data}/") {
                if !relative.is_empty() && !relative.contains(['\\', ':']) && std::path::Path::new(relative).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
                    let path = data.join(relative);
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    if !path.exists() { std::fs::write(path, b"fake private executable; never executed").unwrap(); }
                }
            }
        }
        let prepared = self.ext.manifest().programs.as_ref().unwrap().prepare(command, &data, &self.ext.manifest().settings, &self.store.settings(), &bin.to_string_lossy());
        let prepared = match prepared {
            Ok(p) => p,
            Err(why) => { self.program_denied(&request, name, why); return; }
        };
        if !self.programs.always.contains(&request.approval_key(&prepared)) {
            self.programs.asked.push(prepared.clone());
            if self.programs.approval == Approval::Deny { self.program_denied(&request, name, "You denied the program.".into()); return; }
            if self.programs.approval == Approval::Always { self.programs.always.insert(request.approval_key(&prepared)); }
        }
        let raw = command.program.clone();
        let mut output = self.programs.commands.get_mut(&(raw.clone(), command.args.clone())).and_then(|steps| {
            if steps.len() > 1 { steps.pop_front() } else { steps.front().cloned() }
        }).or_else(|| self.programs.outputs.get(&raw).cloned()).unwrap_or_default();
        for (_, v) in &prepared.env {
            if let pitwall_core::extensions::programs::EnvValue::Secret(key) = v {
                let Some(secret) = self.secrets.0.lock().unwrap().get(key).cloned() else { self.program_denied(&request, name, format!("Secret {key} is not saved.")); return; };
                output.stdout = output.stdout.replace(&secret, "[secret]"); output.stderr = output.stderr.replace(&secret, "[secret]");
            }
        }
        self.programs.ran.push(prepared.clone());
        match request {
            Request::Run { task, .. } => self.program_reply(Reply::Event(Event::Finished { task, exit: Some(output.exit), stdout: output.stdout.chars().take(1024 * 1024).collect(), stderr: output.stderr.chars().take(1024 * 1024).collect(), private_output: prepared.private_output })),
            Request::Start { listen, .. } => {
                let listen = listen.map(|s| pitwall_core::extensions::service::loopback(&s).unwrap());
                let elsewhere = listen.is_some_and(|a| self.programs.elsewhere.contains(&a));
                let status = Status { state: State::Running, pid: (!elsewhere).then_some(42), why: elsewhere.then(|| "Running elsewhere".into()), ..Default::default() };
                self.programs.running.insert(name.clone(), Running { command: prepared, status: status.clone(), listen, crashes: 0, restart_at: None });
                self.program_reply(Reply::Event(Event::Changed { name, status })); self.program_reach();
            }
            _ => unreachable!(),
        }
    }

    fn program_denied(&mut self, request: &Request, name: String, why: String) {
        self.program_reply(Reply::Event(Event::Changed { name, status: Status { state: State::Denied, why: Some(why.clone()), ..Default::default() } }));
        if let Request::Run { task, .. } = request { self.program_reply(Reply::Event(Event::Finished { task: *task, exit: None, stdout: String::new(), stderr: why, private_output: false })); }
    }
}
