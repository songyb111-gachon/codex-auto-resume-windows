//! Finish a purge even when the core that began it is gone. Directory
//! ownership never implies ownership of every file in config or logs.
use super::*;
use crate::event::Unreadable;
use crate::home::{OWNER, unreadable};
use std::io;

include!(concat!(env!("OUT_DIR"), "/purge.rs"));
purge!();

fn config(name: &str, size: u64) -> bool {
    matches!(
        name,
        "state.sqlite"
            | "state.sqlite-journal"
            | "state.sqlite-wal"
            | "state.sqlite-shm"
            | "state.sqlite.restoring"
            | "edition-left.txt"
            | "sign-in-left.txt"
            | "dashboard-place.txt"
            | "dashboard-place.tmp"
            | "settings.json"
            | "compatibility.json"
            | "compat-cache.json"
            | "failure-seen.json"
            | "status.json"
            | "power-action.json"
            | "split-chains.json"
            | "once-words.json"
            | "codex-layout.json"
            | "selfcheck.json"
            | "compat-advanced.json"
            | "compat-advanced.download.json"
            | "strings-cache.json"
            | "advanced-words-cache.json"
    ) || (name == "compatibility.json.unavailable" && size == 0)
        || beside_the_state(name)
        || backup(name)
        || temporary_or_aside(name, "settings.unreadable-", ".json")
        || [
            "settings.",
            "compatibility.",
            "compat-cache.",
            "failure-seen.",
            "status.",
            "power-action.",
            "split-chains.",
            "once-words.",
            "edition-left.",
            "codex-layout.",
            "selfcheck.",
        ]
        .iter()
        .any(|p| temporary_or_aside(name, p, ".tmp"))
        || ["reopen-after-update-", "update-unsaved-"]
            .iter()
            .any(|p| named(name, p, ".txt", pid))
        || ["strings-cache.", "advanced-words-cache."]
            .iter()
            .any(|p| named(name, p, ".tmp", pid))
}

pub(super) fn children(folder: &Folder) -> Answer<Vec<String>> {
    let mut names = Vec::new();
    folder
        .visit(None, |name| {
            if names.len() == 4096 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            names.push(name.to_owned());
            Ok(true)
        })
        .map_err(unreadable)?;
    Ok(names)
}

pub(super) fn retire(folder: &Folder, path: &Path) -> io::Result<()> {
    let proof = folder.evidence(path)?;
    folder.retire_member(path, &proof)
}

fn record(left: &mut Vec<Left>, path: PathBuf, link: bool) -> Answer<()> {
    if left.len() >= 4096 {
        return Err(Unreadable::Invalid);
    }
    left.push(Left { path, link });
    Ok(())
}

#[derive(Clone, Copy)]
enum Contents {
    Config,
    Logs,
    Requests,
    Accounts,
    Settings,
}

impl Contents {
    fn takes(self, name: &str, size: u64) -> bool {
        match self {
            Self::Logs => {
                log_name(name)
                    || matches!(
                        name,
                        "launcher.log" | "codex-start.log" | "unsupervised.txt"
                    )
            }
            Self::Config => config(name, size),
            Self::Requests => a_request(name),
            Self::Accounts | Self::Settings => true,
        }
    }
}

// Pin the marked directory throughout. Delete its marker only if all
// other contents went away. Never recurse by path through a link.
fn clean(parent: &Folder, name: &str, what: Contents, left: &mut Vec<Left>) -> Answer<()> {
    let path = Path::new(name);
    match Home::inspect(parent, path)? {
        None => return Ok(()),
        Some(Kind::Directory) => {}
        Some(other) => return record(left, parent.path().join(path), other == Kind::Link),
    }
    let id = parent.evidence(path).map_err(unreadable)?;
    let dir = parent.child_folder(path).map_err(unreadable)?;
    parent.check_entry(path, &id).map_err(unreadable)?;
    let marker = Path::new(OWNER);
    let marked = !matches!(what, Contents::Requests);
    if marked {
        match Home::inspect(&dir, marker)? {
            None => return Ok(()),
            Some(Kind::File(_)) => {
                dir.evidence(marker).map_err(unreadable)?;
            }
            Some(other) => return record(left, dir.path().join(marker), other == Kind::Link),
        }
    }
    for leaf in children(&dir)? {
        if leaf == OWNER {
            continue;
        }
        let child = Path::new(&leaf);
        let gone = match Home::inspect(&dir, child)? {
            Some(Kind::File(size)) if what.takes(&leaf, size) => retire(&dir, child),
            Some(Kind::Directory) if matches!(what, Contents::Accounts) => {
                crate::forward::retire_named(&dir, child)
            }
            Some(Kind::Directory) if matches!(what, Contents::Config) && leaf == "usage-checks" => {
                clean(&dir, &leaf, Contents::Requests, left)?;
                continue;
            }
            Some(Kind::Directory) if matches!(what, Contents::Config) && leaf == "advanced" => {
                clean(&dir, &leaf, Contents::Settings, left)?;
                continue;
            }
            Some(Kind::Link) => {
                let full = dir.path().join(child);
                if !left.iter().any(|one| one.path == full) {
                    record(left, full, true)?;
                }
                continue;
            }
            _ => continue,
        };
        if gone.is_err() {
            record(left, dir.path().join(child), false)?;
        }
    }
    if children(&dir)?.iter().any(|s| !marked || s != OWNER) {
        return Ok(());
    }
    if marked && retire(&dir, marker).is_err() {
        return record(left, dir.path().join(marker), false);
    }
    drop(dir);
    if parent.retire_member(path, &id).is_err() {
        record(left, parent.path().join(path), false)?;
    }
    Ok(())
}

pub fn purge(proof: &VerifiedHome<'_>, home: &Folder) -> Answer<Vec<Left>> {
    let mut left = everything(proof, home)?;
    for (name, what) in [
        ("config", Contents::Config),
        ("logs", Contents::Logs),
        ("accounts", Contents::Accounts),
    ] {
        if clean(home, name, what, &mut left).is_err() {
            record(&mut left, home.path().join(name), false)?;
        }
    }
    Ok(left)
}
