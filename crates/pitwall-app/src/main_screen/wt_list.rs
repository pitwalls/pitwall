//! The engine's shared worktree list (React `src/lib/useWorktrees.ts`),
//! shared by the sidebar, the Changes panel and Review: read on first use,
//! every 30 s and a second after the agents' numbers settle while some
//! agent can have worktrees; forced (the engine's pace bypassed) by ↻,
//! ⌘⇧R and expanding a list. Each reader observes the entity.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui::{App, AppContext, Context, Entity, Global, Task, WeakEntity, Window, WindowId};

use pitwall_core::Shared;
use pitwall_proto::{AgentView, ProjectWorktrees};

use crate::review::ops;

/// The list is asked for this often while some agent can have worktrees
/// (`LIST_EVERY_MS`).
const LIST_EVERY: Duration = Duration::from_secs(30);
/// After agents' numbers move, ask once things settle (`SETTLE_MS`).
const SETTLE: Duration = Duration::from_secs(1);

/// All windows using the same engine share one timer and one scan queue.
pub struct WorktreeList {
    engine: Option<Shared>,
    pub projects: Vec<ProjectWorktrees>,
    /// A forced read is running (the ↻ spins, "refreshing…").
    forcing: usize,
    /// When it was last read (ms since the epoch: "updated 12 s ago").
    pub updated_at: Option<i64>,
    /// The agents' numbers last seen (`agentsSignature`).
    sig: String,
    inflight: bool,
    again: bool,
    poll: Option<Task<()>>,
    settle: Option<Task<()>>,
    work: HashMap<String, Check>,
    shown: HashMap<WeakEntity<super::MainScreen>, HashSet<String>>,
    checking: bool,
    next_batch: i64,
}

#[derive(Default)]
struct Check {
    head: Option<String>,
    branch: Option<String>,
    has: Option<bool>,
    at: i64,
    totals: Option<(u32, u32)>,
    error: Option<String>,
}

const ACTIVE_MS: i64 = 60_000;
const IDLE_MS: i64 = 20 * 60_000;
const BATCH: usize = 12;

#[derive(Default)]
struct Lists {
    live: Option<WeakEntity<WorktreeList>>,
    demos: HashMap<WindowId, Entity<WorktreeList>>,
}

impl Global for Lists {}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl WorktreeList {
    /// Keep demo data window-local. A weak reference stops the live poller
    /// when the last consumer closes.
    pub fn of(window: &Window, cx: &mut App) -> Entity<WorktreeList> {
        let id = window.window_handle().window_id();
        let engine = cx.try_global::<super::EngineHandle>().map(|e| e.0.clone());
        if let Some(e) = &engine {
            if let Some(list) = cx
                .default_global::<Lists>()
                .live
                .as_ref()
                .and_then(WeakEntity::upgrade)
            {
                if list
                    .read(cx)
                    .engine
                    .as_ref()
                    .is_some_and(|old| std::sync::Arc::ptr_eq(old, e))
                {
                    return list;
                }
            }
        } else {
            let open: Vec<_> = cx.windows().iter().map(|w| w.window_id()).collect();
            let demos = &mut cx.default_global::<Lists>().demos;
            demos.retain(|w, _| open.contains(w) || *w == id);
            if let Some(list) = demos.get(&id) {
                return list.clone();
            }
        }
        let live = engine.is_some();
        let list = cx.new(|_| WorktreeList {
            engine,
            projects: Vec::new(),
            forcing: 0,
            updated_at: None,
            sig: String::new(),
            inflight: false,
            again: false,
            poll: None,
            settle: None,
            work: HashMap::new(),
            checking: false,
            shown: HashMap::new(),
            next_batch: 0,
        });
        let lists = cx.default_global::<Lists>();
        if live {
            lists.live = Some(list.downgrade());
        } else {
            lists.demos.insert(id, list.clone());
        }
        list
    }

    /// A forced read is running.
    pub fn refreshing(&self) -> bool {
        self.forcing > 0
    }

    /// Keep reading while some of `agents` can have worktrees; read again
    /// a second after their numbers move.
    pub fn follow(&mut self, agents: &[AgentView], cx: &mut Context<Self>) {
        if !agents.iter().any(|a| a.caps.worktrees) {
            self.poll = None;
            self.settle = None;
            self.sig.clear();
            if !self.projects.is_empty() {
                self.projects.clear();
                self.work.clear();
                cx.notify();
            }
            return;
        }
        if self.poll.is_none() {
            self.poll = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(LIST_EVERY).await;
                // Paused while no window shows (`document.hidden`).
                crate::platform::visible::until_any_visible(cx).await;
                if this.update(cx, |l, cx| l.list(cx)).is_err() {
                    break;
                }
            }));
        }
        let sig = super::worktrees::agents_signature(agents);
        if sig == self.sig {
            return;
        }
        let first = self.sig.is_empty();
        self.sig = sig;
        let wait = if first { Duration::ZERO } else { SETTLE };
        self.settle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |l, cx| l.list(cx));
        }));
    }

    /// Read the list at the engine's pace (asked while one runs: once more
    /// after it).
    pub fn list(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        if self.inflight {
            self.again = true;
            return;
        }
        self.inflight = true;
        let task = cx
            .background_executor()
            .spawn(async move { ops::list_worktrees(&engine) });
        cx.spawn(async move |this, cx| {
            let list = task.await;
            let _ = this.update(cx, |l, cx| {
                l.inflight = false;
                l.take(list, cx);
                if std::mem::take(&mut l.again) {
                    l.list(cx);
                }
            });
        })
        .detach();
    }

    /// List `project` (every project when `None`) now, bypassing the
    /// engine's pace: ↻, ⌘⇧R, a list expanded.
    pub fn force(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        self.forcing += 1;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { ops::refresh_worktrees(&engine, project.as_deref()) });
        cx.spawn(async move |this, cx| {
            let list = task.await;
            let _ = this.update(cx, |l, cx| {
                l.forcing -= 1;
                l.take(list, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Demo and tests: a list as if just read.
    pub fn set(&mut self, projects: Vec<ProjectWorktrees>, cx: &mut Context<Self>) {
        self.take(projects, cx);
    }

    fn take(&mut self, list: Vec<ProjectWorktrees>, cx: &mut Context<Self>) {
        self.updated_at = Some(now_ms());
        if self.projects != list {
            self.projects = list;
            cx.notify();
        }
        self.check_work(cx);
    }

    /// Has anything to review (`None`: not read yet, or its folder is gone).
    pub fn has_work(&self, key: &str) -> Option<bool> {
        self.work.get(key).and_then(|w| w.has)
    }

    pub fn set_work(&mut self, key: String, has: bool, cx: &mut Context<Self>) {
        self.work.insert(
            key,
            Check {
                has: Some(has),
                at: i64::MAX / 2,
                ..Default::default()
            },
        );
        cx.notify();
    }

    pub fn show(&mut self, owner: WeakEntity<super::MainScreen>, keys: HashSet<String>) {
        self.shown.insert(owner, keys);
    }

    pub fn summary(&self, key: &str) -> (Option<(u32, u32)>, Option<&str>) {
        self.work
            .get(key)
            .map(|c| (c.totals, c.error.as_deref()))
            .unwrap_or_default()
    }

    /// Reuse detailed results from Review instead of polling for line counts.
    pub fn reviewed(
        &mut self,
        key: String,
        head: Option<String>,
        branch: Option<String>,
        files: &[pitwall_core::vcs::git::FileChange],
        cx: &mut Context<Self>,
    ) {
        let c = self.work.entry(key).or_default();
        c.has = Some(!files.is_empty());
        c.head = head;
        c.branch = branch;
        c.at = now_ms();
        c.error = None;
        c.totals = Some(
            files
                .iter()
                .fold((0, 0), |(a, d), f| (a + f.added, d + f.removed)),
        );
        cx.notify();
    }

    fn check_work(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        let now = now_ms();
        self.shown.retain(|owner, _| owner.upgrade().is_some());
        let mut keys = HashSet::new();
        let mut due = Vec::new();
        for p in &self.projects {
            for w in p.worktrees.iter().filter(|w| w.caps.diff) {
                let key = crate::review::model::wt_key(&p.id, &w.path);
                keys.insert(key.clone());
                let c = self.work.entry(key.clone()).or_default();
                if c.head != w.head || c.branch != p.branch {
                    c.head = w.head.clone();
                    c.branch = p.branch.clone();
                    c.has = None;
                    c.totals = None;
                    c.error = None;
                }
                let moved = c.has.is_none() && c.error.is_none();
                let visible = self.shown.values().any(|rows| rows.contains(&key));
                let active = matches!(w.via, pitwall_proto::WorktreeVia::Process)
                    || w.active_at
                        .is_some_and(|at| now.saturating_sub(at as i64) < 5 * ACTIVE_MS);
                if let Some(priority) = priority(now, c.at, moved, visible, active) {
                    due.push((
                        priority,
                        c.at,
                        (
                            key,
                            p.id.clone(),
                            w.path.clone(),
                            w.head.clone(),
                            p.branch.clone(),
                        ),
                    ));
                }
            }
        }
        self.work.retain(|k, _| keys.contains(k));
        if self.checking || now < self.next_batch || due.is_empty() {
            return;
        }
        let batch = batch(due);
        self.checking = true;
        self.next_batch = now + LIST_EVERY.as_millis() as i64;
        let task = cx.background_executor().spawn(async move {
            batch
                .into_iter()
                .map(|(key, project, path, head, branch)| {
                    let res = pitwall_core::worktrees::has_changes(&engine, &project, &path);
                    (key, head, branch, res)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |l, cx| {
                l.checking = false;
                let at = now_ms();
                for (key, head, branch, result) in got {
                    let Some(c) = l.work.get_mut(&key) else {
                        continue;
                    };
                    if c.at > now || c.head != head || c.branch != branch {
                        continue;
                    }
                    let (has, error) = match result {
                        Ok(has) => (Some(has), None),
                        Err(error) => (None, Some(error)),
                    };
                    *c = Check {
                        head,
                        branch,
                        has,
                        at,
                        error,
                        totals: None,
                    };
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn priority(now: i64, at: i64, moved: bool, visible: bool, active: bool) -> Option<u8> {
    let urgent = visible || active || (moved && at != 0);
    let ttl = if urgent { ACTIVE_MS } else { IDLE_MS };
    (moved || at == 0 || now - at >= ttl).then_some(if urgent { 0 } else { 1 })
}

/// Oldest first within each tier. Reserve space for idle rows even under
/// constant activity, including on the initial load of a large project.
fn batch<T>(mut due: Vec<(u8, i64, T)>) -> Vec<T> {
    due.sort_by_key(|(tier, at, _)| (*tier, *at));
    let split = due.partition_point(|(tier, _, _)| *tier == 0);
    let reserve = (due.len() - split).min(BATCH / 4);
    let idle = due.split_off(split);
    due.truncate(BATCH - reserve);
    due.into_iter()
        .chain(idle)
        .take(BATCH)
        .map(|(_, _, item)| item)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worktree_checks_favor_visible_active_and_moved_rows() {
        let now = IDLE_MS * 2;
        let at = now - ACTIVE_MS;
        assert_eq!(priority(now, at, false, false, false), None);
        assert_eq!(priority(now, at, false, true, false), Some(0));
        assert_eq!(priority(now, at, false, false, true), Some(0));
        assert_eq!(priority(now, now - 1, true, false, false), Some(0));
        assert_eq!(priority(now, 0, true, false, false), Some(1));
        assert_eq!(priority(now, now - IDLE_MS, false, false, false), Some(1));
        assert_eq!(priority(now, now - 1, false, true, true), None);
    }

    #[test]
    fn worktree_batches_are_bounded_and_fair() {
        let due = (0..356).rev().map(|i| (u8::from(i >= 20), i, i)).collect();
        let got = batch(due);
        assert_eq!(got, [0, 1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 22]);
        let idle = (0..356).map(|i| (1, 0, i)).collect();
        assert_eq!(batch(idle), (0..12).collect::<Vec<_>>());
    }
}
