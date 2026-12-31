//! Reverse the recorded moves only. Never select the newest directory by name.
use super::*;
use std::path::PathBuf;
pub(super) const ROOTS: [RootFile; 3] =
    [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller];
const TREES: [Tree; 2] = [Tree::App, Tree::Runtime];

pub(in crate::forward) fn fingerprint(folder: &Folder, name: &str) -> Result<String> {
    let path = Path::new(name);
    if folder.inspect(path)?.is_none() {
        return Ok("-".into());
    }
    let Evidence::Folder(id, born) = folder.evidence(path)? else {
        return Err(Fault::Damaged.into());
    };
    Ok(format!("{id}.{born}"))
}
fn digest(bytes: &[u8]) -> String {
    hex(&sha256(bytes))
}
fn contents(folder: &Folder, name: &str, file: RootFile) -> Result<Option<Vec<u8>>> {
    Ok(folder.read(name, file.limit())?.map(|(v, _)| v))
}
fn hash(folder: &Folder, file: RootFile) -> Result<String> {
    Ok(contents(folder, file.name(), file)?.map_or_else(|| "-".into(), |bytes| digest(&bytes)))
}

pub(super) type Move = (PathBuf, PathBuf, Evidence);
/// Said of the trees that are the installed version's own again.
pub(super) fn trees_back(home: &Folder, moves: &[Move], out: &mut dyn Output) {
    for (_, to, _) in moves {
        if let Some(name) = to.to_str().filter(|n| TREES.iter().any(|t| t.name() == *n)) {
            say(out, M::Restoring(Name(name)));
            say(
                out,
                M::PutBack(Location(&home.path().join(to).to_string_lossy())),
            );
        }
    }
}
pub(super) fn exchange(home: &Folder, steps: &[Move], out: &mut dyn Output) -> Result<()> {
    for (i, (from, to, id)) in steps.iter().enumerate() {
        if let Err(error) = home.move_sibling(from, to, id) {
            say(out, M::RestoreFailed);
            say(
                out,
                M::RestoreError(
                    Location(&from.to_string_lossy()),
                    Location(&to.to_string_lossy()),
                    Detail(&error.to_string()),
                ),
            );
            // Include the failed move in case only its final observation failed.
            for (src, dst, proof) in steps[..=i].iter().rev() {
                if home.check_entry(dst, proof).is_ok() && matches!(home.inspect(src), Ok(None)) {
                    let _ = home.move_sibling(dst, src, proof);
                }
            }
            say(out, M::RetryInstaller);
            let mut stop = crate::forward::Stop::from(error);
            stop.recovery = Some(Recovery::Partial);
            return Err(stop);
        }
        #[cfg(test)]
        crate::points::at("reversed", &to.to_string_lossy())?;
    }
    Ok(())
}

impl Run<'_> {
    pub(in crate::forward) fn snapshot(&self) -> Result<Snapshot> {
        let accounts = if matches!(
            self.intent().operation,
            Operation::ToStandard {
                delete_accounts: true
            }
        ) {
            crate::forward::replace::approval(self.home, "accounts").unwrap_or_else(|_| "?".into())
        } else {
            "-".into()
        };
        Ok(Snapshot {
            root: super::moved::location(self.home)?,
            manifests: Default::default(),
            accounts,
            staged: false,
            fresh: self.choice == Choice::New,
            returning: self.origin == Origin::Returning,
            trees: [
                fingerprint(self.home, "app")?,
                fingerprint(self.home, "runtime")?,
            ],
            roots: [
                hash(self.home, ROOTS[0])?,
                hash(self.home, ROOTS[1])?,
                hash(self.home, ROOTS[2])?,
            ],
            legacy: self.legacy,
            keep: self.keep(),
            finishing: false,
            rollback: Undo::Forward,
        })
    }
    pub(in crate::forward) fn confirm_snapshot(&self) -> Result<()> {
        let now = self.snapshot()?;
        require(self.saved()?.trees == now.trees && self.saved()?.roots == now.roots)
    }
    pub(super) fn check_journal(&self) -> Result<()> {
        let inv = &self.intent().inventory;
        let p = &self.record.progress;
        if let Some(j) = self.store.journal()? {
            require(
                j.stamp() == self.intent().stamp
                    && j.trees().contains(&Tree::App) == inv.app
                    && j.trees().contains(&Tree::Runtime) == inv.runtime,
            )?;
        } else if (inv.app || inv.runtime)
            && matches!(
                p.phase,
                TreesMoving
                    | Copying
                    | TreesCopied
                    | RootsReplacing
                    | SetupStarting
                    | SetupAccepted
            )
        {
            require(matches!(
                self.saved()?.rollback,
                Undo::Registered | Undo::Unconfirmed | Undo::Kept
            ))?;
        }
        Ok(())
    }
    fn aside(&self, item: Item, purpose: Purpose) -> Result<String> {
        let entry = Aside::new(item, self.intent().stamp, purpose)?;
        require(!self.intent().inventory.asides.contains(&entry))?;
        Ok(entry.name())
    }
    fn check_partial(&self, tree: Tree, path: &Path) -> Result<Evidence> {
        let proof = self.home.evidence(path)?;
        let target = self.home.child_folder(path)?;
        let src = self.archive.child_folder(Path::new(tree.name()))?;
        for (name, item) in target.members()? {
            if tree == Tree::App && name == Path::new(records::TAG).file_name().unwrap() {
                require(matches!(item, Evidence::File { size: 0, .. }))?;
            } else if item.directory() {
                require(src.evidence(&name)?.directory())?;
            } else {
                target.check_copy_prefix(&src, &name, &item)?;
            }
        }
        self.home.check_entry(path, &proof)?;
        Ok(proof)
    }
    fn moves(&self) -> Result<Vec<Move>> {
        let mut steps = Vec::new();
        let mut back = Vec::new();
        for (n, tree) in TREES.into_iter().enumerate() {
            let name = tree.name();
            let original = &self.saved()?.trees[n];
            let current = fingerprint(self.home, name)?;
            let old = self.aside(Item::Tree(tree), Purpose::Original)?;
            // A name every sweep takes, for what is still held when this run would delete it.
            let displaced = self.aside(Item::Tree(tree), Purpose::Sweep)?;
            let saved = fingerprint(self.home, &old)?;
            let spare = fingerprint(self.home, &displaced)?;
            if self.saved()?.rollback == Undo::Forward {
                require(spare == "-")?;
            }
            if current == *original {
                require(saved == "-")?;
                continue;
            }
            require(saved == *original)?;
            if tree == Tree::App
                && saved != "-"
                && let Some(source) = &self.intent().source
            {
                let manifest = records::MANIFEST.replacen("app", &old, 1);
                // One that was missing before is missing still: the record says so with an empty version.
                let there = manifest_version(self.home, &manifest).unwrap_or_default();
                require(there == source.version)?;
            }
            if current != "-" {
                require(
                    spare == "-"
                        && matches!(
                            self.record.progress.phase,
                            Copying | TreesCopied | RootsReplacing | SetupStarting | SetupAccepted
                        ),
                )?;
                let proof = self.check_partial(tree, Path::new(name))?;
                steps.push((name.into(), displaced.into(), proof));
            }
            if saved != "-" {
                back.push((
                    old.clone().into(),
                    name.into(),
                    self.home.evidence(Path::new(&old))?,
                ));
            }
        }
        steps.extend(back);
        Ok(steps)
    }
    fn restore_roots(&self, apply: bool, out: &mut dyn Output) -> Result<()> {
        for (i, root) in ROOTS.into_iter().enumerate() {
            let name = root.name();
            let original = &self.saved()?.roots[i];
            let copy = root.backup();
            let backup = contents(self.home, &copy, root)?;
            if let Some(bytes) = &backup {
                require(digest(bytes) == *original)?;
            }
            let current = contents(self.home, name, root)?;
            if current.as_deref().map_or_else(|| "-".into(), digest) == *original {
                continue;
            }
            require(matches!(
                self.record.progress.phase,
                RootsReplacing | SetupStarting | SetupAccepted
            ))?;
            if let Some(bytes) = &current {
                if root == RootFile::Uninstaller {
                    require(self.uninstaller == Some(bytes.as_slice()))?;
                } else {
                    require(
                        contents(self.archive, name, root)?
                            .is_some_and(|src| src.starts_with(bytes)),
                    )?;
                }
            }
            require(original == "-" || backup.is_some())?;
            if !apply {
                continue;
            }
            let target = Path::new(name);
            if original == "-" {
                self.home
                    .retire_member(target, &self.home.evidence(target)?)?;
            } else {
                let backup = Path::new(&copy);
                let path = self.home.path().join(name);
                let prior = current.map(|_| self.home.evidence(target)).transpose()?;
                self.home.restore_backup(
                    backup,
                    target,
                    &self.home.evidence(backup)?,
                    prior.as_ref(),
                )?;
                require(hash(self.home, root)? == *original)?;
                if self.goes_on {
                    say(out, M::FileBack(Location(&path.to_string_lossy())));
                }
            }
            #[cfg(test)]
            crate::points::at("root restored", name)?;
        }
        Ok(())
    }
    pub(super) fn preflight(&self, out: &mut dyn Output) -> Result<()> {
        self.moves()?;
        self.restore_roots(false, out)?;
        Ok(())
    }
    pub(super) fn reverse(&self, out: &mut dyn Output) -> Result<()> {
        let moves = self.moves()?;
        exchange(self.home, &moves, out)?;
        if self.goes_on {
            trees_back(self.home, &moves, out);
        }
        self.restore_settings(out)?;
        self.restore_roots(true, out)?;
        self.confirm_snapshot()?;
        Ok(())
    }
    fn restore_settings(&self, out: &mut dyn Output) -> Result<()> {
        let saved = Path::new(SETTINGS_BACKUP);
        if !self.legacy || self.home.inspect(saved)?.is_none() {
            return Ok(());
        }
        let src = self.intent().source.as_ref().ok_or(Fault::Damaged)?;
        if self.from().is_none()
            && (src.edition != Edition::Advanced || reader::reads_settings(&src.version))
        {
            return Ok(());
        }
        let path = Path::new(SETTINGS);
        let mut steps = Vec::new();
        if self.home.inspect(path)?.is_some() {
            let dest = format!("{SETTINGS}.rust-{}", self.intent().stamp.digits());
            steps.push((path.into(), dest.into(), self.home.evidence(path)?));
        }
        steps.push((saved.into(), path.into(), self.home.evidence(saved)?));
        exchange(self.home, &steps, out)?;
        say(out, M::SettingsRestored);
        Ok(())
    }
    pub(super) fn tidy_undo(&self) -> Result<()> {
        self.confirm_snapshot()?;
        for tree in TREES {
            let displaced = self.aside(Item::Tree(tree), Purpose::Sweep)?;
            let path = Path::new(&displaced);
            if let Ok(proof @ Evidence::Folder(..)) = self.home.evidence(path) {
                let _ = self.retire_tree(path, &proof);
            }
        }
        self.clean_backups()?;
        if !self.intent().inventory.uninstall_folder && self.uninstaller.is_some() {
            let dir = Path::new(records::KEPT).parent().ok_or(Fault::Damaged)?;
            if let Ok(proof @ Evidence::Folder(..)) = self.home.evidence(dir) {
                let _ = self.home.retire_member(dir, &proof);
            }
        }
        Ok(())
    }
    /// Best effort. The trees go only where the new version is whole.
    pub(super) fn discard_originals(&self, trees: bool) {
        for (n, tree) in TREES.into_iter().enumerate() {
            if let Ok(old) = self.aside(Item::Tree(tree), Purpose::Original)
                && trees
                && self.saved().is_ok_and(|s| {
                    s.trees[n] != "-"
                        && fingerprint(self.home, &old).is_ok_and(|id| id == s.trees[n])
                })
                && let Ok(proof) = self.home.evidence(Path::new(&old))
            {
                let _ = self.retire_tree(Path::new(&old), &proof);
            }
        }
        let _ = self.clean_backups();
    }
    fn clean_backups(&self) -> Result<()> {
        for (i, file) in ROOTS.into_iter().enumerate() {
            let name = file.backup();
            if let Some(bytes) = contents(self.home, &name, file)? {
                require(digest(&bytes) == self.saved()?.roots[i])?;
                Records::retire(self.home, &name)?;
            }
            if file != RootFile::Uninstaller {
                let aside = self.aside(Item::File(file), Purpose::Original)?;
                if let Some(bytes) = contents(self.home, &aside, file)? {
                    require(digest(&bytes) == self.saved()?.roots[i])?;
                    Records::retire(self.home, &aside)?;
                }
            }
        }
        if self.legacy && self.record.progress.migration.settings {
            let dir = Path::new(SETTINGS_BACKUP);
            if self.home.inspect(dir)?.is_some() {
                self.retire_tree(dir, &self.home.evidence(dir)?)?;
            }
        }
        Ok(())
    }

    pub(super) fn prepare_cleanup(&mut self) -> Result<()> {
        for name in home::REQUIRED.iter().chain(home::WATCHER.iter()) {
            let proof = self.home.evidence(Path::new(name))?;
            require(matches!(proof, Evidence::File { size: 1.., .. }))?;
            self.originals.installed.push((name, proof));
        }
        if !self.record.progress.cleanup_due {
            return Ok(());
        }
        for (i, tree) in TREES.into_iter().enumerate() {
            let old = self.aside(Item::Tree(tree), Purpose::Original)?;
            let id = fingerprint(self.home, &old)?;
            if id != "-" {
                require(id == self.saved()?.trees[i])?;
                let proof = self.home.evidence(Path::new(&old))?;
                self.originals.moved.push((old, proof));
            }
        }
        for (i, file) in ROOTS.into_iter().enumerate() {
            let name = file.backup();
            if let Some(bytes) = contents(self.home, &name, file)? {
                require(digest(&bytes) == self.saved()?.roots[i])?;
                self.originals
                    .roots
                    .push((file, Some(self.home.evidence(Path::new(&name))?)));
            }
            if file != RootFile::Uninstaller {
                let aside = self.aside(Item::File(file), Purpose::Original)?;
                if let Some(bytes) = contents(self.home, &aside, file)? {
                    require(digest(&bytes) == self.saved()?.roots[i])?;
                    let proof = self.home.evidence(Path::new(&aside))?;
                    self.originals.moved.push((aside, proof));
                }
            }
        }
        if self.record.progress.migration.settings
            && self.home.inspect(Path::new(SETTINGS_BACKUP))?.is_some()
        {
            self.remember_settings()?;
        }
        Ok(())
    }
}
