//! What a removal of everything takes beside the lists install.ps1 has: folders that
//! an installation of ours set aside under a name of its own. A real folder only,
//! never what a link leads to, and each one that stays is named.
use crate::event::{Answer, VerifiedHome};
use crate::home::{Data, Home, marked, staged_accounts, staged_approval};
use crate::output::{Location, Message};
use car_platform::deployment::{Folder, Kind};
use std::path::{Path, PathBuf};

mod entry;
pub(crate) use entry::unregister;
mod data;
pub use data::purge;
mod run;
pub use run::{Input, Route, retained};

fn token(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
/// `base`, or `base` as Folder::preserve renames it.
fn kept(name: &str, base: &str) -> bool {
    name.strip_prefix(base)
        .is_some_and(|tail| tail.is_empty() || tail.strip_prefix(".retained-").is_some_and(token))
}
/// The settings of the advanced edition as they were before a version came back,
/// and the copies an interrupted change of version left.
fn settings(name: &str) -> bool {
    name.strip_prefix("advanced.rust-")
        .is_some_and(|stamp| stamp.len() == 14 && stamp.bytes().all(|b| b.is_ascii_digit()))
        || kept(name, "advanced.migrating")
        || kept(name, "advanced.migrating.writing")
}
fn accounts(name: &str) -> bool {
    staged_accounts(name) || name.strip_prefix("accounts.retained-").is_some_and(token)
}

fn collect(home: &Folder) -> Answer<Vec<PathBuf>> {
    let mut found = Vec::new();
    Home::visit(home, None, &mut |name| {
        if accounts(name) {
            found.push(name.into());
        }
        found.len() < 4096
    })?;
    // Without its marker the folder is not proved ours, whatever it holds.
    if Home::inspect(home, Path::new("config"))? == Some(Kind::Directory)
        && marked(home, Data::Config)?
    {
        let config = Path::new("config");
        Home::visit(home, Some(config), &mut |name| {
            if settings(name) {
                found.push(config.join(name));
            }
            found.len() < 4096
        })?;
    }
    if found.len() >= 4096 {
        return Err(crate::event::Unreadable::Invalid);
    }
    Ok(found)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Left {
    pub path: PathBuf,
    pub link: bool,
}

/// Call before the markers go, and before saying that everything was removed.
/// An empty answer is the only one that allows that sentence.
pub fn everything(proof: &VerifiedHome<'_>, home: &Folder) -> Answer<Vec<Left>> {
    proof.check(home)?;
    let mut left = Vec::new();
    let mut notes = Vec::new();
    Home::visit(home, None, &mut |name| {
        if staged_approval(name) {
            notes.push(name.to_owned());
        }
        true
    })?;
    for note in notes {
        let _ = home.retire(Path::new(&note));
    }
    for name in collect(home)? {
        let link = match Home::inspect(home, &name)? {
            None => continue,
            // An ordinary file under such a name is none of these folders.
            Some(Kind::File(_)) => continue,
            Some(Kind::Link) => true,
            Some(Kind::Directory) => {
                if crate::forward::retire_named(home, &name).is_ok() {
                    continue;
                }
                false
            }
        };
        left.push(Left {
            path: home.path().join(name),
            link,
        });
    }
    Ok(left)
}

/// The folders that stay, as install.ps1 names the ones of its own list.
pub fn names(left: &[Left], out: &mut dyn FnMut(Message<'_>)) {
    for one in left {
        out(Message::Path(Location(&one.path.to_string_lossy())));
    }
    if left.iter().any(|one| one.link) {
        out(Message::LinkLeft);
    }
}

/// Whether a removal that keeps the data keeps a saved sign-in too, one that waits
/// for its deletion included.
pub fn saved_accounts(home: &Folder) -> Answer<bool> {
    let mut folders = vec![PathBuf::from("accounts")];
    folders.extend(
        collect(home)?
            .into_iter()
            .filter(|name| name.to_str().is_some_and(accounts)),
    );
    for folder in folders {
        if Home::inspect(home, &folder)? != Some(Kind::Directory) {
            continue;
        }
        let mut found: Answer<bool> = Ok(false);
        Home::visit(home, Some(&folder), &mut |name| {
            let sealed = Path::new(name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dat"));
            if sealed {
                found = Home::inspect(home, &folder.join(name))
                    .map(|kind| matches!(kind, Some(Kind::File(_))));
            }
            found == Ok(false)
        })?;
        if found? {
            return Ok(true);
        }
    }
    Ok(false)
}
