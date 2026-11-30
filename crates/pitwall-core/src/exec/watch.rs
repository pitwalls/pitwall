//! File-change notifications for checkouts on this machine
//! ([`LocalExec::watch`](super::LocalExec)), with the `notify` crate.
//!
//! One OS watcher serves every checkout (one inotify instance, one FSEvents
//! stream), and one thread filters its events and tells each checkout's owner.
//! Only changes that can change `git status` count: anything in the working
//! tree except git's internals (but its HEAD, index and refs) and what git
//! ignores (as the caller lists it: `WatchSpec::ignored`,
//! `Watching::set_ignored`). Such a watch is `complete`.
//!
//! Backends that watch one folder at a time (inotify, kqueue) get one watch
//! per folder, skipping those folders and also dependency and build folders
//! by name ([`NOISE_DIRS`], even where git doesn't ignore them: not
//! `complete`); new folders are added as they appear. Past [`MAX_DIRS`] (or when the OS refuses: Linux's
//! `max_user_watches`) watching fails and the caller polls instead.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, Weak};

use notify::event::{CreateKind, EventKind, MetadataKind, ModifyKind, RenameMode};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher, WatcherKind};

use super::{OnChange, PwError, Result, WatchSpec, Watching};
use crate::platform;

/// Dependency, build-output and cache folder names, not watched by
/// folder-by-folder backends (normally git-ignored anyway; skipped even
/// before git says so, so a fresh `node_modules` costs no watches).
pub const NOISE_DIRS: &[&str] = &[
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".parcel-cache",
    ".cache",
    ".gradle",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
];

/// Folders watched one by one (inotify, kqueue), all checkouts together.
pub const MAX_DIRS: usize = 32_768;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One watched checkout.
struct Root {
    tree: PathBuf,
    /// Git folders outside `tree`, longest first.
    git_dirs: Vec<PathBuf>,
    /// Absolute paths git ignores (as of the caller's last listing).
    ignored: Mutex<HashSet<PathBuf>>,
    on_change: OnChange,
    /// What this checkout asked the OS watcher for.
    paths: Mutex<HashSet<PathBuf>>,
    /// Registration and removal check this while holding the hub's state.
    active: AtomicBool,
    /// A folder that appeared couldn't be watched: changes may be missed.
    broken: AtomicBool,
    /// Skip [`NOISE_DIRS`] even where git doesn't ignore them (folder-by-
    /// folder backends: watching them costs one OS watch per folder).
    skip_noise: bool,
}

/// Where a path stands for one checkout.
#[derive(Debug, PartialEq, Eq)]
enum Class {
    /// Not in this checkout.
    Outside,
    /// In it, but its changes don't matter.
    Ignored,
    Relevant,
}

/// A file inside a git folder that matters for `git status` and the branch.
fn git_file(rest: &[&OsStr]) -> bool {
    match rest {
        [name] => ["HEAD", "index", "packed-refs"]
            .iter()
            .any(|n| OsStr::new(n) == *name),
        [first, .., last] => *first == "refs" && !last.to_string_lossy().ends_with(".lock"),
        [] => false,
    }
}

impl Root {
    fn classify(&self, p: &Path) -> Class {
        for g in &self.git_dirs {
            if let Ok(rel) = p.strip_prefix(g) {
                let parts: Vec<&OsStr> = rel.iter().collect();
                return if git_file(&parts) {
                    Class::Relevant
                } else {
                    Class::Ignored
                };
            }
        }
        let Ok(rel) = p.strip_prefix(&self.tree) else {
            return Class::Outside;
        };
        let parts: Vec<&OsStr> = rel.iter().collect();
        for (i, part) in parts.iter().enumerate() {
            if *part == ".git" {
                return if git_file(&parts[i + 1..]) {
                    Class::Relevant
                } else {
                    Class::Ignored
                };
            }
            if self.skip_noise && NOISE_DIRS.iter().any(|n| OsStr::new(n) == *part) {
                return Class::Ignored;
            }
        }
        let ignored = lock(&self.ignored);
        let mut at = Some(p);
        while let Some(a) = at.filter(|a| *a != self.tree) {
            if ignored.contains(a) {
                return Class::Ignored;
            }
            at = a.parent();
        }
        Class::Relevant
    }

    /// Only immediate eligible children. Call after installing `dir`'s watch:
    /// a child created before activation is found here, later ones emit events.
    fn child_dirs(&self, dir: &Path) -> Vec<PathBuf> {
        let git = self.git_dirs.iter().find(|g| dir.starts_with(g)).cloned().or_else(|| {
            let mut at = self.tree.clone();
            for part in dir.strip_prefix(&self.tree).ok()?.iter() {
                at.push(part);
                if part == ".git" { return Some(at); }
            }
            None
        });
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut out = Vec::new();
        for e in entries.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
            let path = e.path();
            let eligible = match &git {
                Some(g) if dir == g => e.file_name() == "refs",
                Some(g) => dir.starts_with(g.join("refs")),
                None => e.file_name() == ".git" || self.classify(&path) == Class::Relevant,
            };
            if eligible { out.push(path); }
        }
        out
    }
}

#[cfg(test)]
type BeforeWatch = Box<dyn FnMut(&Path) + Send>;

struct State {
    watcher: RecommendedWatcher,
    /// Paths given to the OS watcher, with how many checkouts asked.
    paths: HashMap<PathBuf, usize>,
    #[cfg(test)]
    before_watch: Option<BeforeWatch>,
}

impl State {
    fn add(&mut self, path: &Path, mode: RecursiveMode) -> Result<()> {
        if let Some(n) = self.paths.get_mut(path) {
            *n += 1;
            return Ok(());
        }
        #[cfg(test)]
        if let Some(before) = &mut self.before_watch { before(path); }
        self.watcher
            .watch(path, mode)
            .map_err(|e| PwError::other(format!("watch {}: {e}", path.display())))?;
        self.paths.insert(path.to_path_buf(), 1);
        Ok(())
    }

    fn remove(&mut self, path: &Path) {
        match self.paths.get_mut(path) {
            Some(n) if *n > 1 => *n -= 1,
            Some(_) => {
                self.paths.remove(path);
                let _ = self.watcher.unwatch(path);
            }
            None => {}
        }
    }
}

/// The one OS watcher and the checkouts it serves.
pub(crate) struct Hub {
    state: Mutex<State>,
    roots: Mutex<Vec<Arc<Root>>>,
    /// One watch per folder (inotify, kqueue) instead of one per tree.
    per_dir: bool,
    /// Adding a path restarts the OS stream (FSEvents): events in that
    /// moment may be lost, so every other checkout is told "changed".
    restarts: bool,
    max_dirs: usize,
}

impl Hub {
    /// `per_dir`: force one watch per folder (tests); `None` = what the
    /// backend needs.
    pub(crate) fn new(per_dir: Option<bool>, max_dirs: usize) -> Result<Arc<Hub>> {
        let kind = <RecommendedWatcher as Watcher>::kind();
        if !matches!(
            kind,
            WatcherKind::Inotify
                | WatcherKind::Fsevent
                | WatcherKind::Kqueue
                | WatcherKind::ReadDirectoryChangesWatcher
        ) {
            return Err(PwError::unsupported(
                "no file-change notifications on this system",
            ));
        }
        let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
        let watcher = notify::recommended_watcher(tx)
            .map_err(|e| PwError::other(format!("file watcher: {e}")))?;
        let hub = Arc::new(Hub {
            state: Mutex::new(State {
                watcher,
                paths: HashMap::new(),
                #[cfg(test)]
                before_watch: None,
            }),
            roots: Mutex::default(),
            per_dir: per_dir.unwrap_or(matches!(kind, WatcherKind::Inotify | WatcherKind::Kqueue)),
            restarts: kind == WatcherKind::Fsevent,
            max_dirs,
        });
        let weak = Arc::downgrade(&hub);
        std::thread::Builder::new()
            .name("fs-watch".into())
            .spawn(move || dispatch_loop(weak, rx))
            .map_err(|e| PwError::other(format!("file watcher: {e}")))?;
        Ok(hub)
    }

    pub(crate) fn add(
        self: &Arc<Self>,
        spec: &WatchSpec,
        on_change: OnChange,
    ) -> Result<Box<dyn Watching>> {
        let canon =
            |p: &str| platform::canonicalize(Path::new(p)).map_err(|e| PwError::from(e).context(p));
        let tree = canon(&spec.tree)?;
        let mut git_dirs: Vec<PathBuf> = spec
            .git_dirs
            .iter()
            .filter_map(|g| canon(g).ok())
            .filter(|g| !g.starts_with(&tree))
            .collect();
        git_dirs.sort_by_key(|g| Reverse(g.as_os_str().len()));
        git_dirs.dedup();
        let ignored = Mutex::new(absolute(&tree, &spec.ignored));
        let root = Arc::new(Root {
            tree: tree.clone(),
            git_dirs: git_dirs.clone(),
            ignored,
            on_change,
            paths: Mutex::default(),
            active: AtomicBool::new(true),
            broken: AtomicBool::new(false),
            skip_noise: self.per_dir,
        });

        // Dispatch must not consume events while this root is still absent.
        // Lock order: roots (when needed), state, then root.paths.
        let mut roots = lock(&self.roots);
        let registered = if self.per_dir {
            self.register_dirs(&root, std::iter::once(tree).chain(git_dirs), true)
        } else {
            let mut wanted = vec![(tree, RecursiveMode::Recursive)];
            for g in git_dirs {
                let refs = g.join("refs");
                wanted.push((g, RecursiveMode::NonRecursive));
                if refs.is_dir() { wanted.push((refs, RecursiveMode::Recursive)); }
            }
            let mut st = lock(&self.state);
            let mut owned = lock(&root.paths);
            wanted.into_iter().try_for_each(|(path, mode)| {
                if !owned.contains(&path) {
                    st.add(&path, mode)?;
                    owned.insert(path);
                }
                Ok(())
            })
        };
        if let Err(e) = registered {
            self.release_paths(&root);
            return Err(e);
        }
        let others = roots.clone();
        roots.push(root.clone());
        drop(roots);
        if self.restarts {
            for r in others {
                (r.on_change)();
            }
        }
        Ok(Box::new(Guard {
            hub: self.clone(),
            root,
        }))
    }

    fn drop_root(&self, root: &Arc<Root>) {
        lock(&self.roots).retain(|r| !Arc::ptr_eq(r, root));
        self.release_paths(root);
        if self.restarts {
            let others = lock(&self.roots).clone();
            for r in others {
                (r.on_change)();
            }
        }
    }

    fn release_paths(&self, root: &Root) {
        let mut st = lock(&self.state);
        root.active.store(false, Ordering::Relaxed);
        let paths = std::mem::take(&mut *lock(&root.paths));
        for p in &paths {
            st.remove(p);
        }
    }

    /// Register before enumerating, for both initial trees and later folders.
    /// The state lock makes ownership, the unique OS-watch cap and removal
    /// atomic, even when dispatch retained a root that has since been dropped.
    fn register_dirs(&self, root: &Root, starts: impl IntoIterator<Item = PathBuf>, required_starts: bool) -> Result<()> {
        let mut st = lock(&self.state);
        if !root.active.load(Ordering::Relaxed) { return Ok(()); }
        let mut owned = lock(&root.paths);
        let mut todo: Vec<PathBuf> = starts.into_iter().collect();
        let required: HashSet<PathBuf> = if required_starts { todo.iter().cloned().collect() } else { HashSet::new() };
        todo.reverse();
        let mut seen = HashSet::new();
        while let Some(dir) = todo.pop() {
            if !seen.insert(dir.clone()) { continue; }
            if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
                if required.contains(&dir) { return Err(PwError::other(format!("required watch folder disappeared or is not a directory: {}", dir.display()))); }
                continue;
            }
            if !owned.contains(&dir) {
                if !st.paths.contains_key(&dir) && st.paths.len() >= self.max_dirs {
                    return Err(PwError::other("too many folders to watch"));
                }
                st.add(&dir, RecursiveMode::NonRecursive)?;
                owned.insert(dir.clone());
            }
            todo.extend(root.child_dirs(&dir));
        }
        Ok(())
    }

    /// Reconcile even an already owned directory: a duplicate parent event
    /// can reveal descendants without acquiring another reference to it.
    fn add_dir(&self, root: &Root, dir: &Path) {
        if self.register_dirs(root, [dir.to_path_buf()], false).is_err() {
            root.broken.store(true, Ordering::Relaxed);
        }
    }

    fn dispatch(&self, ev: notify::Result<Event>) {
        let roots = lock(&self.roots).clone();
        let ev = match ev {
            Ok(ev) => ev,
            // The backend lost track (e.g. an overflowing queue): anything
            // may have changed.
            Err(_) => {
                for r in &roots {
                    (r.on_change)();
                }
                return;
            }
        };
        if matches!(
            ev.kind,
            EventKind::Access(_)
                | EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))
        ) {
            return;
        }
        let rescan = ev.need_rescan();
        let new_dir = self.per_dir
            && matches!(
                ev.kind,
                EventKind::Create(CreateKind::Folder | CreateKind::Any)
                    | EventKind::Modify(ModifyKind::Name(
                        RenameMode::To | RenameMode::Both | RenameMode::Any
                    ))
            );
        for r in &roots {
            if !r.active.load(Ordering::Relaxed) { continue; }
            let mut hit = rescan;
            for p in &ev.paths {
                if r.classify(p) == Class::Relevant {
                    hit = true;
                    if new_dir {
                        self.add_dir(r, p);
                    }
                }
            }
            if hit && r.active.load(Ordering::Relaxed) {
                (r.on_change)();
            }
        }
    }
}

fn dispatch_loop(hub: Weak<Hub>, rx: mpsc::Receiver<notify::Result<Event>>) {
    for ev in rx {
        let Some(hub) = hub.upgrade() else { return };
        hub.dispatch(ev);
    }
}

/// Stops watching its checkout when dropped.
struct Guard {
    hub: Arc<Hub>,
    root: Arc<Root>,
}

impl Watching for Guard {
    fn healthy(&self) -> bool {
        !self.root.broken.load(Ordering::Relaxed)
    }

    fn complete(&self) -> bool {
        !self.root.skip_noise
    }

    fn set_ignored(&self, ignored: &[String]) {
        *lock(&self.root.ignored) = absolute(&self.root.tree, ignored);
    }
}

/// `rels` (relative to `tree`, `/`-separated, maybe ending in `/`) as paths.
fn absolute(tree: &Path, rels: &[String]) -> HashSet<PathBuf> {
    rels.iter()
        .map(|rel| tree.join(rel.trim_end_matches('/')))
        .collect()
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.hub.drop_root(&self.root);
    }
}

/// The process-wide hub, made on first use.
pub(super) fn watch(spec: &WatchSpec, on_change: OnChange) -> Result<Box<dyn Watching>> {
    static HUB: OnceLock<std::result::Result<Arc<Hub>, PwError>> = OnceLock::new();
    match HUB.get_or_init(|| Hub::new(None, MAX_DIRS)) {
        Ok(hub) => hub.add(spec, on_change),
        Err(e) => Err(e.clone()),
    }
}

/// Counts changes (tests).
#[cfg(test)]
pub(crate) fn counter() -> (Arc<std::sync::atomic::AtomicU64>, OnChange) {
    let n = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let m = n.clone();
    (
        n,
        Arc::new(move || {
            m.fetch_add(1, Ordering::SeqCst);
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use std::sync::atomic::AtomicU64;
    use std::time::{Duration, Instant};

    fn root(tree: &str, git_dirs: &[&str], ignored: &[&str]) -> Root {
        Root {
            tree: PathBuf::from(tree),
            git_dirs: git_dirs.iter().map(PathBuf::from).collect(),
            ignored: Mutex::new(ignored.iter().map(|i| Path::new(tree).join(i)).collect()),
            on_change: Arc::new(|| {}),
            paths: Mutex::default(),
            active: AtomicBool::new(true),
            broken: AtomicBool::new(false),
            skip_noise: true,
        }
    }

    #[test]
    fn a_whole_tree_watch_skips_only_what_git_ignores() {
        let mut r = root("/r", &[], &["node_modules"]);
        r.skip_noise = false;
        let c = |p: &str| r.classify(Path::new(p));
        assert_eq!(c("/r/node_modules/x/index.js"), Class::Ignored);
        assert_eq!(
            c("/r/target/debug/x"),
            Class::Relevant,
            "not ignored by git: git status shows it"
        );
    }

    #[test]
    fn only_changes_that_git_status_can_see_count() {
        let r = root(
            "/r",
            &["/m/.git/worktrees/w", "/m/.git"],
            &["dist", "notes.log"],
        );
        let c = |p: &str| r.classify(Path::new(p));
        assert_eq!(c("/r/src/a.rs"), Class::Relevant);
        assert_eq!(c("/r/.gitignore"), Class::Relevant);
        assert_eq!(c("/r/.git/index"), Class::Relevant);
        assert_eq!(c("/r/.git/HEAD"), Class::Relevant);
        assert_eq!(c("/r/.git/refs/heads/main"), Class::Relevant);
        assert_eq!(c("/r/.git/packed-refs"), Class::Relevant);
        assert_eq!(c("/r/.git/index.lock"), Class::Ignored);
        assert_eq!(c("/r/.git/refs/heads/main.lock"), Class::Ignored);
        assert_eq!(c("/r/.git/objects/ab/cdef"), Class::Ignored);
        assert_eq!(c("/r/.git/logs/HEAD"), Class::Ignored);
        assert_eq!(c("/r/node_modules/x/index.js"), Class::Ignored);
        assert_eq!(c("/r/crates/a/target/debug/x"), Class::Ignored);
        assert_eq!(c("/r/dist/app.js"), Class::Ignored, "git-ignored folder");
        assert_eq!(c("/r/notes.log"), Class::Ignored, "git-ignored file");
        assert_eq!(
            c("/r/sub/.git"),
            Class::Ignored,
            "a nested checkout's .git file"
        );
        // A linked worktree's own git folder and the repository's refs.
        assert_eq!(c("/m/.git/worktrees/w/HEAD"), Class::Relevant);
        assert_eq!(c("/m/.git/worktrees/w/index"), Class::Relevant);
        assert_eq!(c("/m/.git/refs/heads/feature"), Class::Relevant);
        assert_eq!(c("/m/.git/objects/12/34"), Class::Ignored);
        assert_eq!(c("/elsewhere/a.rs"), Class::Outside);
    }

    fn wait_for(n: &AtomicU64, at_least: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if n.load(Ordering::SeqCst) >= at_least {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Lets the backend deliver anything still in flight, then forgets it.
    fn settle(n: &AtomicU64) -> u64 {
        std::thread::sleep(Duration::from_millis(700));
        n.load(Ordering::SeqCst)
    }

    fn exercise(hub: &Arc<Hub>) {
        let dir = TempDir::new("watch");
        let tree = dir.path().join("w");
        std::fs::create_dir_all(tree.join("src")).unwrap();
        std::fs::create_dir_all(tree.join("node_modules/pkg")).unwrap();
        std::fs::create_dir_all(tree.join(".git/refs/heads")).unwrap();
        std::fs::create_dir_all(tree.join(".git/objects")).unwrap();
        let (n, on_change) = counter();
        let spec = WatchSpec {
            tree: tree.to_string_lossy().into_owned(),
            git_dirs: vec![],
            ignored: vec!["out/".into(), "node_modules/".into()],
        };
        let guard = hub.add(&spec, on_change).unwrap();
        assert!(guard.healthy());
        let base = settle(&n);

        std::fs::write(tree.join("node_modules/pkg/a.js"), "x").unwrap();
        std::fs::write(tree.join(".git/objects/blob"), "x").unwrap();
        std::fs::create_dir_all(tree.join("out")).unwrap();
        assert_eq!(
            settle(&n),
            base,
            "noise, git internals and ignored paths don't count"
        );

        std::fs::write(tree.join("src/a.rs"), "fn main() {}").unwrap();
        assert!(wait_for(&n, base + 1), "an edit counts");
        let base = settle(&n);
        std::fs::write(tree.join(".git/HEAD"), "ref: refs/heads/other\n").unwrap();
        assert!(wait_for(&n, base + 1), "a branch switch counts");
        // A folder that appears later is watched too.
        let base = settle(&n);
        let deeper = tree.join("src/new/deeper");
        std::fs::create_dir_all(&deeper).unwrap();
        if hub.per_dir {
            // Registration is asynchronous. A fixed sleep before the only
            // write cannot distinguish a late watch from a lost file event.
            // Keep missing nested watches visible as a separate failure.
            let deeper = platform::canonicalize(&deeper).unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            while !lock(&hub.state).paths.contains_key(&deeper) {
                assert!(guard.healthy(), "new folder watches stay healthy");
                assert!(Instant::now() < deadline, "new nested folder watch not registered before edit: {} (watched: {:?})", deeper.display(), lock(&hub.state).paths.keys().collect::<Vec<_>>());
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        assert!(guard.healthy(), "new folder watches stay healthy before the edit");
        let base = settle(&n).max(base);
        std::fs::write(tree.join("src/new/deeper/b.rs"), "x").unwrap();
        assert!(wait_for(&n, base + 1), "an edit in a new folder counts");

        drop(guard);
        let base = settle(&n);
        std::fs::write(tree.join("src/a.rs"), "changed again").unwrap();
        assert_eq!(settle(&n), base, "nothing after the watch is dropped");
        assert!(lock(&hub.state).paths.is_empty(), "every OS watch released");
    }

    #[test]
    fn a_tree_watch_reports_relevant_changes_only() {
        exercise(&Hub::new(Some(false), MAX_DIRS).unwrap());
    }

    #[test]
    fn folder_by_folder_watches_report_the_same() {
        exercise(&Hub::new(Some(true), MAX_DIRS).unwrap());
    }

    // Drop backend events so this proves registration ordering, independent
    // of whether a recursive backend happens to rescue a missed child event.
    fn quiet_hub(max_dirs: usize) -> Arc<Hub> {
        Arc::new(Hub {
            state: Mutex::new(State {
                watcher: notify::recommended_watcher(|_| {}).unwrap(),
                paths: HashMap::new(),
                before_watch: None,
            }),
            roots: Mutex::default(),
            per_dir: true,
            restarts: false,
            max_dirs,
        })
    }

    #[test]
    fn directories_created_during_watch_registration_are_watched() {
        for initial in [false, true] {
            let dir = TempDir::new("watch-registration-gap");
            let tree = platform::canonicalize(dir.path()).unwrap();
            let parent = if initial { tree.clone() } else { tree.join("new") };
            let deeper = parent.join("deeper");
            let deepest = deeper.join("deepest");
            let hub = quiet_hub(MAX_DIRS);
            let inject = |hub: &Hub| {
                let (parent, deeper, deepest) = (parent.clone(), deeper.clone(), deepest.clone());
                lock(&hub.state).before_watch = Some(Box::new(move |path| {
                    if path == parent { std::fs::create_dir_all(&deeper).unwrap(); }
                    if path == deeper { std::fs::create_dir_all(&deepest).unwrap(); }
                }));
            };
            let spec = WatchSpec { tree: tree.to_string_lossy().into_owned(), ..Default::default() };
            if initial { inject(&hub); }
            let guard = hub.add(&spec, Arc::new(|| {})).unwrap();
            if !initial {
                std::fs::create_dir(&parent).unwrap();
                inject(&hub);
                hub.add_dir(&lock(&hub.roots)[0], &parent);
            }
            assert!(guard.healthy());
            assert!(lock(&hub.state).paths.contains_key(&deeper), "initial={initial}: child created before parent watch activation must be discovered");
            assert!(lock(&hub.state).paths.contains_key(&deepest), "the same ordering holds at every depth");
            drop(guard);
            assert!(lock(&hub.state).paths.is_empty(), "all injected directory watches released");
        }
    }

    #[test]
    fn overlapping_roots_share_watches_without_spending_budget_twice() {
        let dir = TempDir::new("watch-overlap");
        let tree = platform::canonicalize(dir.path()).unwrap();
        let nested = tree.join("nested");
        let inner = nested.join("inner");
        std::fs::create_dir_all(&inner).unwrap();
        let hub = quiet_hub(4);
        let spec = |p: &Path| WatchSpec { tree: p.to_string_lossy().into_owned(), ..Default::default() };
        let first = hub.add(&spec(&tree), Arc::new(|| {})).unwrap();
        let stale = lock(&hub.roots)[0].clone();
        let second = hub.add(&spec(&nested), Arc::new(|| {})).unwrap();
        let second_root = lock(&hub.roots)[1].clone();
        let added = inner.join("added");
        std::fs::create_dir(&added).unwrap();
        hub.add_dir(&stale, &inner); // Reconcile an already owned parent.
        hub.add_dir(&second_root, &added); // OS budget is already full.
        hub.add_dir(&second_root, &inner); // Duplicate parent owns no extra ref.
        assert!(first.healthy() && second.healthy());
        assert_eq!(lock(&hub.state).paths.len(), 4);
        assert_eq!(lock(&hub.state).paths[&added], 2);
        drop(first);
        assert_eq!(lock(&hub.state).paths[&added], 1, "the second root retains coverage");
        let late = tree.join("late");
        std::fs::create_dir(&late).unwrap();
        hub.add_dir(&stale, &late);
        assert!(!lock(&hub.state).paths.contains_key(&late), "a stale dispatch cannot resurrect a removed root");
        drop(second);
        assert!(lock(&hub.state).paths.is_empty());
    }

    #[test]
    fn metadata_watches_preserve_internal_and_linked_worktree_refs() {
        let dir = TempDir::new("watch-git-policy");
        let base = platform::canonicalize(dir.path()).unwrap();
        let tree = base.join("work");
        let common = base.join("common.git");
        let linked = common.join("worktrees/linked");
        for path in [tree.join("src"), tree.join("ignored/deep"), tree.join("node_modules/pkg"), tree.join(".git/refs/ignored/deep"), tree.join(".git/refs/target/deep"), tree.join(".git/objects/no"), tree.join(".git/logs/no"), common.join("refs/node_modules/deep"), common.join("objects/no"), common.join("logs/no"), linked.join("logs/no")] {
            std::fs::create_dir_all(path).unwrap();
        }
        let hub = quiet_hub(MAX_DIRS);
        let spec = WatchSpec {
            tree: tree.to_string_lossy().into_owned(),
            git_dirs: vec![common.to_string_lossy().into_owned(), linked.to_string_lossy().into_owned()],
            ignored: vec!["ignored/".into(), ".git/refs/ignored/".into()],
        };
        let guard = hub.add(&spec, Arc::new(|| {})).unwrap();
        {
            let st = lock(&hub.state);
            for p in [tree.join("src"), tree.join(".git"), tree.join(".git/refs/ignored/deep"), tree.join(".git/refs/target/deep"), common.clone(), common.join("refs/node_modules/deep"), linked.clone()] {
                assert_eq!(st.paths.get(&p), Some(&1), "exactly one watch for {}", p.display());
            }
            for p in [tree.join("ignored"), tree.join("node_modules"), tree.join(".git/objects"), tree.join(".git/logs"), common.join("objects"), common.join("logs"), linked.join("logs")] {
                assert!(!st.paths.contains_key(&p), "excluded {}", p.display());
            }
        }
        drop(guard);
        assert!(lock(&hub.state).paths.is_empty());
    }

    #[test]
    fn dynamic_metadata_budget_exhaustion_is_unhealthy_and_releases_every_watch() {
        let dir = TempDir::new("watch-dynamic-limit");
        let tree = platform::canonicalize(dir.path()).unwrap();
        let hub = quiet_hub(2);
        let spec = WatchSpec { tree: tree.to_string_lossy().into_owned(), ..Default::default() };
        let guard = hub.add(&spec, Arc::new(|| {})).unwrap();
        std::fs::create_dir_all(tree.join(".git/refs/heads")).unwrap();
        let root = lock(&hub.roots)[0].clone();
        hub.add_dir(&root, &tree.join(".git"));
        assert!(!guard.healthy(), "the caller must fall back to polling");
        assert_eq!(lock(&hub.state).paths.len(), 2, "metadata never bypasses the unique OS-watch cap");
        drop(guard);
        assert!(lock(&hub.state).paths.is_empty());
    }

    #[test]
    fn failed_registration_rolls_back_only_its_own_shared_references() {
        let dir = TempDir::new("watch-register-failure");
        let tree = platform::canonicalize(dir.path()).unwrap();
        let nested = tree.join("nested");
        std::fs::create_dir(&nested).unwrap();
        let hub = quiet_hub(MAX_DIRS);
        let spec = |p: &Path| WatchSpec { tree: p.to_string_lossy().into_owned(), ..Default::default() };
        let first = hub.add(&spec(&tree), Arc::new(|| {})).unwrap();
        let vanished = nested.join("vanished");
        std::fs::create_dir(&vanished).unwrap();
        lock(&hub.state).before_watch = Some(Box::new(move |path| {
            if path == vanished { std::fs::remove_dir(&vanished).unwrap(); }
        }));
        assert!(hub.add(&spec(&nested), Arc::new(|| {})).is_err());
        assert!(first.healthy());
        assert_eq!(lock(&hub.state).paths.len(), 2);
        assert!(lock(&hub.state).paths.values().all(|n| *n == 1));
        drop(first);
        assert!(lock(&hub.state).paths.is_empty());
    }

    #[test]
    fn missing_required_initial_folders_fail_without_partial_coverage() {
        let dir = TempDir::new("watch-required-folders");
        let base = platform::canonicalize(dir.path()).unwrap();
        let tree = base.join("work");
        let git = base.join("admin");
        std::fs::create_dir(&tree).unwrap();
        std::fs::create_dir(&git).unwrap();
        let hub = quiet_hub(MAX_DIRS);
        let missing = git.clone();
        let registered_tree = tree.clone();
        lock(&hub.state).before_watch = Some(Box::new(move |path| {
            if path == registered_tree { std::fs::remove_dir(&missing).unwrap(); }
        }));
        let spec = WatchSpec { tree: tree.to_string_lossy().into_owned(), git_dirs: vec![git.to_string_lossy().into_owned()], ..Default::default() };
        assert!(hub.add(&spec, Arc::new(|| {})).is_err(), "a required git folder disappeared after canonicalization");
        assert!(lock(&hub.state).paths.is_empty());
        assert!(lock(&hub.roots).is_empty());
        lock(&hub.state).before_watch = None;
        let file = base.join("file");
        std::fs::write(&file, "not a checkout folder").unwrap();
        let spec = WatchSpec { tree: file.to_string_lossy().into_owned(), ..Default::default() };
        assert!(hub.add(&spec, Arc::new(|| {})).is_err());
        assert!(lock(&hub.state).paths.is_empty());
    }

    #[test]
    fn too_many_folders_fail_so_the_caller_polls() {
        let hub = Hub::new(Some(true), 3).unwrap();
        let dir = TempDir::new("watch-limit");
        for d in ["a", "b", "c", "d"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        let (_, on_change) = counter();
        let spec = WatchSpec {
            tree: dir.path().to_string_lossy().into_owned(),
            ..Default::default()
        };
        assert!(hub.add(&spec, on_change).is_err());
        assert!(
            lock(&hub.state).paths.is_empty(),
            "nothing left half-watched"
        );
    }
}
