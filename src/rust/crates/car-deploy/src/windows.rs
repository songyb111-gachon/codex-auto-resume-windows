//! One bounded observation for Get-Owned*Process and Get-InstallationHolder.
//! A program running from a path is evidence of use. No inference about open
//! documents or DLL handles can be made from an image path.
use crate::event::{Answer, Identity, Role, Unreadable, VerifiedHome};
use crate::home::{canonical, inside, unreadable};
use car_platform::deployment::{self, MAX_PROGRAMS, Program};
use car_platform::startup::bundled_runtime_name;
use std::collections::BTreeMap;
use std::path::Path;

mod holders;
pub(crate) mod protocol {
    include!(concat!(env!("OUT_DIR"), "/dashboard.rs"));
    dashboard!();
}
mod watcher;
pub use watcher::*;
mod launcher;
pub use launcher::*;
mod dashboard;
pub(crate) mod grammar;
pub use dashboard::*;
pub use holders::*;

const HOST: &str = "CodexAutoResume.exe";
const PROGRAM: &str = "codex-auto-resume.exe";
const DASHBOARD: &str = "CodexAutoResumeSettings.exe";
const LAUNCHER: &str = "codex-auto-resume-mcp.exe";

pub trait Catalog {
    fn programs(&self) -> Answer<Vec<Program>>;
}
pub struct System;
impl Catalog for System {
    fn programs(&self) -> Answer<Vec<Program>> {
        deployment::programs().map_err(unreadable)
    }
}

#[derive(Clone, Copy)]
pub struct Search<'a> {
    pub installer: u32,
    pub starter: Option<u32>,
    /// The caller has already selected the specific owned cache root.
    pub cache: Option<&'a Path>,
}

struct Row {
    pid: u32,
    created: Option<u64>,
    name: String,
    displayed: String,
    image: Option<String>,
    withheld: bool,
    owned: bool,
    host: bool,
    launcher: bool,
    runtime: bool,
    spared: bool,
}
impl Row {
    fn identity(&self) -> Answer<Identity> {
        let created = self.created.ok_or(Unreadable::Denied)?;
        Ok(Identity {
            pid: self.pid,
            created,
        })
    }
    fn dashboard(&self) -> bool {
        self.name.eq_ignore_ascii_case(DASHBOARD)
    }
    fn possible_watcher(&self) -> bool {
        self.name.eq_ignore_ascii_case(HOST) || bundled_runtime_name(&self.name)
    }
    fn relevant(&self, role: Role) -> bool {
        match role {
            // The mutex answers for a watcher that runs in a Python (watcher_ended).
            Role::Watcher => self.name.eq_ignore_ascii_case(HOST),
            Role::Dashboard => self.dashboard(),
            Role::Plugin => self.name.eq_ignore_ascii_case(LAUNCHER),
            Role::Holder => {
                self.possible_watcher()
                    || self.dashboard()
                    || self.name.eq_ignore_ascii_case(LAUNCHER)
            }
        }
    }
}

fn ours(name: &str) -> bool {
    [HOST, DASHBOARD, LAUNCHER]
        .iter()
        .any(|each| name.eq_ignore_ascii_case(each))
        || bundled_runtime_name(name)
}

pub struct Observation<'a> {
    home: &'a VerifiedHome<'a>,
    rows: Vec<Row>,
    installer: u32,
    starter: Option<u32>,
}

pub fn observe<'a>(
    home: &'a VerifiedHome<'a>,
    catalog: &dyn Catalog,
    search: Search,
) -> Answer<Observation<'a>> {
    let list = catalog.programs()?;
    if list.len() > MAX_PROGRAMS {
        return Err(Unreadable::Invalid);
    }
    let cache = search.cache.map(canonical).transpose()?;
    let bin = format!(r"{}\app\bin", home.root);
    let runtime = format!(r"{}\runtime", home.root);
    let runtimes = format!(r"{}\runtimes", home.root);
    let mut rows = Vec::<Row>::with_capacity(list.len());
    let mut children = BTreeMap::<u32, Vec<usize>>::new();
    let mut roots = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for program in list {
        if program.pid == 0 || !seen.insert(program.pid) {
            return Err(Unreadable::Changed);
        }
        let index = rows.len();
        let name = program.name;
        let mut row = Row {
            pid: program.pid,
            created: program.created.filter(|&v| v != 0),
            name,
            displayed: String::new(),
            image: None,
            withheld: program.withheld,
            owned: false,
            host: false,
            launcher: false,
            runtime: false,
            spared: false,
        };
        let mut related = true;
        if let Some(path) = program.image.filter(|s| !s.trim().is_empty()) {
            row.displayed = path;
            let path = &row.displayed;
            let path = Path::new(path);
            // The list may name an earlier program with this number, whose parent it is then, or the name the
            // file had before it was moved aside. What runs now is what its image says.
            let named = path.file_name().and_then(|n| n.to_str());
            if let Some(named) = named.filter(|n| !n.eq_ignore_ascii_case(&row.name)) {
                related = false;
                if ours(named) || !ours(&row.name) {
                    row.name = named.to_owned();
                }
            }
            // Avoid opening unrelated paths (including network images).
            let spelling = car_platform::paths::normcase(path.to_str().ok_or(Unreadable::Invalid)?);
            let near = |spelling: &str| {
                inside(spelling, &home.root)
                    || cache.as_ref().is_some_and(|root| inside(spelling, root))
            };
            // A program started by a short name (RUNNER~1) keeps it: only the disk knows whose it is then.
            let short =
                spelling.contains('~') && spelling.chars().take(3).eq(home.root.chars().take(3));
            let image = if near(&spelling) {
                canonical(path)?
            } else if short {
                canonical(path).unwrap_or(spelling)
            } else {
                spelling
            };
            row.owned = inside(&image, &home.root);
            row.host = row.name.eq_ignore_ascii_case(HOST) && inside(&image, &bin);
            row.launcher = row.name.eq_ignore_ascii_case(LAUNCHER)
                && (row.owned || cache.as_ref().is_some_and(|root| inside(&image, root)));
            row.runtime = bundled_runtime_name(&row.name)
                && (inside(&image, &runtime) || inside(&image, &runtimes));
            row.spared = (row.host || row.launcher) && row.created.is_some();
            if row.spared {
                roots.push(index);
            }
            row.image = Some(image);
        }
        if related {
            children.entry(program.parent).or_default().push(index);
        }
        rows.push(row);
    }

    // Visit each edge at most once. A reused parent PID, ambiguous birth
    // order or unreadable time never exempts a holder.
    while let Some(parent) = roots.pop() {
        let Some(descendants) = children.remove(&rows[parent].pid) else {
            continue;
        };
        for child in descendants {
            if !rows[child].spared
                && rows[parent]
                    .created
                    .zip(rows[child].created)
                    .is_some_and(|(a, b)| a < b)
            {
                rows[child].spared = true;
                roots.push(child);
            }
        }
    }
    Ok(Observation {
        home,
        rows,
        installer: search.installer,
        starter: search.starter,
    })
}

impl Observation<'_> {
    fn hides(&self) -> bool {
        self.rows.iter().any(|row| {
            row.image.is_none()
                && !row.withheld
                && (ours(&row.name) || row.name.eq_ignore_ascii_case(PROGRAM))
        })
    }

    pub fn still_running(&self, who: Identity) -> Answer<bool> {
        match self.rows.iter().find(|r| r.pid == who.pid) {
            None => Ok(false),
            // Its number is another account's now: whatever this one started, it can look at.
            Some(row) if row.withheld => Ok(false),
            Some(row) => Ok(row.identity()? == who),
        }
    }

    /// A runtime is only a possible watcher. The installed engine must
    /// confirm its role, and it is never automatically spared as a host. A Python
    /// whose path Windows withholds is some other account's, and no evidence:
    /// the mutex and the renames themselves still stand between it and our trees.
    pub fn runtime_candidates(&self) -> Answer<Vec<Identity>> {
        self.rows
            .iter()
            .filter(|r| r.runtime)
            .map(Row::identity)
            .collect()
    }

    pub fn occupants(&self, role: Role) -> Answer<Vec<Identity>> {
        let mut result = Vec::new();
        for row in &self.rows {
            if row.pid == self.installer
                || (role == Role::Dashboard && self.starter == Some(row.pid))
                || (role == Role::Holder && row.spared)
            {
                continue;
            }
            // Another account's copy of the product is neither in this home nor under this account's lock. What
            // else might hold a tree is met by the rename itself.
            if row.image.is_none() && !row.withheld && row.relevant(role) {
                return Err(Unreadable::Denied);
            }
            let selected = match role {
                Role::Watcher => row.host,
                Role::Dashboard => row.dashboard() && row.owned,
                Role::Plugin => row.launcher,
                Role::Holder => row.owned,
            };
            if selected {
                result.push(row.identity()?);
            }
        }
        Ok(result)
    }

    /// Unlike the removal wait, a specific image query has no exemptions.
    pub fn running_from(&self, file: &Path) -> Answer<Vec<Identity>> {
        let path = canonical(file)?;
        if !inside(&path, &self.home.root) {
            return Err(Unreadable::Invalid);
        }
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(Unreadable::Invalid)?;
        let mut result = Vec::new();
        for row in &self.rows {
            if row.image.is_none() && !row.withheld && row.name.eq_ignore_ascii_case(name) {
                if bundled_runtime_name(name) {
                    continue;
                }
                return Err(Unreadable::Denied);
            }
            if row.image.as_ref() == Some(&path) {
                result.push(row.identity()?);
            }
        }
        Ok(result)
    }
}

/// The same two root files checked by Get-UninstallBlocker. Probe only,
/// with no write, truncation, launch or attempt to release a holder.
pub fn root_files(
    proof: &VerifiedHome,
    folder: &deployment::Folder,
) -> Answer<[(crate::records::backup::RootFile, deployment::FileUse); 2]> {
    use crate::records::backup::RootFile;
    proof.check(folder)?;
    let probe = |file: RootFile| {
        folder
            .file_use(Path::new(file.name()))
            .map(|state| (file, state))
            .map_err(unreadable)
    };
    Ok([probe(RootFile::Dashboard)?, probe(RootFile::Icon)?])
}

/// A read-only resource inventory is independent of the image-path search.
/// A process can hold a file even if its own program is outside this home.
pub trait FileHolders {
    fn users(&self, path: &str) -> Answer<Vec<Identity>>;
}

impl FileHolders for System {
    fn users(&self, path: &str) -> Answer<Vec<Identity>> {
        // A scripted process list cannot describe open resources. Never
        // supplement a test inventory with a call on the real machine.
        if car_platform::realworld::stand_in_processes().is_some() {
            return Err(Unreadable::Denied);
        }
        // The platform limits the answer to 1024 entries and three retries.
        let users =
            car_platform::inventory::resource_users(&[path]).map_err(|_| Unreadable::Invalid)?;
        Ok(users
            .into_iter()
            .map(|user| Identity {
                pid: user.pid,
                created: user.created,
            })
            .collect())
    }
}

impl Observation<'_> {
    /// Missing file, no holders, and an incomplete or stale observation are
    /// distinct. This cannot authorize a close or replace the exclusive probe.
    pub fn file_holders(
        &self,
        child: &Path,
        catalog: &dyn FileHolders,
    ) -> Answer<Option<Vec<Identity>>> {
        let home = self.home.home.ok_or(Unreadable::Invalid)?;
        match home.inspect(child)? {
            None => return Ok(None),
            Some(deployment::Kind::File(_)) => {}
            _ => return Err(Unreadable::Invalid),
        }
        let path = canonical(&home.root().join(child))?;
        if !inside(&path, &self.home.root) {
            return Err(Unreadable::Invalid);
        }
        let list = catalog.users(&path)?;
        if list.len() > 1024 {
            return Err(Unreadable::Invalid);
        }
        let mut seen = std::collections::BTreeSet::new();
        for who in &list {
            if !seen.insert(who.pid) || !self.still_running(*who)? {
                return Err(Unreadable::Changed);
            }
        }
        Ok(Some(list))
    }
}
