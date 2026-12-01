//! One profile bucket per deduplicated reply, using current project/account picks.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::accounts::{Accounts, DEFAULT};
use super::{report::{ModelUsage, Window}, Entry, UsageReport};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileUsage {
    pub id: String,
    pub name: String,
    /// Ambiguous use is counted once here, rather than in every profile.
    pub shared: Vec<String>,
    pub windows: [Window; 3],
    pub models: Vec<ModelUsage>,
}

#[derive(Default)]
pub(super) struct Owners {
    pub accounts: BTreeSet<(String, String)>,
    pub folders: BTreeSet<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Bucket {
    profiles: BTreeSet<String>,
    unassigned: bool,
}

struct Attribution<'a> {
    accounts: &'a Accounts,
    roots: BTreeSet<String>,
}

impl Attribution<'_> {
    fn bucket(&self, owners: &Owners) -> Bucket {
        let mut bucket = Bucket::default();
        let mut matched_project = false;
        for cwd in &owners.folders {
            // A nested project wins over its parent's assignment. Component
            // matching keeps /work/app from accidentally matching /work/apple.
            let Some(project) = self.roots.iter().filter(|p| Path::new(cwd).starts_with(Path::new(p)))
                .max_by_key(|p| Path::new(p).components().count()) else { continue };
            matched_project = true;
            match self.accounts.project_profiles.get(project).filter(|id| self.accounts.profile(id).is_some()) {
                Some(id) => { bucket.profiles.insert(id.clone()); }
                None => bucket.unassigned = true,
            }
        }
        if matched_project { return bucket; }
        for (kind, id) in &owners.accounts {
            let mut matched = false;
            for profile in &self.accounts.profiles {
                // Omitted, Default and invalid picks all mean the tool's own
                // login, consistently with Accounts::resolve_slot.
                let selected = profile.picks.get(kind)
                    .filter(|pick| self.accounts.get(pick).is_some_and(|a| a.kind == *kind))
                    .map(String::as_str).unwrap_or(DEFAULT);
                if selected == id {
                    bucket.profiles.insert(profile.id.clone());
                    matched = true;
                }
            }
            bucket.unassigned |= !matched;
        }
        if bucket.profiles.is_empty() { bucket.unassigned = true; }
        bucket
    }

    fn describe(&self, bucket: Bucket, report: UsageReport) -> ProfileUsage {
        let names: Vec<String> = bucket.profiles.iter().filter_map(|id| self.accounts.profile(id).map(|p| p.name.clone())).collect();
        let (id, name, shared) = match (names.len(), bucket.unassigned) {
            (0, _) => ("unassigned".into(), "No profile".into(), vec![]),
            (1, false) => (format!("profile:{}", bucket.profiles.first().unwrap()), names[0].clone(), vec![]),
            _ => {
                let mut shared = names;
                if bucket.unassigned { shared.push("No profile".into()); }
                (format!("shared:{}:{}", bucket.profiles.into_iter().collect::<Vec<_>>().join("+"), bucket.unassigned), "Shared profiles".into(), shared)
            }
        };
        ProfileUsage { id, name, shared, windows: report.windows, models: report.models }
    }
}

pub(super) fn group(entries: BTreeMap<String, Entry>, owners: BTreeMap<String, Owners>, accounts: &Accounts, projects: &[String], now: u64) -> Vec<ProfileUsage> {
    let mut roots: BTreeSet<String> = projects.iter().cloned().collect();
    roots.extend(accounts.known_projects());
    let attribution = Attribution { accounts, roots };
    let mut grouped: BTreeMap<Bucket, Vec<Entry>> = BTreeMap::new();
    for (key, entry) in entries {
        let bucket = owners.get(&key).map(|o| attribution.bucket(o)).unwrap_or_else(|| Bucket { unassigned: true, ..Default::default() });
        grouped.entry(bucket).or_default().push(entry);
    }
    grouped.into_iter().filter_map(|(bucket, entries)| {
        let report = UsageReport::from_entries(entries, now);
        (report.windows[2].tokens.total() > 0).then(|| attribution.describe(bucket, report))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{Account, Profile};

    fn profiles() -> Accounts {
        let mut accounts = Accounts::default();
        accounts.accounts.push(Account { id: "claude-work".into(), kind: "claude".into(), ..Default::default() });
        accounts.accounts.push(Account { id: "claude-alias".into(), kind: "claude".into(), ..Default::default() });
        accounts.profiles = vec![
            Profile { id: "work".into(), name: "Work".into(), picks: [("claude".into(), "claude-work".into())].into(), ..Default::default() },
            Profile { id: "personal".into(), name: "Personal".into(), picks: [("claude".into(), "claude-alias".into())].into(), ..Default::default() },
        ];
        accounts.project_profiles = [("/work/app".into(), "work".into()), ("/work/app/nested".into(), "personal".into())].into();
        accounts
    }

    fn owners(kind: &str, id: &str, cwd: Option<&str>) -> Owners {
        Owners { accounts: [(kind.into(), id.into())].into(), folders: cwd.into_iter().map(String::from).collect() }
    }

    #[test]
    fn projects_disambiguate_shared_defaults_and_nested_or_unassigned_projects() {
        let accounts = profiles();
        let map = Attribution { accounts: &accounts, roots: accounts.known_projects().into_iter().chain(["/work/app/other".into()]).collect() };
        let key = |folder| map.bucket(&owners("codex", DEFAULT, folder));
        assert_eq!(key(Some("/work/app/src")).profiles, ["work".into()].into());
        assert_eq!(key(Some("/work/app/nested/src")).profiles, ["personal".into()].into());
        assert!(key(Some("/work/app/other/src")).unassigned);
        assert!(key(Some("/work/apple/src")).profiles.len() == 2, "a sibling prefix must not inherit app's project");
        assert_eq!(key(None).profiles.len(), 2, "omitted Codex picks both mean Default, so no project is ambiguous");
    }

    #[test]
    fn shared_aliases_and_invalid_or_unassigned_picks_are_explicit() {
        let mut accounts = profiles();
        let alias = Owners { accounts: [("claude".into(), "claude-work".into()), ("claude".into(), "claude-alias".into())].into(), folders: BTreeSet::new() };
        let map = Attribution { accounts: &accounts, roots: BTreeSet::new() };
        assert_eq!(map.bucket(&alias).profiles.len(), 2, "copied logs or canonical aliases are not assigned arbitrarily");
        assert!(map.bucket(&owners("claude", "unmapped", None)).unassigned);
        accounts.profiles[0].picks.insert("codex".into(), "removed-account".into());
        let map = Attribution { accounts: &accounts, roots: BTreeSet::new() };
        assert_eq!(map.bucket(&owners("codex", DEFAULT, None)).profiles.len(), 2, "an invalid pick resolves to Default too");
    }
}
