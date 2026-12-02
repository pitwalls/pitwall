//! Host-owned local HTTPS preparation. No private certificate material crosses
//! WIT, and every asynchronous result is tied to its original permission,
//! component generation, selected connection and configuration snapshot.
use gpui::{App, AppContext, Context, Entity, Global};
use pitwall_core::extensions::{
    local_https::{
        self,
        identity::{self, PublicIdentity},
        Info, Phase, Plan,
    },
    programs::{
        supervisor::{State, Status},
        Prepared,
    },
};
use pitwall_tile_host::programs::Reply;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

pub trait TrustBackend: Send + Sync {
    /// Discovery runs off GPUI. Implementations bind an immutable operation to
    /// this exact public identity before producing native approval details.
    fn details(&self, identity: &PublicIdentity) -> Result<Vec<String>, String>;
    fn install(&self, identity: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String>;
    fn removal_details(&self, identity: &PublicIdentity) -> Result<Vec<String>, String> {
        self.details(identity)
    }
    fn is_trusted(&self, _: &PublicIdentity) -> bool {
        false
    }
    fn remove(&self, _: &PublicIdentity, _: &AtomicBool) -> Result<(), String> {
        Err("Trust removal is unavailable.".into())
    }
}
#[derive(Clone)]
pub struct TrustSource(pub Arc<dyn TrustBackend>);
impl Global for TrustSource {}
#[derive(Default)]
struct NativeTrust {
    plan: Mutex<Option<crate::platform::local_https::TrustPlan>>,
}
impl TrustBackend for NativeTrust {
    fn details(&self, identity: &PublicIdentity) -> Result<Vec<String>, String> {
        if cfg!(test) {
            return Err("Tests must provide an isolated fake trust backend.".into());
        }
        let plan = crate::platform::local_https::TrustPlan::prepare(identity)?;
        let details = plan.details();
        *self.plan.lock().map_err(|_| "Trust planning stopped.")? = Some(plan);
        Ok(details)
    }
    fn removal_details(&self, identity: &PublicIdentity) -> Result<Vec<String>, String> {
        if cfg!(test) {
            return Err("Tests must provide an isolated fake trust backend.".into());
        }
        let plan = crate::platform::local_https::TrustPlan::prepare(identity)?;
        let details = plan.removal_details();
        *self.plan.lock().map_err(|_| "Trust planning stopped.")? = Some(plan);
        Ok(details)
    }
    fn is_trusted(&self, _: &PublicIdentity) -> bool {
        self.plan
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.is_trusted()))
            .unwrap_or(false)
    }
    fn remove(&self, _: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        self.plan
            .lock()
            .map_err(|_| "Trust planning stopped.")?
            .as_ref()
            .ok_or("No reviewed trust removal is available.")?
            .remove(cancelled)
    }
    fn install(&self, identity: &PublicIdentity, cancelled: &AtomicBool) -> Result<(), String> {
        self.plan
            .lock()
            .map_err(|_| "Trust planning stopped.")?
            .as_ref()
            .ok_or("No reviewed trust operation is available.")?
            .install_renewed(identity, cancelled)
    }
}
struct Handle(Entity<LocalHttps>);
impl Global for Handle {}
#[derive(Clone)]
struct Job {
    extension: String,
    generation: u64,
    plan: Plan,
    operation: String,
    connection: Option<String>,
    values: BTreeMap<String, String>,
    cancelled: Arc<AtomicBool>,
}
struct Reviewed {
    job: Job,
    identity: PublicIdentity,
    backend: Arc<dyn TrustBackend>,
    data: std::path::PathBuf,
}
struct Entry {
    generation: u64,
    plan: Plan,
    identity: PublicIdentity,
    authority: local_https::Authority,
}
pub struct LocalHttps {
    pending: BTreeMap<(String, String), Job>,
    entries: BTreeMap<(String, String), Entry>,
    mutations: BTreeMap<String, Arc<AtomicUsize>>,
}
// Keep native starts blocked until BOTH the mutation worker and its UI result
// finish, including cancellation, panic, or a stale component generation.
struct MutationGuard(Arc<AtomicUsize>);
impl Drop for MutationGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
pub fn mutation_in_flight(id: &str, cx: &App) -> bool {
    cx.try_global::<Handle>().is_some_and(|h| {
        h.0.read(cx)
            .mutations
            .get(id)
            .is_some_and(|n| n.load(Ordering::Acquire) > 0)
    })
}
fn server_active(id: &str, program: &str, cx: &App) -> bool {
    super::programs::unsettled(id, program, cx)
}
// Match the actual approved Programs expansion, including Windows data-path
// separator spelling. A PathBuf display is not the expanded argv on Windows.
fn tls_arguments(identity:&PublicIdentity)->Option<[String;2]>{
    let data=identity.ca_path.parent()?.parent()?.canonicalize().ok()?;let values=BTreeMap::new();
    Some([pitwall_core::extensions::programs::expand(local_https::CERT_ARG,&data,&[],&values).ok()?,pitwall_core::extensions::programs::expand(local_https::KEY_ARG,&data,&[],&values).ok()?])
}
const CA_MARKER: &str = "_pitwallLocalHttpsCA";
const PROGRAM_MARKER: &str = "_pitwallLocalHttpsProgram";
const ORIGIN_SETTING_MARKER: &str = "_pitwallLocalHttpsOriginSetting";
pub fn connection_origin(connection: &pitwall_core::accounts::Account) -> Option<String> {
    connection.values.get(CA_MARKER)?;
    let key = connection.values.get(ORIGIN_SETTING_MARKER)?;
    connection.values.get(key).cloned()
}
fn model(cx: &mut App) -> Entity<LocalHttps> {
    if let Some(h) = cx.try_global::<Handle>() {
        return h.0.clone();
    }
    let m = cx.new(|_| LocalHttps {
        pending: BTreeMap::new(),
        entries: BTreeMap::new(),
        mutations: BTreeMap::new(),
    });
    cx.set_global(Handle(m.clone()));
    m
}
fn live(id: &str, generation: u64, cx: &App) -> bool {
    super::programs::granted(id, cx) && super::programs::generation(id, cx) == Some(generation)
}
fn report(
    job: &Job,
    phase: Phase,
    message: Option<String>,
    identity: Option<&PublicIdentity>,
    cx: &mut App,
) {
    super::programs::send(
        &job.extension,
        job.generation,
        Reply::LocalHttps {
            name: job.plan.program.clone(),
            info: Info {
                phase,
                origin: Some(job.plan.origin()),
                listen: Some(job.plan.listen()),
                ca_fingerprint: identity.map(|i| i.fingerprint.clone()),
                message,
            },
        },
        cx,
    );
}
pub fn request(id: &str, generation: u64, plan: Plan, cx: &mut App) {
    model(cx).update(cx, |m, cx| m.request(id, generation, plan, cx));
}
pub fn reconcile(cx: &mut App) {
    if let Some(m) = cx.try_global::<Handle>().map(|h| h.0.clone()) {
        m.update(cx, |m, cx| m.reconcile(cx));
    }
}
pub fn revoke(id: &str, name: Option<&str>, cx: &mut App) {
    if let Some(m) = cx.try_global::<Handle>().map(|h| h.0.clone()) {
        m.update(cx, |m, cx| m.revoke(id, name, cx));
    }
}
/// Only native-approved, selected local identities may alter new-agent trust.
pub fn agent_ca(id: &str, cx: &App) -> Option<pitwall_core::extensions::env::ApprovedAgentCa> {
    let model = &cx.try_global::<Handle>()?.0;
    model
        .read(cx)
        .entries
        .iter()
        .find(|((ext, _), e)| {
            ext == id
                && live(id, e.generation, cx)
                && super::connections::settings_values(id, cx).get(&e.plan.origin_setting)
                    == Some(&e.plan.origin())
        })
        .map(|(_, e)| pitwall_core::extensions::env::ApprovedAgentCa {
            certificate_der: e.identity.ca_der.clone(),
            fingerprint: e.identity.fingerprint.clone(),
        })
}
/// Native Manage action, deliberately outside the component ABI. It can remove
/// trust even after Programs access is revoked, and never deletes server data.
pub fn has_setup(id: &str, cx: &App) -> bool {
    super::connections::list(id, cx)
        .iter()
        .any(|c| c.values.contains_key(CA_MARKER))
        || super::service::data_dir(id, cx).is_some_and(|data| identity::has_approval(&data))
}
pub fn remove_setup(id: &str, cx: &mut App) {
    let Some(data) = super::service::data_dir(id, cx) else {
        return;
    };
    let Some(approvals) = cx
        .try_global::<super::programs::ApprovalSource>()
        .map(|s| s.0.clone())
        .or_else(|| crate::approvals::approvals(cx))
    else {
        return;
    };
    let backend = cx
        .try_global::<TrustSource>()
        .map(|s| s.0.clone())
        .unwrap_or_else(|| Arc::new(NativeTrust::default()));
    let ext = id.to_string();
    let name = super::manifest_of(id, cx)
        .map(|m| m.name)
        .unwrap_or_else(|| id.into());
    let (done, wait) = futures::channel::oneshot::channel();
    let source = data.clone();
    let extension = ext.clone();
    let b = backend.clone();
    std::thread::spawn(move || {
        let outcome=identity::inspect(&source,&extension).and_then(|identity|{
            let mut details=b.removal_details(&identity)?;
            details.push(format!("Remove only public CA SHA-256: {}",identity.fingerprint));
            details.push("Stop this extension's local programs and remove this CA and its private identity. Keep its database, bundled server, saved connections and secure keys. Existing agents need a restart to drop their old certificate environment.".into());
            let ask=pitwall_daemon::approvals::Ask{action:format!("local-https-remove:{extension}:{}",uuid::Uuid::new_v4()),summary:"Remove this local server's HTTPS trust".into(),details,requester:pitwall_proto::Requester{kind:pitwall_proto::RequesterKind::Extension,agent_id:None,name,pid:None,process:None},caller_key:format!("extension:{extension}"),risk:pitwall_proto::Risk::High};
            if !approvals.ask(ask).allowed(){return Err("Local trust removal was declined or expired. Nothing was removed.".into());}Ok(identity)
        });
        let _ = done.send(outcome);
    });
    cx.spawn(async move|cx|{
        let outcome=wait.await.unwrap_or_else(|_|Err("Local trust review stopped.".into()));
        let identity=match outcome{Ok(i)=>i,Err(why)=>{cx.update(|cx|trust_notice(&ext,why,cx));return;}};
        let all=cx.update(|cx|super::programs::hold(&ext,true,cx));
        let(done,wait)=futures::channel::oneshot::channel();let source=data.clone();let extension=ext.clone();
        std::thread::spawn(move||{
            let lock=identity::operation_lock(&source);let _guard=lock.lock().unwrap_or_else(|e|e.into_inner());
            let outcome=if super::programs::wait_stopped(&all){backend.remove(&identity,&AtomicBool::new(false)).and_then(|_|identity::forget(&source,&extension,&identity.fingerprint))}else{Err("The server did not stop. Its trust and identity were retained.".into())};let _=done.send(outcome);
        });
        let outcome=wait.await.unwrap_or_else(|_|Err("Local trust removal stopped. Review the CA before retrying.".into()));
        cx.update(|cx|{
            if outcome.is_ok(){
                if let Some(m)=cx.try_global::<Handle>().map(|h|h.0.clone()){m.update(cx,|m,_|m.entries.retain(|(id,_),_|id!=&ext));}
                let _=crate::accounts::model(cx).update(cx,|m,cx|m.change(|list|{let ids:Vec<_>=list.connections(&ext).map(|c|c.id.clone()).collect();for id in ids{for key in [CA_MARKER,PROGRAM_MARKER,ORIGIN_SETTING_MARKER]{list.set_connection_value(&id,key,None)?;}}Ok(())},cx));
            }
            super::agent_env::sync(cx);super::programs::hold(&ext,false,cx);
            trust_notice(&ext,outcome.err().unwrap_or_else(||"Local trust removed. Server data and saved keys were kept. Restart existing agents to drop their previous certificate environment.".into()),cx);
        });
    }).detach();
}
fn trust_notice(id: &str, message: String, cx: &mut App) {
    crate::windows::extension_toast(id, "Local HTTPS trust".into(), message, None, cx);
}

pub struct ProcessState {
    pub name: String,
    pub status: Status,
    pub command: Option<Prepared>,
    pub listen: Option<String>,
}
pub fn process_changed(id: &str, generation: u64, state: ProcessState, cx: &mut App) {
    if let Some(m) = cx.try_global::<Handle>().map(|h| h.0.clone()) {
        m.update(cx, |m, cx| m.process_changed(id, generation, state, cx));
    }
}
impl LocalHttps {
    fn current(&self, job: &Job, cx: &App) -> bool {
        live(&job.extension, job.generation, cx)
            && !job.cancelled.load(Ordering::Acquire)
            && self
                .pending
                .get(&(job.extension.clone(), job.plan.program.clone()))
                .is_some_and(|p| p.operation == job.operation)
            && super::connections::default_id(&job.extension, cx) == job.connection
            && {
                let now = super::connections::settings_values(&job.extension, cx);
                [&job.plan.origin_setting, &job.plan.listen_setting]
                    .iter()
                    .all(|k| now.get(*k) == job.values.get(*k))
            }
    }
    fn finish(&mut self, job: &Job) {
        self.pending
            .remove(&(job.extension.clone(), job.plan.program.clone()));
    }
    fn fail(
        &mut self,
        job: &Job,
        phase: Phase,
        why: String,
        identity: Option<&PublicIdentity>,
        cx: &mut App,
    ) {
        self.finish(job);
        report(job, phase, Some(why), identity, cx);
    }
    fn request(&mut self, id: &str, generation: u64, plan: Plan, cx: &mut Context<Self>) {
        if !live(id, generation, cx) {
            return;
        }
        let job = Job {
            extension: id.into(),
            generation,
            plan,
            operation: uuid::Uuid::new_v4().to_string(),
            connection: super::connections::default_id(id, cx),
            values: super::connections::settings_values(id, cx),
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        let Some(manifest) = super::manifest_of(id, cx) else {
            return;
        };
        if let Err(why) = Plan::checked(
            &manifest,
            &job.plan.program,
            job.plan.port,
            &job.plan.origin_setting,
            &job.plan.listen_setting,
        ) {
            report(&job, Phase::Failed, Some(why), None, cx);
            return;
        }
        if server_active(id, &job.plan.program, cx) {
            report(
                &job,
                Phase::Failed,
                Some(
                    "Stop the local server before preparing or renewing its HTTPS identity.".into(),
                ),
                None,
                cx,
            );
            return;
        }
        let key = (id.into(), job.plan.program.clone());
        if self.pending.contains_key(&key) {
            return;
        }
        let Some(data) = super::service::data_dir(id, cx) else {
            report(
                &job,
                Phase::Failed,
                Some("No private extension data folder is available.".into()),
                None,
                cx,
            );
            return;
        };
        self.pending.insert(key, job.clone());
        report(&job, Phase::Preparing, None, None, cx);
        let (done, wait) = futures::channel::oneshot::channel();
        let ext = id.to_string();
        std::thread::spawn(move || {
            let lock = identity::operation_lock(&data);
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let outcome = std::fs::create_dir_all(&data)
                .map_err(|_| "Could not create private server storage.".to_string())
                .and_then(|_| identity::prepare(&data, &ext));
            let _ = done.send(outcome);
        });
        cx.spawn(async move |this, cx| {
            let outcome = wait
                .await
                .unwrap_or_else(|_| Err("The HTTPS preparation worker stopped.".into()));
            let _ = this.update(cx, |m, cx| m.generated(job, outcome, cx));
        })
        .detach();
    }
    fn generated(
        &mut self,
        job: Job,
        outcome: Result<PublicIdentity, String>,
        cx: &mut Context<Self>,
    ) {
        if !self.current(&job, cx) {
            return;
        }
        let identity = match outcome {
            Ok(i) => i,
            Err(why) => {
                self.fail(&job, Phase::Failed, why, None, cx);
                return;
            }
        };
        let backend = cx
            .try_global::<TrustSource>()
            .map(|s| s.0.clone())
            .unwrap_or_else(|| Arc::new(NativeTrust::default()));
        let Some(data) = super::service::data_dir(&job.extension, cx) else {
            self.fail(
                &job,
                Phase::Failed,
                "Private storage is unavailable.".into(),
                None,
                cx,
            );
            return;
        };
        let reviewed = Reviewed {
            job,
            identity,
            backend,
            data,
        };
        let (done, wait) = futures::channel::oneshot::channel();
        let b = reviewed.backend.clone();
        let i = reviewed.identity.clone();
        let data = reviewed.data.clone();
        let plan = reviewed.job.plan.clone();
        let ext = reviewed.job.extension.clone();
        std::thread::spawn(move || {
            let result = b.details(&i).map(|details| {
                let resume = identity::was_approved(&data, &ext, &plan, &i) && b.is_trusted(&i);
                (details, resume)
            });
            let _ = done.send(result);
        });
        cx.spawn(async move |this, cx| {
            let outcome = wait
                .await
                .unwrap_or_else(|_| Err("Trust discovery stopped.".into()));
            let _ = this.update(cx, |m, cx| m.review(reviewed, outcome, cx));
        })
        .detach();
    }
    fn review(
        &mut self,
        reviewed: Reviewed,
        outcome: Result<(Vec<String>, bool), String>,
        cx: &mut Context<Self>,
    ) {
        let job = &reviewed.job;
        if !self.current(job, cx) {
            return;
        }
        let (details, resume) = match outcome {
            Ok(d) => d,
            Err(why) => {
                self.fail(job, Phase::Unsupported, why, Some(&reviewed.identity), cx);
                return;
            }
        };
        if resume {
            self.installed(reviewed, Ok(()), cx);
            return;
        }
        let Some(approvals) = cx
            .try_global::<super::programs::ApprovalSource>()
            .map(|s| s.0.clone())
            .or_else(|| crate::approvals::approvals(cx))
        else {
            self.fail(
                job,
                Phase::Failed,
                "Native approval is unavailable. Nothing was trusted.".into(),
                Some(&reviewed.identity),
                cx,
            );
            return;
        };
        let mut summary=vec![format!("Local server: {}",job.plan.origin()),format!("Public CA SHA-256: {}",reviewed.identity.fingerprint),"Add/select a separate local connection; retain existing server settings and secure keys.".into(),"Private keys stay in Pitwall. Starting the server still requires its exact native command approval.".into(),"New local agents may trust this public CA through NODE_EXTRA_CA_CERTS when agent integration is allowed. Existing profile certificates are retained.".into(),"If the server certificate expired, renew its localhost leaf using this same reviewed CA. The database and authority remain unchanged.".into()];
        summary.extend(details);
        let name = super::manifest_of(&job.extension, cx)
            .map(|m| m.name)
            .unwrap_or_else(|| job.extension.clone());
        let ask = pitwall_daemon::approvals::Ask {
            action: format!("local-https:{}:{}", job.extension, job.operation),
            summary: "Set up trusted HTTPS for this local server".into(),
            details: summary,
            requester: pitwall_proto::Requester {
                kind: pitwall_proto::RequesterKind::Extension,
                agent_id: None,
                name,
                pid: None,
                process: None,
            },
            caller_key: format!("extension:{}", job.extension),
            risk: pitwall_proto::Risk::High,
        };
        report(job, Phase::Approval, None, Some(&reviewed.identity), cx);
        let (done, wait) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = done.send(approvals.ask(ask));
        });
        cx.spawn(async move |this, cx| {
            let allowed = wait.await.is_ok_and(|d| d.allowed());
            let _ = this.update(cx, |m, cx| m.approved(reviewed, allowed, cx));
        })
        .detach();
    }
    fn approved(&mut self, mut reviewed: Reviewed, allowed: bool, cx: &mut Context<Self>) {
        let job = &reviewed.job;
        if !self.current(job, cx) {
            return;
        }
        if !allowed {
            self.fail(
                job,
                Phase::Denied,
                "Trust setup was declined or expired. Trust and connections were not changed."
                    .into(),
                Some(&reviewed.identity),
                cx,
            );
            return;
        }
        // Approval can take minutes: recheck immediately before mutation and
        // prevent later native approvals/requests from starting a key user.
        if server_active(&job.extension, &job.plan.program, cx)
            || self
                .mutations
                .get(&job.extension)
                .is_some_and(|n| n.load(Ordering::Acquire) > 0)
        {
            self.fail(job,Phase::Failed,"Stop the local server or finish its other HTTPS setup, then retry. No identity was changed.".into(),Some(&reviewed.identity),cx);
            return;
        }
        self.mutations.retain(|_, n| n.load(Ordering::Acquire) > 0);
        let active = Arc::new(AtomicUsize::new(2));
        self.mutations.insert(job.extension.clone(), active.clone());
        let worker_mutation = MutationGuard(active.clone());
        let ui_mutation = MutationGuard(active);
        report(job, Phase::Trust, None, Some(&reviewed.identity), cx);
        let (done, wait) = futures::channel::oneshot::channel();
        let b = reviewed.backend.clone();
        let cancelled = job.cancelled.clone();
        let data = reviewed.data.clone();
        let ext = job.extension.clone();
        let plan = job.plan.clone();
        std::thread::spawn(move || {
            let _mutation = worker_mutation;
            let lock = identity::operation_lock(&data);
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let outcome = if cancelled.load(Ordering::Acquire) {
                Err("Local setup was cancelled before renewal.".into())
            } else {
                identity::renew_expired(&data, &ext)
            }.and_then(|fresh| {
                // Persist native consent before touching the OS: a partial
                // installation must remain visible/removable in Manage.
                // Resume still independently verifies current OS trust.
                identity::record_approval(&data, &ext, &plan, &fresh)?;
                b.install(&fresh, &cancelled)?;
                if cancelled.load(Ordering::Acquire) {
                    return Err("Local setup was cancelled after trust changed; review this CA before retrying.".into());
                }
                Ok(fresh)
            });
            let _ = done.send(outcome);
        });
        cx.spawn(async move |this, cx| {
            let _mutation = ui_mutation;
            let outcome = wait
                .await
                .unwrap_or_else(|_| Err("The trust worker stopped.".into()));
            let _ = this.update(cx, |m, cx| {
                let outcome = outcome.map(|identity| {
                    reviewed.identity = identity;
                });
                m.installed(reviewed, outcome, cx)
            });
        })
        .detach();
    }
    fn installed(
        &mut self,
        reviewed: Reviewed,
        outcome: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let job = &reviewed.job;
        if !self.current(job, cx) {
            return;
        }
        if let Err(why) = outcome {
            self.fail(job, Phase::Failed, why, Some(&reviewed.identity), cx);
            return;
        }
        if let Err(why) = select_connection(job, &reviewed.identity, cx) {
            self.fail(job, Phase::Failed, why, Some(&reviewed.identity), cx);
            return;
        }
        let authority = match local_https::Authority::new(
            job.plan.origin(),
            reviewed.identity.ca_der.clone(),
        ) {
            Ok(a) => a,
            Err(why) => {
                self.fail(job, Phase::Failed, why, Some(&reviewed.identity), cx);
                return;
            }
        };
        if let Some(old) = self.entries.insert(
            (job.extension.clone(), job.plan.program.clone()),
            Entry {
                generation: job.generation,
                plan: job.plan.clone(),
                identity: reviewed.identity.clone(),
                authority,
            },
        ) {
            old.authority.set_running(false);
        }
        self.finish(job);
        report(job, Phase::Ready, None, Some(&reviewed.identity), cx);
        cx.defer(|cx| super::agent_env::sync(cx));
    }
    fn send_authorities(&self, id: &str, generation: u64, cx: &mut App) {
        super::programs::send(
            id,
            generation,
            Reply::LocalHttpsAuthorities(
                self.entries
                    .iter()
                    .filter(|((ext, _), entry)| {
                        ext == id && entry.generation == generation && entry.authority.is_active()
                    })
                    .map(|(_, e)| e.authority.clone())
                    .collect(),
            ),
            cx,
        );
    }
    fn process_changed(
        &mut self,
        id: &str,
        generation: u64,
        state: ProcessState,
        cx: &mut Context<Self>,
    ) {
        if let Some(entry) = self.entries.get(&(id.into(), state.name)) {
            let command_matches = state.command.as_ref().is_some_and(|c| {
                c.args.contains(&entry.plan.origin()) && c.args.contains(&entry.plan.listen())
                    && tls_arguments(&entry.identity).is_some_and(|paths|paths.iter().all(|arg|c.args.contains(arg)))
            });
            let selected = super::connections::settings_values(id, cx)
                .get(&entry.plan.origin_setting)
                == Some(&entry.plan.origin());
            entry.authority.set_running(
                entry.generation == generation
                    && live(id, generation, cx)
                    && selected
                    && state.status.state == State::Running
                    && state.status.pid.is_some()
                    && state.listen.as_deref() == Some(&entry.plan.listen())
                    && command_matches,
            );
        }
        self.send_authorities(id, generation, cx);
    }
    fn revoke(&mut self, id: &str, name: Option<&str>, cx: &mut Context<Self>) {
        for ((ext, program), entry) in &self.entries {
            if ext == id && name.is_none_or(|n| n == program) {
                entry.authority.set_running(false);
                self.send_authorities(id, entry.generation, cx);
            }
        }
        let keys: Vec<_> = self
            .pending
            .keys()
            .filter(|(ext, program)| ext == id && name.is_none_or(|n| n == program))
            .cloned()
            .collect();
        for key in keys {
            if let Some(job) = self.pending.remove(&key) {
                job.cancelled.store(true, Ordering::Release);
                report(
                    &job,
                    Phase::Denied,
                    Some("Local setup was cancelled. No connection was activated.".into()),
                    None,
                    cx,
                );
                if let Some(a) = cx
                    .try_global::<super::programs::ApprovalSource>()
                    .map(|s| s.0.clone())
                    .or_else(|| crate::approvals::approvals(cx))
                {
                    for ask in a.pending().into_iter().filter(|a| {
                        a.action == format!("local-https:{}:{}", job.extension, job.operation)
                    }) {
                        let _ = a.answer(&pitwall_proto::ApprovalAnswer {
                            id: ask.id,
                            allow: false,
                            remember: false,
                        });
                    }
                }
            }
        }
    }
    fn reconcile(&mut self, cx: &mut Context<Self>) {
        let invalid: Vec<_> = self
            .pending
            .values()
            .filter(|job| !self.current(job, cx))
            .map(|j| (j.extension.clone(), j.plan.program.clone()))
            .collect();
        for (ext, name) in invalid {
            self.revoke(&ext, Some(&name), cx);
        }
        let invalid: Vec<_> = self
            .entries
            .iter()
            .filter(|((id, _), entry)| {
                !live(id, entry.generation, cx)
                    || super::connections::settings_values(id, cx).get(&entry.plan.origin_setting)
                        != Some(&entry.plan.origin())
            })
            .map(|(key, _)| key.clone())
            .collect();
        for (ext, name) in invalid {
            self.revoke(&ext, Some(&name), cx);
        }
    }
}
fn select_connection(job: &Job, identity: &PublicIdentity, cx: &mut App) -> Result<(), String> {
    let model = crate::accounts::model(cx);
    let ext = &job.extension;
    let plan = &job.plan;
    model.update(cx, |m, cx| {
        m.change(
            |list| {
                let owned = list
                    .connections(ext)
                    .find(|c| {
                        c.values.get(CA_MARKER) == Some(&identity.fingerprint)
                            && c.values.get(PROGRAM_MARKER) == Some(&plan.program)
                            && c.values.get(&plan.origin_setting) == Some(&plan.origin())
                    })
                    .map(|c| c.id.clone());
                let id = match owned {
                    Some(id) => id,
                    None => {
                        let mut label = "Local HTTPS".to_string();
                        for n in 2..=100 {
                            if !list
                                .connections(ext)
                                .any(|c| c.name.eq_ignore_ascii_case(&label))
                            {
                                break;
                            }
                            label = format!("Local HTTPS ({n})");
                        }
                        list.add_connection(ext, &label)?.id
                    }
                };
                list.set_connection_value(&id, &plan.origin_setting, Some(&plan.origin()))?;
                list.set_connection_value(&id, &plan.listen_setting, Some(&plan.listen()))?;
                list.set_connection_value(&id, CA_MARKER, Some(&identity.fingerprint))?;
                list.set_connection_value(&id, PROGRAM_MARKER, Some(&plan.program))?;
                list.set_connection_value(&id, ORIGIN_SETTING_MARKER, Some(&plan.origin_setting))?;
                list.set_default(&pitwall_core::accounts::ext_kind(ext), Some(&id))?;
                Ok(())
            },
            cx,
        )
    })?;
    let tiles = crate::tiles::tiles(cx);
    // Switch secure-store references BEFORE notifying the new origin. An old
    // public-server API key must never be sent to a fresh local connection.
    let result = tiles.update(cx, |t, cx| {
        t.secrets_changed(ext, cx);
        t.write_setting(ext, &plan.origin_setting, Some(&plan.origin()), cx)?;
        t.write_setting(ext, &plan.listen_setting, Some(&plan.listen()), cx)
    });
    if let Err(why) = result {
        let _ = model.update(cx, |m, cx| {
            m.set_default_connection(ext, job.connection.as_deref(), cx)
        });
        let restored = tiles.update(cx, |t, cx| {
            t.write_setting(
                ext,
                &plan.origin_setting,
                job.values.get(&plan.origin_setting).map(String::as_str),
                cx,
            )?;
            t.write_setting(
                ext,
                &plan.listen_setting,
                job.values.get(&plan.listen_setting).map(String::as_str),
                cx,
            )?;
            t.secrets_changed(ext, cx);
            Ok::<_, String>(())
        });
        if restored.is_err() {
            crate::ui_state::update(cx, |u| *u = std::mem::take(u).set_extension(ext, false));
            crate::windows::extension_toast(ext,"Local setup needs attention".into(),"The connection could not be restored. The extension was turned off to protect saved keys.".into(),None,cx);
        }
        return Err(why);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
