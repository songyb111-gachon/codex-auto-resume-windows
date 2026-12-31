use super::*;
use crate::output::{Progress, Step};
use crate::records::backup::{Aside, Item, Purpose, SETTINGS_BACKUP};
use crate::records::journal::Tree;
use car_platform::deployment::Evidence;
use std::io;

#[derive(Default)]
pub(super) struct Originals {
    // Only the two journal trees and the two root files may be moved.
    pub(super) moved: Vec<(String, Evidence)>,
    pub(super) roots: Vec<(RootFile, Option<Evidence>)>,
    pub(super) installed: Vec<(&'static str, Evidence)>,
    pub(super) settings: Option<Evidence>,
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        home::unreadable(error).into()
    }
}

impl Run<'_> {
    // The journal gate ran on entry. Preserve any name selected by this
    // transaction and never sweep an only remaining copy.
    /// Program trees a run of another place or another owner kept under a name that says no time. Beside a whole
    /// installation nothing needs them.
    fn sweep_kept(&self) {
        let mut names = Vec::new();
        let _ = self.home.visit(None, |name| {
            if kept_tree(name) {
                names.push(name.to_owned());
            }
            Ok(true)
        });
        for name in names {
            let path = Path::new(&name);
            if let Ok(proof @ Evidence::Folder(..)) = self.home.evidence(path) {
                let _ = self.retire_tree(path, &proof);
            }
        }
    }

    pub(super) fn sweep(&self, directories: bool) -> Result<()> {
        if directories && self.store.journal()?.is_some() {
            return Err(Fault::Damaged.into());
        }
        if directories {
            if version(self.home).is_none() || home::payload(self.home) != Ok(true) {
                return Ok(());
            }
            self.sweep_kept();
        }
        for aside in &self.intent().inventory.asides {
            let Some(item) = aside.stale(self.intent().stamp) else {
                continue;
            };
            if matches!(item, Item::Tree(_)) != directories {
                continue;
            }
            let name = aside.name();
            let path = Path::new(&name);
            let Ok(current) = self.home.evidence(Path::new(item.name())) else {
                continue;
            };
            let Ok(saved) = self.home.evidence(path) else {
                continue;
            };
            if current.directory() != directories || saved.directory() != directories {
                continue;
            }
            if directories {
                let _ = self.retire_tree(path, &saved);
            } else {
                let _ = self.home.retire_member(path, &saved);
            }
        }
        Ok(())
    }

    pub(super) fn originals(&mut self, plan: Option<&Journal>) -> Result<()> {
        for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
            let path = Path::new(file.name());
            let original = self.intent().inventory.original(file);
            let proof = original.map(|_| self.home.evidence(path)).transpose()?;
            match &proof {
                Some(Evidence::File { size, .. }) if Some(*size) == original => {}
                None if self.home.inspect(path)?.is_none() => {}
                _ => return Err(Unreadable::Changed.into()),
            }
            self.originals.roots.push((file, proof));
        }
        // Prove all names before the first move, including absent originals.
        for tree in [Tree::App, Tree::Runtime] {
            let path = Path::new(tree.name());
            if let Some(plan) = plan
                && plan.trees().contains(&tree)
            {
                let name = plan.aside(tree);
                let proof = self.home.evidence(path)?;
                if !proof.directory() || self.home.inspect(Path::new(&name))?.is_some() {
                    return Err(Unreadable::Changed.into());
                }
                self.originals.moved.push((name, proof));
            } else if self.home.inspect(path)?.is_some() {
                return Err(Unreadable::Changed.into());
            }
        }
        Ok(())
    }

    pub(super) fn move_trees(&self, plan: &Journal) -> Result<()> {
        if self.originals.moved.len() != plan.trees().len() {
            return Err(Fault::Damaged.into());
        }
        for (tree, (aside, proof)) in plan.trees().iter().zip(&self.originals.moved) {
            if plan.aside(*tree) != *aside {
                return Err(Fault::Damaged.into());
            }
            self.home
                .move_sibling(Path::new(tree.name()), Path::new(aside), proof)?;
            #[cfg(test)]
            crate::points::at("moved", tree.name())?;
        }
        Ok(())
    }

    pub(super) fn copy_trees(&mut self, out: &mut dyn Output) -> Result<()> {
        let mut trees = Vec::new();
        let mut total = 0;
        for tree in [Tree::App, Tree::Runtime] {
            let path = Path::new(tree.name());
            let to = self.home.create_folder(path)?;
            #[cfg(test)]
            crate::points::at("folder", tree.name())?;
            if tree == Tree::App {
                self.home.write(records::TAG, &[], false)?;
            }
            let from = self.archive.child_folder(path)?;
            let members = from.members()?;
            total += members
                .iter()
                .filter(|(_, entry)| !entry.directory())
                .count() as i32;
            trees.push((from, to, members));
        }
        for (from, to, members) in &trees {
            for (path, proof) in members.iter().filter(|(_, p)| p.directory()) {
                from.check_entry(path, proof)?;
                to.create_folder(path)?;
                #[cfg(test)]
                crate::points::at("directory", &path.to_string_lossy())?;
                from.check_entry(path, proof)?;
            }
        }
        let mut progress = Progress::default();
        let mut copied = 0;
        for (from, to, members) in &trees {
            for (path, proof) in members.iter().filter(|(_, p)| !p.directory()) {
                #[cfg(test)]
                crate::points::at("copy", &path.to_string_lossy())?;
                to.copy_member(from, path, proof, None)?;
                #[cfg(test)]
                crate::points::at("file", &path.to_string_lossy())?;
                copied += 1;
                if let Some(m) =
                    progress.count(self.request.display().progress, Step::Files, copied, total)
                {
                    say(out, m);
                }
            }
        }
        #[cfg(test)]
        crate::points::at("copied", "")?;
        if let Some(path) = home::missing_watcher(self.home)? {
            lines(
                out,
                [
                    M::Incomplete(leaf(path), Detail("it was copied into place")),
                    M::Unsigned,
                    M::SigningLink,
                ]
                .map(M::line),
            );
            let reason = M::IncompleteCopy(Location(path)).line();
            return Err(self.copy_error(out, &reason.text));
        }
        for name in [home::REQUIRED[1], home::REQUIRED[2], CORE] {
            if !matches!(self.home.inspect(Path::new(name))?, Some(Kind::File(1..))) {
                return Err(self.copy_error(out, &M::Payload(Location(name)).line().text));
            }
        }
        if self.home.inspect(Path::new(home::PACKAGE))? != Some(Kind::Directory) {
            return Err(self.copy_error(out, &M::MissingPackage.line().text));
        }
        if version(self.home).as_ref() != Some(&self.target.version)
            || edition(self.home)? != self.target.edition
        {
            return Err(Unreadable::Changed.into());
        }
        for name in home::REQUIRED[..4].iter().chain(home::WATCHER.iter()) {
            let proof = self.home.evidence(Path::new(name))?;
            self.originals.installed.push((name, proof));
        }
        Ok(())
    }

    /// Keep the system fault for recovery. Report the same failure boundary
    /// as the script without claiming that a rollback has already happened.
    pub(super) fn report_fault(&self, fault: Fault, out: &mut dyn Output) {
        if self.recovery() == Recovery::UndoCopy {
            let cause = match fault {
                Fault::Unreadable(Unreadable::System(code)) if code != 0 => {
                    Some(io::Error::from_raw_os_error(code))
                }
                Fault::Unreadable(Unreadable::Denied) => {
                    Some(io::Error::from_raw_os_error(5)) // ERROR_ACCESS_DENIED
                }
                _ => None,
            };
            if let Some(error) = cause {
                self.copy_error(out, &car_platform::win::reason(&error));
                return;
            }
        }
        say(out, M::RetrySetup);
    }

    fn copy_error(&self, out: &mut dyn Output, reason: &str) -> Stop {
        say(out, M::ReplaceError(Detail(reason)));
        if !self.upgrade() {
            return failed(out, F::CopyFirst);
        }
        Stop::new(Some(Recovery::UndoCopy), None)
    }

    pub(super) fn confirm_files(&self) -> Result<()> {
        for (name, proof) in &self.originals.installed {
            match self.home.check_entry(Path::new(name), proof) {
                // The setup of the new version writes the icon of its own program folder over the one from the archive.
                Err(_) if *name == RootFile::Icon.name() && self.own_icon()? => {}
                answer => answer?,
            }
        }
        Ok(())
    }

    fn own_icon(&self) -> Result<bool> {
        let icon = RootFile::Icon;
        let read = |folder: &Folder, name: &str| folder.read(name, icon.limit());
        let Some((here, _)) = read(self.home, icon.name())? else {
            return Ok(false);
        };
        for name in [icon.name(), r"app\assets\codex-auto-resume.ico"] {
            if read(self.archive, name)?.is_some_and(|(there, _)| there == here) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn confirm_root(&self, file: RootFile) -> Result<Option<Evidence>> {
        let path = Path::new(file.name());
        let (_, expected) = self
            .originals
            .roots
            .iter()
            .find(|(key, _)| *key == file)
            .ok_or(Fault::Damaged)?;
        if let Some(proof) = expected {
            self.home.check_entry(path, proof)?;
        } else if self.home.inspect(path)?.is_some() {
            return Err(Unreadable::Changed.into());
        }
        Ok(expected.clone())
    }

    pub(super) fn replace_root(&mut self, file: RootFile, out: &mut dyn Output) -> Result<()> {
        let path = Path::new(file.name());
        let source = self.archive.evidence(path)?;
        let old = self.confirm_root(file)?;
        let copy = |original| self.home.copy_member(self.archive, path, &source, original);
        let replaced = match copy(old.as_ref()) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && old.is_some() => {
                let aside =
                    Aside::new(Item::File(file), self.intent().stamp, Purpose::Original)?.name();
                let original = old.clone().ok_or(Fault::Damaged)?;
                self.home.move_sibling(path, Path::new(&aside), &original)?;
                #[cfg(test)]
                crate::points::at("moved", file.name())?;
                self.originals.moved.push((aside, original));
                copy(None)
            }
            answer => answer,
        };
        let proof = replaced.map_err(|e| {
            failed(
                out,
                F::RootReplacement(Name(file.name()), Detail(&e.to_string())),
            )
        })?;
        self.originals.installed.push((file.name(), proof));
        #[cfg(test)]
        crate::points::at("replaced", file.name())?;
        Ok(())
    }

    pub(super) fn remember_settings(&mut self) -> Result<()> {
        if self.record.progress.migration.settings {
            self.originals.settings = Some(self.home.evidence(Path::new(SETTINGS_BACKUP))?);
        }
        Ok(())
    }

    pub(super) fn retire_tree(&self, name: &Path, expected: &Evidence) -> io::Result<()> {
        let tree = self.home.child_folder(name)?;
        self.home.check_entry(name, expected)?;
        let members = tree.members()?;
        retire_members(self.home, tree, members, name, expected)
    }

    pub(super) fn cleanup(&self, out: &mut dyn Output) -> Result<()> {
        self.confirm_files()?;
        self.store.retire_journal()?;
        let mut busy = false;
        for (name, proof) in &self.originals.moved {
            let path = Path::new(name);
            if proof.directory() {
                busy |= self.retire_tree(path, proof).is_err();
                #[cfg(test)]
                crate::points::at("swept", name)?;
            } else if self.home.check_entry(path, proof).is_ok() {
                let _ = self.home.retire(path);
            }
        }
        for (file, proof) in &self.originals.roots {
            if proof.is_none() || (*file == RootFile::Uninstaller && self.uninstaller.is_none()) {
                continue;
            }
            // Only the journal and the pending line decide anything. A copy
            // that is held now is removed by the next run (leftovers).
            let _ = Records::retire(self.home, &file.backup());
        }
        if let Some(proof) = &self.originals.settings {
            let _ = self.retire_tree(Path::new(SETTINGS_BACKUP), proof);
        }
        if self.legacy {
            say(out, if busy { M::RuntimeBusy } else { M::RuntimeGone });
        }
        Ok(())
    }
}

fn retire_members(
    home: &Folder,
    tree: Folder,
    members: Vec<(std::path::PathBuf, Evidence)>,
    name: &Path,
    expected: &Evidence,
) -> io::Result<()> {
    // Use precisely the checked inventory. Never walk the tree again.
    for (path, proof) in members.into_iter().rev() {
        tree.retire_member(&path, &proof)?;
        #[cfg(test)]
        crate::points::at("retired member", &path.to_string_lossy()).unwrap();
    }
    drop(tree);
    home.retire_member(name, expected)?;
    #[cfg(test)]
    crate::points::at("retired tree", &name.to_string_lossy()).unwrap();
    Ok(())
}

/// A folder of ours by its name alone, once no record speaks of it. Never a link.
pub(crate) fn retire_named(home: &Folder, name: &Path) -> io::Result<()> {
    let expected = home.evidence(name)?;
    if !expected.directory() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let tree = home.child_folder(name)?;
    home.check_entry(name, &expected)?;
    let members = tree.members()?;
    retire_members(home, tree, members, name, &expected)
}

/// The copies a finished update could not remove. The caller has found neither a
/// record nor the old layout that would still need them.
pub(super) fn leftovers(home: &Folder) {
    for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
        let copy = file.backup();
        let copy = Path::new(&copy);
        if home.retire(copy).is_err() {
            let _ = home.preserve(copy);
        }
    }
    let copy = Path::new(SETTINGS_BACKUP);
    if matches!(home.inspect(copy), Ok(Some(_))) && retire_named(home, copy).is_err() {
        let _ = home.preserve(copy);
    }
}

/// Saved accounts whose removal was approved and begun by an earlier setup. The name alone approves nothing.
pub(super) fn due_accounts(home: &Folder, out: &mut dyn Output) {
    let mut names = Vec::new();
    let _ = home.visit(None, |name| {
        if home::staged_accounts(name) {
            names.push(name.to_owned());
        }
        Ok(names.len() < 64)
    });
    for name in names {
        let path = Path::new(&name);
        if !matches!(home.inspect(path), Ok(Some(Kind::Directory))) {
            continue;
        }
        let note = format!("{name}{}", home::APPROVED);
        let approved = match home.record(Path::new(&note), 8 * 1024 * 1024) {
            Ok(Some((bytes, _))) => String::from_utf8(bytes).ok(),
            _ => None,
        };
        let done = approved.and_then(|id| match retire_approved(home, path, &id).ok()? {
            false => Some(M::AccountsDeleted.line()),
            true => {
                let back = home.path().join(super::setup::set_back(home, path).ok()?);
                Some(M::AccountsChanged(Location(&back.to_string_lossy())).line())
            }
        });
        if let Some(line) = done {
            lines(out, [line]);
            let _ = home.retire(Path::new(&note));
        } else {
            let left = home.path().join(path);
            say(out, M::AccountsLeft(Location(&left.to_string_lossy())));
            say(out, M::DeleteFolder);
        }
    }
}

// An insertion, replacement or write invalidates the whole approval. A
// later arrival outside this enumeration cannot be retired by this walk.
// The members are listed one by one: a deletion that lost power half way has
// left some of them, and those are still approved.
fn membership(root: &Evidence, members: &[(std::path::PathBuf, Evidence)]) -> String {
    let mut keys: Vec<_> = members.iter().map(mark).collect();
    keys.sort_unstable();
    format!("{}:{}", mark(root), keys.join(","))
}
fn mark(item: &impl std::fmt::Debug) -> String {
    use car_machine::hash::{hex, sha256};
    hex(&sha256(format!("{item:?}").as_bytes()))
}

/// Delete what was approved of a staged folder, and the folder once it is empty.
/// Answers whether something that was never approved stays.
pub(super) fn retire_approved(home: &Folder, name: &Path, approved: &str) -> io::Result<bool> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let (root, keys) = approved.split_once(':').ok_or_else(invalid)?;
    let expected = home.evidence(name)?;
    if !expected.directory() || mark(&expected) != root {
        return Err(invalid());
    }
    let keys: std::collections::BTreeSet<_> = keys.split(',').collect();
    let tree = home.child_folder(name)?;
    home.check_entry(name, &expected)?;
    let mut later: Vec<std::path::PathBuf> = Vec::new();
    for item in tree.members()?.into_iter().rev() {
        let (path, proof) = &item;
        if !keys.contains(mark(&item).as_str()) || later.iter().any(|p| p.starts_with(path)) {
            later.push(path.clone());
            continue;
        }
        tree.retire_member(path, proof)?;
        #[cfg(test)]
        crate::points::at("retired member", &path.to_string_lossy())
            .map_err(|_| io::Error::from(io::ErrorKind::Interrupted))?;
    }
    drop(tree);
    if later.is_empty() {
        home.retire_member(name, &expected)?;
    }
    Ok(!later.is_empty())
}

pub(super) fn approval(home: &Folder, name: &str) -> Result<String> {
    let path = Path::new(name);
    if home.inspect(path)?.is_none() {
        return Ok("-".into());
    }
    let tree = home.child_folder(path)?;
    Ok(membership(&home.evidence(path)?, &tree.members()?))
}
