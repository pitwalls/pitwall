//! The UI side of native programs: exact-command approvals, persistent
//! Always lines, process groups and live lifecycle checks. The component
//! only receives redacted events; it never receives PATH or secret text.

#[cfg(test)]
mod shots;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::channel::mpsc::{unbounded, UnboundedSender};
use futures::StreamExt;
use gpui::{App, AppContext, Context, Entity, Global};
use pitwall_core::extensions::programs::{supervisor, Prepared, Request};
use pitwall_core::extensions::permissions::PROGRAMS;
use pitwall_proto::{Requester, RequesterKind, Risk};
use pitwall_tile_host::programs::Reply;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Always {
    pub key: String,
    pub line: String,
    pub folder: String,
    pub variables: Vec<String>,
    #[serde(default)]
    pub scope: String,
}

struct Managed {
    generation: u64,
    previous: Vec<Arc<supervisor::Supervisor>>,
    supervisor: Arc<supervisor::Supervisor>,
    cancelled: Arc<AtomicBool>,
    queued_logs: Arc<AtomicUsize>,
    downloads: Arc<std::sync::Mutex<()>>,
    download_cancellations: BTreeMap<u32, Arc<AtomicBool>>,
    requests: BTreeMap<String, Request>,
    prepared: BTreeMap<String, Prepared>,
    states: BTreeMap<String, supervisor::Status>,
    logs: BTreeMap<String, VecDeque<String>>,
    pending: BTreeSet<String>,
    cancelled_pending: BTreeSet<String>,
}

impl Managed {
    fn remember(&mut self, name: String, status: supervisor::Status) {
        if self.states.len() >= 128 && !self.states.contains_key(&name) {
            if let Some(old) = self.states.iter().find(|(_, s)| !matches!(s.state, supervisor::State::Asking | supervisor::State::Starting | supervisor::State::Running)).map(|(n, _)| n.clone()) {
                self.states.remove(&old); self.logs.remove(&old); self.requests.remove(&old); self.prepared.remove(&old);
            }
        }
        self.states.insert(name, status);
    }
}

type Message = (String, u64, Reply);

pub struct Programs {
    managed: HashMap<String, Managed>,
    held: BTreeSet<String>,
    sender: UnboundedSender<Message>,
}

struct Handle(Entity<Programs>);
impl Global for Handle {}

/// Headless tests can install the same in-process approval table the
/// production dialog uses, without opening a real window.
pub struct ApprovalSource(pub Arc<pitwall_daemon::Approvals>);
impl Global for ApprovalSource {}

pub fn model(cx: &mut App) -> Entity<Programs> {
    if let Some(h) = cx.try_global::<Handle>() { return h.0.clone(); }
    let (tx, mut rx) = unbounded();
    let e = cx.new(|_| Programs { managed: HashMap::new(), held: BTreeSet::new(), sender: tx });
    e.update(cx, |_, cx| {
        cx.spawn(async move |this, cx| {
            while let Some((id, generation, reply)) = rx.next().await {
                let _ = this.update(cx, |p, cx| p.reply(&id, generation, reply, cx));
            }
        }).detach();
    });
    cx.set_global(Handle(e.clone()));
    // Unix process groups are not automatically killed by app exit.
    // Keep the quit hook alive until the workers have stopped them.
    cx.on_app_quit(|cx| {
        let all = quit(cx);
        let done = cx.background_executor().spawn(async move { wait(&all); });
        done
    }).detach();
    e
}

pub fn try_model(cx: &App) -> Option<Entity<Programs>> { cx.try_global::<Handle>().map(|h| h.0.clone()) }

pub fn granted(id: &str, cx: &App) -> bool {
    super::manifest_of(id, cx).is_some_and(|m| m.programs.is_some() && crate::ui_state::get(cx).extension_on(id) && crate::tiles::grants_of(&m, cx).has(PROGRAMS))
}

/// Includes an unanswered approval, a stopping process, and prior generations.
/// A displayed Stopped state alone must never authorize key-file replacement.
pub(super) fn unsettled(id:&str,name:&str,cx:&App)->bool{
    try_model(cx).is_some_and(|p|p.read(cx).managed.get(id).is_some_and(|m|m.pending.contains(name)||!m.supervisor.settled_name(name)||m.previous.iter().any(|s|!s.settled_name(name))))
}

pub(super) fn generation(id: &str, cx: &App) -> Option<u64> {
    crate::tiles::try_tiles(cx)?.read(cx).generation(id)
}

pub fn request(id: &str, generation: u64, request: Request, cx: &mut App) {
    model(cx).update(cx, |p, cx| p.request(id, generation, request, cx));
}

pub fn reconcile(cx: &mut App) {
    super::local_https::reconcile(cx);
    if let Some(p) = try_model(cx) { p.update(cx, |p, cx| p.reconcile(cx)); }
    // Program-bearing components are kept even before their first view
    // opens: their init can start or poll a local program.
    let ids: Vec<String> = super::enabled(&super::found(cx), &crate::ui_state::get(cx)).into_iter().filter(|m| m.programs.is_some() && granted(&m.id, cx) && crate::tiles::has_tiles(m)).map(|m| m.id).collect();
    if !ids.is_empty() || crate::tiles::try_tiles(cx).is_some() { crate::tiles::tiles(cx).update(cx, |t, cx| t.keep_programs(ids.into_iter().collect(), cx)); }
}

pub fn quit(cx: &mut App) -> Vec<Arc<supervisor::Supervisor>> {
    try_model(cx).map(|p| p.update(cx, |p, cx| {
        let ids: Vec<String> = p.managed.keys().cloned().collect();
        for id in ids { p.stop_all(&id, cx); }
        p.managed.values().flat_map(|m| m.previous.iter().cloned().chain(std::iter::once(m.supervisor.clone()))).collect()
    })).unwrap_or_default()
}

fn wait(all: &[Arc<supervisor::Supervisor>]) -> bool {
    let end = Instant::now() + Duration::from_secs(8);
    while !all.iter().all(|s| s.settled()) && Instant::now() < end { std::thread::sleep(Duration::from_millis(20)); }
    all.iter().all(|s| s.settled())
}

/// Called by the ordered update before copying data, and released after
/// rollback or installation. The caller waits off the UI thread.
pub fn hold(id: &str, held: bool, cx: &mut App) -> Vec<Arc<supervisor::Supervisor>> {
    let p = model(cx);
    let stopped = p.update(cx, |p, cx| {
        if held {
            p.held.insert(id.into());
            p.stop_all(id, cx);
            p.managed.get(id).map(|m| m.previous.iter().cloned().chain(std::iter::once(m.supervisor.clone())).collect()).unwrap_or_default()
        } else {
            p.held.remove(id);
            p.managed.remove(id);
            Vec::new()
        }
    });
    if !held && granted(id, cx) { crate::tiles::tiles(cx).update(cx, |t, cx| t.restart(id, cx)); }
    stopped
}

pub fn wait_stopped(all: &[Arc<supervisor::Supervisor>]) -> bool { wait(all) }

pub fn remove_always(id: &str, key: &str, cx: &mut App) {
    crate::ui_state::update(cx, |u| *u = std::mem::take(u).with_extension(id, |p| p.program_grants.retain(|g| g.key != key)));
}

fn name(request: &Request) -> String {
    match request { Request::Run { task, .. } | Request::Download { task, .. } => format!("task/{task}"), Request::Start { name, .. } | Request::Stop { name } => name.clone() }
}

pub(super) fn send(id: &str, expected: u64, reply: Reply, cx: &mut App) {
    if let Some(t) = crate::tiles::try_tiles(cx) { t.update(cx, |t, _| { t.program_reply(id, expected, reply); }); }
}

fn activity(id: &str, method: &str, detail: String, error: Option<String>, cx: &mut App) {
    use pitwall_core::extensions::activity::{Entry, Outcome, Via};
    let outcome = error.map_or(Outcome::Ok, |message| Outcome::Failed { code: "programs".into(), message });
    super::calls::activity(id, cx).lock().unwrap().push(Entry::now(Via::Pitwall, method, outcome).with_detail(Some(detail)));
}

impl Programs {
    pub fn statuses(&self, id: &str) -> Vec<(String, supervisor::Status)> {
        self.managed.get(id).map(|m| m.states.iter().map(|(n, s)| (n.clone(), s.clone())).collect()).unwrap_or_default()
    }

    pub fn log(&self, id: &str, name: &str) -> Vec<String> {
        self.managed.get(id).and_then(|m| m.logs.get(name)).map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }

    fn ensure(&mut self, id: &str, gen: u64, cx: &mut Context<Self>) {
        let mut previous = Vec::new();
        if self.managed.get(id).is_some_and(|m| m.generation != gen || m.cancelled.load(Ordering::Acquire)) {
            self.stop_all(id, cx);
            if let Some(mut old) = self.managed.remove(id) { previous.append(&mut old.previous); previous.push(old.supervisor); }
        }
        self.managed.entry(id.into()).or_insert_with(|| Managed { generation: gen, previous, supervisor: Arc::new(supervisor::Supervisor::new()), cancelled: Arc::new(AtomicBool::new(false)), queued_logs: Arc::new(AtomicUsize::new(0)), downloads: Arc::new(std::sync::Mutex::new(())), download_cancellations: BTreeMap::new(), requests: BTreeMap::new(), prepared: BTreeMap::new(), states: BTreeMap::new(), logs: BTreeMap::new(), pending: BTreeSet::new(), cancelled_pending: BTreeSet::new() });
    }

    fn stop_all(&mut self, id: &str, cx: &mut Context<Self>) {
        super::local_https::revoke(id,None,cx);
        if let Some(m) = self.managed.get_mut(id) {
            m.cancelled.store(true, Ordering::Release);
            m.supervisor.stop_all();
            for previous in &m.previous { previous.stop_all(); }
            m.pending.clear();
            for status in m.states.values_mut() { *status = supervisor::Status::default(); }
            send(id, m.generation, Reply::Listening(vec![]), cx);
        }
        if let Some(a) = cx.try_global::<ApprovalSource>().map(|a| a.0.clone()).or_else(|| crate::approvals::approvals(cx)) {
            for ask in a.pending().into_iter().filter(|a| a.action.starts_with(&format!("programs:{id}:"))) {
                let _ = a.answer(&pitwall_proto::ApprovalAnswer { id: ask.id, allow: false, remember: false });
            }
        }
        cx.notify();
    }

    fn reconcile(&mut self, cx: &mut Context<Self>) {
        let off: Vec<String> = self.managed.iter().filter(|(id, m)| !granted(id, cx) || self.held.contains(*id) || generation(id, cx) != Some(m.generation)).map(|(id, _)| id.clone()).collect();
        for id in off { self.stop_all(&id, cx); }
    }

    fn request(&mut self, id: &str, gen: u64, request: Request, cx: &mut Context<Self>) {
        if !granted(id, cx) || self.held.contains(id) || generation(id, cx) != Some(gen) {
            self.refuse(id, gen, &request, "The extension is off, updating, restarted, or its programs permission was revoked.".into(), cx); return;
        }
        self.ensure(id, gen, cx);
        let n = name(&request);
        if let Request::Stop { name } = &request {
            self.stop(id, name, cx);
            return;
        }
        if super::local_https::mutation_in_flight(id,cx){self.refuse(id,gen,&request,"Finish local HTTPS setup before starting a native program.".into(),cx);return;}
        if let Request::Download { .. } = &request { self.download(id, gen, request, cx); return; }
        let command = match &request { Request::Run { command, .. } | Request::Start { command, .. } => command, _ => unreachable!() };
        let m = super::manifest_of(id, cx).unwrap();
        let Some(data) = super::service::data_dir(id, cx) else { self.refuse(id, gen, &request, "No data folder is available.".into(), cx); return; };
        if let Err(e) = std::fs::create_dir_all(&data) { self.refuse(id, gen, &request, e.to_string(), cx); return; }
        let values = super::connections::settings_values(id, cx);
        let path = super::actions::steps_path(cx).unwrap_or_default();
        let prepared = match m.programs.as_ref().unwrap().prepare(command, &data, &m.settings, &values, &path) {
            Ok(p) => p,
            Err(e) => { self.refuse(id, gen, &request, e, cx); return; }
        };
        let key = request.approval_key(&prepared);
        let current = self.managed.get_mut(id).unwrap();
        if matches!(&request, Request::Start { .. }) && current.requests.get(&n) == Some(&request) && current.prepared.get(&n) == Some(&prepared) && current.supervisor.status(&n).state == supervisor::State::Running {
            send(id, gen, Reply::Event(supervisor::Event::Changed { name: n, status: current.supervisor.status(&name(&request)) }), cx); return;
        }
        if !current.pending.insert(n.clone()) { return; }
        current.remember(n.clone(), supervisor::Status { state: supervisor::State::Asking, ..Default::default() });
        if crate::ui_state::get(cx).extension(id).program_grants.iter().any(|g| g.key == key) {
            self.approved(id, gen, request, prepared, false, cx); return;
        }
        let Some(approvals) = cx.try_global::<ApprovalSource>().map(|a| a.0.clone()).or_else(|| crate::approvals::approvals(cx)) else { self.refuse(id, gen, &request, "Pitwall's approval dialog is not available. Nothing was run.".into(), cx); return; };
        let summary = if matches!(request, Request::Start { .. }) { "run this program and keep it running" } else { "run this program" };
        let mut details = vec![prepared.line(), format!("Folder: {}", prepared.cwd.display())];
        details.extend(prepared.variables());
        if let Request::Start { listen: Some(address), .. } = &request { details.push(format!("HTTP access while running: http://{address}")); }
        if prepared.private_output { details.push("Output is private: returned once to this extension, never kept in Log.".into()); }
        let ask = pitwall_daemon::approvals::Ask { action: format!("programs:{id}:{key}:{n}"), summary: summary.into(), details, requester: Requester { kind: RequesterKind::Extension, agent_id: None, name: m.name, pid: None, process: None }, caller_key: format!("extension:{id}"), risk: Risk::High };
        // Approval waits on a condvar. A dedicated worker also keeps
        // GPUI's deterministic test executor free to draw/answer it.
        let (answered, background) = futures::channel::oneshot::channel();
        std::thread::spawn(move || { let _ = answered.send(approvals.ask_always(ask, "Always".into())); });
        let id = id.to_string();
        cx.spawn(async move |this, cx| {
            let Ok((decision, always)) = background.await else { return };
            let _ = this.update(cx, |p, cx| {
                if decision.allowed() { p.approved(&id, gen, request, prepared, always, cx); }
                else { p.refuse(&id, gen, &request, "You denied the program or its approval expired. Nothing was run.".into(), cx); }
            });
        }).detach();
        cx.notify();
    }

    fn refuse(&mut self, id: &str, gen: u64, request: &Request, why: String, cx: &mut Context<Self>) {
        let n = name(request);
        if let Some(m) = self.managed.get_mut(id).filter(|m| m.generation == gen) { m.pending.remove(&n); m.cancelled_pending.remove(&n); m.remember(n.clone(), supervisor::Status { state: supervisor::State::Denied, why: Some(why.clone()), ..Default::default() }); }
        send(id, gen, Reply::Event(supervisor::Event::Changed { name: n, status: supervisor::Status { state: supervisor::State::Denied, why: Some(why.clone()), ..Default::default() } }), cx);
        match request {
            Request::Run { task, .. } => send(id, gen, Reply::Event(supervisor::Event::Finished { task: *task, exit: None, stdout: String::new(), stderr: why.clone(), private_output: false }), cx),
            Request::Download { task, .. } => send(id, gen, Reply::Downloaded { task: *task, outcome: Err(why.clone()) }, cx),
            _ => {}
        }
        activity(id, "programs: refused", why.clone(), Some(why), cx);
        cx.notify();
    }

    fn approved(&mut self, id: &str, gen: u64, request: Request, approved: Prepared, always: bool, cx: &mut Context<Self>) {
        if super::local_https::mutation_in_flight(id,cx){self.refuse(id,gen,&request,"Local HTTPS setup began while this command was awaiting approval. Nothing was run; retry when setup finishes.".into(),cx);return;}
        if self.managed.get(id).is_some_and(|m| m.generation == gen && m.cancelled_pending.contains(&name(&request))) {
            self.refuse(id, gen, &request, "The program was stopped while approval was pending. Nothing was run.".into(), cx); return;
        }
        if !granted(id, cx) || self.held.contains(id) || generation(id, cx) != Some(gen) || self.managed.get(id).is_none_or(|m| m.cancelled.load(Ordering::Acquire)) {
            self.refuse(id, gen, &request, "Its programs permission or component changed while approval was pending.".into(), cx); return;
        }
        let previous = &mut self.managed.get_mut(id).unwrap().previous;
        previous.retain(|s| !s.settled());
        let previous = previous.clone();
        if !previous.is_empty() {
            let stopped = cx.background_executor().spawn(async move { wait(&previous); previous.iter().all(|s| s.settled()) });
            let id = id.to_string();
            cx.spawn(async move |this, cx| {
                let done = stopped.await;
                let _ = this.update(cx, |p, cx| {
                    if done { p.approved(&id, gen, request, approved, always, cx); }
                    else { p.refuse(&id, gen, &request, "The previous component's programs did not stop. Nothing new was run.".into(), cx); }
                });
            }).detach();
            return;
        }
        // Settings/PATH may have changed while the sheet was open. A
        // changed exact line must ask again; approval cannot widen it.
        let m = super::manifest_of(id, cx).unwrap();
        let command = match &request { Request::Run { command, .. } | Request::Start { command, .. } => command, _ => unreachable!() };
        let data = super::service::data_dir(id, cx).unwrap();
        let path = super::actions::steps_path(cx).unwrap_or_default();
        let now = m.programs.as_ref().unwrap().prepare(command, &data, &m.settings, &super::connections::settings_values(id, cx), &path);
        match now {
            Ok(now) if now != approved => {
                self.managed.get_mut(id).unwrap().pending.remove(&name(&request));
                self.request(id, gen, request, cx);
                return;
            }
            Err(why) => { self.refuse(id, gen, &request, format!("The command changed while approval was open: {why}"), cx); return; }
            Ok(_) => {}
        }
        let n = name(&request);
        let current = self.managed.get(id).unwrap();
        if !current.supervisor.settled_name(&n) && (current.prepared.get(&n) != Some(&approved) || current.requests.get(&n).is_some_and(|old| old.approval_key(&approved) != request.approval_key(&approved))) {
            let supervisor = current.supervisor.clone();
            supervisor.stop(&n);
            send(id, gen, Reply::Listening(supervisor.listening()), cx);
            let waiting_name = n.clone();
            let stopped = cx.background_executor().spawn(async move {
                let end = Instant::now() + Duration::from_secs(5);
                while !supervisor.settled_name(&waiting_name) && Instant::now() < end { std::thread::sleep(Duration::from_millis(20)); }
                supervisor.settled_name(&waiting_name)
            });
            let id = id.to_string();
            cx.spawn(async move |this, cx| {
                let done = stopped.await;
                let _ = this.update(cx, |p, cx| {
                    if done { p.approved(&id, gen, request, approved, always, cx); }
                    else { p.refuse(&id, gen, &request, "The old program did not stop. The new command was not run.".into(), cx); }
                });
            }).detach();
            return;
        }
        if always {
            let grant = Always { key: request.approval_key(&approved), line: approved.line(), folder: approved.cwd.to_string_lossy().into_owned(), variables: approved.variables(), scope: match &request { Request::Start { listen: Some(a), .. } => format!("Keep running; HTTP access at http://{a}"), Request::Start { .. } => "Keep running".into(), Request::Run { timeout_ms, .. } => format!("Run once; timeout {} ms", timeout_ms), _ => String::new() } };
            crate::ui_state::update(cx, |u| *u = std::mem::take(u).with_extension(id, |p| { p.program_grants.retain(|g| g.key != grant.key); p.program_grants.push(grant); }));
        }
        let n = name(&request);
        let (task, timeout, listen) = match &request {
            Request::Run { task, timeout_ms, .. } => (Some(*task), Duration::from_millis(u64::from(*timeout_ms)), None),
            Request::Start { listen, .. } => (None, Duration::from_secs(600), listen.as_deref().map(pitwall_core::extensions::service::loopback).transpose().unwrap()),
            _ => unreachable!(),
        };
        let current = self.managed.get_mut(id).unwrap();
        current.pending.remove(&n);
        current.requests.insert(n.clone(), request.clone());
        current.prepared.insert(n.clone(), approved.clone());
        let sender = self.sender.clone();
        let ext = id.to_string();
        let supervisor = current.supervisor.clone();
        let reach = Arc::downgrade(&supervisor);
        let queued_logs = current.queued_logs.clone();
        let sink: supervisor::Sink = Arc::new(move |event| {
            let log = matches!(event, supervisor::Event::Log { .. });
            if log && queued_logs.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < 512).then_some(n + 1)).is_err() { return; }
            if sender.unbounded_send((ext.clone(), gen, Reply::Event(event))).is_err() && log { queued_logs.fetch_sub(1, Ordering::AcqRel); }
            if !log { if let Some(s) = reach.upgrade() { let _ = sender.unbounded_send((ext.clone(), gen, Reply::Listening(s.listening()))); } }
        });
        let secrets = crate::tiles::tiles(cx).read(cx).program_secrets(id);
        match supervisor.launch(n.clone(), task, approved.clone(), listen, timeout, path, secrets, sink) {
            Err(why) => { self.refuse(id, gen, &request, why, cx); return; }
            Ok(false) => self.reply(id, gen, Reply::Event(supervisor::Event::Changed { name: n.clone(), status: supervisor.status(&n) }), cx),
            Ok(true) => {}
        }
        activity(id, "programs: run", approved.line(), None, cx);
        cx.notify();
    }

    fn reply(&mut self, id: &str, gen: u64, reply: Reply, cx: &mut Context<Self>) {
        if matches!(reply, Reply::Event(supervisor::Event::Log { .. })) {
            if let Some(m) = self.managed.get(id).filter(|m| m.generation == gen) { let _ = m.queued_logs.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1)); }
        }
        if self.managed.get(id).is_none_or(|m| m.generation != gen || m.cancelled.load(Ordering::Acquire)) || generation(id, cx) != Some(gen) { return; }
        let m = self.managed.get_mut(id).unwrap();
        match &reply {
            Reply::Event(supervisor::Event::Changed { name, status }) => { m.remember(name.clone(), status.clone()); }
            Reply::Event(supervisor::Event::Log { name, text, .. }) => {
                let log = m.logs.entry(name.clone()).or_default();
                log.push_back(text.chars().take(4096).collect());
                while log.len() > 500 { log.pop_front(); }
            }
            Reply::Event(supervisor::Event::Finished { task, .. }) | Reply::Downloaded { task, .. } => {
                let key = format!("task/{task}");
                m.download_cancellations.remove(task);
                m.pending.remove(&key);
                m.requests.remove(&key);
                m.prepared.remove(&key);
            }
            _ => {}
        }
        if let Reply::Event(supervisor::Event::Changed{name,status})=&reply{
            let state=super::local_https::ProcessState{name:name.clone(),status:status.clone(),command:m.prepared.get(name).cloned(),listen:m.requests.get(name).and_then(|r|match r{Request::Start{listen,..}=>listen.clone(),_=>None})};
            super::local_https::process_changed(id,gen,state,cx);
        }
        send(id, gen, reply, cx);
        cx.notify();
    }

    pub fn stop(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        super::local_https::revoke(id,Some(name),cx);
        if let Some(m) = self.managed.get_mut(id) {
            if let Some(task) = name.strip_prefix("task/").and_then(|n| n.parse::<u32>().ok()) {
                if let Some(cancel) = m.download_cancellations.get(&task) { cancel.store(true, Ordering::Release); }
            }
            m.supervisor.stop(name);
            if m.pending.contains(name) { m.cancelled_pending.insert(name.into()); }
            send(id, m.generation, Reply::Listening(m.supervisor.listening()), cx);
        }
        if let Some(a) = cx.try_global::<ApprovalSource>().map(|a| a.0.clone()).or_else(|| crate::approvals::approvals(cx)) {
            for ask in a.pending().into_iter().filter(|a| a.action.starts_with(&format!("programs:{id}:")) && a.action.ends_with(&format!(":{name}"))) {
                let _ = a.answer(&pitwall_proto::ApprovalAnswer { id: ask.id, allow: false, remember: false });
            }
        }
        cx.notify();
    }

    pub fn restart(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let Some((gen, request)) = self.managed.get(id).and_then(|m| m.requests.get(name).cloned().map(|r| (m.generation, r))) else { return };
        if self.managed.get(id).is_some_and(|m| m.supervisor.status(name).state == supervisor::State::Running) { self.stop(id, name, cx); return; }
        self.request(id, gen, request, cx);
    }

    fn download(&mut self, id: &str, gen: u64, request: Request, cx: &mut Context<Self>) {
        let Request::Download { task, url, sha256, to, unpack, unpacked_sha256 } = &request else { return };
        let Some(m) = super::manifest_of(id, cx) else { return };
        let Some(data) = super::service::data_dir(id, cx) else { self.refuse(id, gen, &request, "No data folder is available.".into(), cx); return; };
        let allowed = m.programs.unwrap().downloads;
        if !pitwall_core::extensions::downloads::permits(&allowed, url) { self.refuse(id, gen, &request, "The download address is outside its programs.downloads patterns.".into(), cx); return; }
        let unpack = match unpack.as_str() { "zip" => pitwall_core::extensions::downloads::Unpack::Zip, "tar.gz" => pitwall_core::extensions::downloads::Unpack::TarGz, "gzip" => pitwall_core::extensions::downloads::Unpack::Gzip, _ => pitwall_core::extensions::downloads::Unpack::None };
        let req = pitwall_core::extensions::downloads::Request { url: url.clone(), sha256: sha256.clone(), to: to.clone(), unpack, unpacked_sha256: unpacked_sha256.clone() };
        let current = self.managed.get_mut(id).unwrap();
        current.pending.insert(format!("task/{task}"));
        let task_cancelled = Arc::new(AtomicBool::new(false));
        current.download_cancellations.insert(*task, task_cancelled.clone());
        let (cancelled, lock) = (current.cancelled.clone(), current.downloads.clone());
        let activity_guard = current.supervisor.track_activity();
        let (sender, ext, task) = (self.sender.clone(), id.to_string(), *task);
        activity(id, "programs: download", format!("{} → {} (SHA-256 {})", req.url, req.to, req.sha256), None, cx);
        // Bounded native workers keep blocking HTTP and unpacking off
        // GPUI's shared background executor as well as its UI thread.
        if let Err(e) = std::thread::Builder::new().name("extension-download".into()).spawn(move || {
            let _serialize = lock.lock().unwrap();
            let fetch = super::program_download::Https { cancelled, task_cancelled: Some(task_cancelled) };
            let outcome = pitwall_core::extensions::downloads::download(&data, &allowed, &req, &fetch).map(|i| i.path);
            drop(activity_guard);
            let _ = sender.unbounded_send((ext, gen, Reply::Downloaded { task, outcome }));
        }) {
            self.refuse(id, gen, &request, format!("Couldn't start the download worker: {e}"), cx);
        }
    }
}
