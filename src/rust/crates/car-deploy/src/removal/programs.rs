//! Protect every executable required for retry before touching any
//! program tree. The retained pair goes only after the Apps keys.
use super::*;
use crate::output::{Progress, Step};
use crate::records::{
    backup::RootFile,
    pick::{PICK, PICK_SCRIPT},
};
use car_platform::deployment::{Evidence, FileUse};
use std::path::PathBuf;

fn ready(folder: &Folder, path: &Path) -> bool {
    matches!(folder.file_use(path), Ok(FileUse::Free))
}

fn rank(path: &Path) -> u8 {
    if path.as_os_str().eq_ignore_ascii_case("bin") {
        2
    } else if path.as_os_str().eq_ignore_ascii_case("scripts")
        || path.as_os_str().eq_ignore_ascii_case("src")
    {
        1
    } else {
        0
    }
}

struct Tree {
    name: &'static str,
    id: Evidence,
    entries: Vec<(PathBuf, Evidence)>,
}

impl Run<'_> {
    fn held(&self, path: &Path, out: &mut dyn Output) -> Stop {
        say(out, M::Blank);
        say(out, M::ProgramsHeld);
        say(
            out,
            M::Path(Location(&self.home.path().join(path).to_string_lossy())),
        );
        failed(
            out,
            F::ProgramsHeld {
                runtime_kept: home::can_restart(self.home),
            },
        )
    }

    fn tree(&self, name: &'static str, out: &mut dyn Output) -> Result<Option<Tree>> {
        let path = Path::new(name);
        if self.home.inspect(path)?.is_none() {
            return Ok(None);
        }
        let id = self.home.evidence(path)?;
        let folder = self.home.child_folder(path)?;
        let members = folder.members().map_err(|_| self.held(path, out))?;
        let mut entries = Vec::new();
        for (child, proof) in members {
            if !proof.directory() && !ready(&folder, &child) {
                return Err(self.held(&path.join(child), out));
            }
            if child.components().count() == 1 {
                entries.push((child, proof));
            }
        }
        if name == "app" {
            entries.sort_by_key(|(child, _)| rank(child));
        }
        Ok(Some(Tree { name, id, entries }))
    }

    pub(super) fn programs(&self, out: &mut dyn Output) -> Result<()> {
        let home = self.home;
        for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
            for name in [file.name(), &file.backup()] {
                let path = Path::new(name);
                if home.inspect(path)?.is_some() && !ready(home, path) {
                    return Err(self.held(path, out));
                }
            }
        }
        let order = if proof::file(home, home::REQUIRED[0])? {
            ["runtimes", "runtime", "app"]
        } else {
            ["runtimes", "app", "runtime"]
        };
        let mut trees = Vec::new();
        for name in order {
            if let Some(tree) = self.tree(name, out)? {
                trees.push(tree);
            }
        }
        proof::check(home, &self.record)?;
        for aside in &self.record.intent.inventory.asides {
            let name = aside.name();
            let path = Path::new(&name);
            let Some(kind) = home.inspect(path)? else {
                continue;
            };
            let directory = name.starts_with("app.") || name.starts_with("runtime.");
            let gone = match kind {
                Kind::Directory if directory => forward::retire_named(home, path),
                Kind::File(_) if !directory => data::retire(home, path),
                _ => return Err(self.held(path, out)),
            };
            gone.map_err(|_| self.held(path, out))?;
        }
        let total = trees.iter().map(|t| t.entries.len() as i32 + 1).sum();
        let mut done = 0;
        let mut progress = Progress::default();
        let mut count = |out: &mut dyn Output| {
            done += 1;
            if let Some(m) = progress.count(
                self.request.display().progress,
                Step::RemoveFiles,
                done,
                total,
            ) {
                say(out, m);
            }
        };
        for tree in trees {
            let path = Path::new(tree.name);
            let folder = home.child_folder(path)?;
            home.check_entry(path, &tree.id)?;
            for (child, id) in tree.entries {
                folder.check_entry(&child, &id)?;
                let removed = if id.directory() {
                    forward::retire_named(&folder, &child)
                } else {
                    folder.retire_member(&child, &id)
                };
                removed.map_err(|_| self.held(&path.join(&child), out))?;
                count(out);
            }
            drop(folder);
            home.retire_member(path, &tree.id)
                .map_err(|_| self.held(path, out))?;
            #[cfg(test)]
            crate::points::at("retired tree", tree.name)?;
            count(out);
        }
        Ok(())
    }

    fn retire(&self, name: &str, out: &mut dyn Output) -> Result<()> {
        let path = Path::new(name);
        if self.home.inspect(path)?.is_none() {
            return Ok(());
        }
        if proof::file(self.home, name) != Ok(true) || Records::retire(self.home, name).is_err() {
            let full = self.home.path().join(path);
            return Err(failed(out, F::Leftover(Location(&full.to_string_lossy()))));
        }
        Ok(())
    }

    pub(super) fn finish_files(&self, out: &mut dyn Output) -> Result<()> {
        proof::check(self.home, &self.record)?;
        for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
            self.retire(&file.backup(), out)?;
        }
        for name in [
            "watcher-launcher.py",
            "runtime.json",
            records::PENDING,
            PICK,
            PICK_SCRIPT,
        ] {
            self.retire(name, out)?;
        }
        for name in [
            records::PENDING,
            records::CHOICE,
            records::journal::JOURNAL,
            PICK,
            PICK_SCRIPT,
            KEPT,
        ] {
            self.retire(&format!("{name}.writing"), out)?;
        }
        for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
            self.retire(&format!("{}.writing", file.backup()), out)?;
        }
        // What a put-back that was cut short had noted of the trees it moved.
        for name in data::children(self.home)? {
            if name.starts_with(".restoring-") {
                self.retire(&name, out)?;
            }
        }
        self.retire(KEPT, out)?;
        let kept = Path::new(addremove::KEPT_FOLDER);
        if self.home.inspect(kept)?.is_some() {
            let folder = self.home.child_folder(kept)?;
            let empty = data::children(&folder)?.is_empty();
            drop(folder);
            if empty {
                data::retire(self.home, kept)?;
            }
        }
        self.retire(addremove::ICON, out)?;
        self.retire(addremove::WINDOW, out)
    }
}

const DATA: [&str; 3] = ["config", "logs", "accounts"];
pub(super) fn check_data(home: &Folder, out: &mut dyn Output) -> Result<()> {
    let mut bad = Vec::new();
    for name in DATA {
        let kind = home.inspect(Path::new(name));
        if !matches!(kind, Ok(None | Some(Kind::Directory))) {
            bad.push(super::super::Left {
                path: home.path().join(name),
                link: matches!(kind, Ok(Some(Kind::Link))),
            });
        }
    }
    if !bad.is_empty() {
        say(out, M::StateHeld);
        names(&bad, &mut |m| say(out, m));
        return Err(failed(out, F::StateHeld));
    }
    Ok(())
}

pub(super) fn report_data(home: &Folder, out: &mut dyn Output) {
    for name in DATA {
        if let Ok(dir) = home.child_folder(Path::new(name)) {
            report(&dir, out, 1);
        }
    }
}

fn report(folder: &Folder, out: &mut dyn Output, depth: u8) {
    let path = folder.path();
    let Ok(children) = data::children(folder) else {
        say(out, M::Path(Location(&path.to_string_lossy())));
        return;
    };
    for name in children {
        let file = path.join(&name);
        let label = Location(&file.to_string_lossy());
        if matches!(folder.inspect(Path::new(&name)), Ok(Some(Kind::Link))) {
            say(out, M::SkipLink(label));
        } else {
            say(out, M::Path(label));
            if depth > 0
                && matches!(
                    name.as_str(),
                    "config" | "logs" | "accounts" | "uninstall" | "usage-checks" | "advanced"
                )
                && let Ok(dir) = folder.child_folder(Path::new(&name))
            {
                report(&dir, out, depth - 1);
            }
        }
    }
}

/// The last handle that pins the root must close before removing it.
/// The parent removes only that same, empty directory, never its contents.
pub(super) fn remaining(root: Folder, out: &mut dyn Output) {
    if !data::children(&root).is_ok_and(|v| v.is_empty()) {
        report(&root, out, 2);
        return;
    }
    let path = root.path().to_owned();
    let removed = || -> std::io::Result<()> {
        let (id, born) = root.directory_id()?;
        let parent = Folder::open(path.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
        let name = Path::new(path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?);
        drop(root);
        parent.retire_member(name, &Evidence::Folder(id, born))
    };
    if removed().is_err() {
        say(out, M::Path(Location(&path.to_string_lossy())));
    }
}
