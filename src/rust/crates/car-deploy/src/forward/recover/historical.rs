//! Records left by an installer without the private coordinator.
//! Never promote the most recent directory or backup just by its name.
use super::*;
use records::journal::Recovery as Action;
use std::time::Duration;

// Record the old directory identity before moving it. A matching identity at
// the destination proves that this particular move survived a power loss.
fn receipt(j: &Journal, tree: Tree) -> String {
    format!(".restoring-{}-{}", j.stamp().digits(), tree.name())
}

fn original_tree(home: &Folder, j: &Journal, tree: Tree) -> Result<String> {
    let aside = j.aside(tree);
    let name = if home.inspect(Path::new(&aside))?.is_some() {
        aside
    } else {
        let saved = home.read(&receipt(j, tree), 128)?.ok_or(Fault::Damaged)?.0;
        require(saved == fingerprint(home, tree.name())?.as_bytes())?;
        tree.name().to_owned()
    };
    Ok(name)
}

// Historical Rust installers left no private coordinator. Require agreement
// between the pending origin, journal and both complete original trees.
fn retry_copy(home: &Folder, j: &Journal, store: &Store<'_>) -> Result<Option<Pending>> {
    let migration = store.migration()?;
    if migration == Default::default() || migration.settings {
        return Ok(None);
    }
    let Some((bytes, _)) = home.read(records::PENDING, 4096)? else {
        return Ok(None);
    };
    let pending = Pending::read(&bytes)?;
    let Origin::Existing(origin) = pending.origin else {
        return Err(Fault::Damaged.into());
    };
    let mut app = String::new();
    for tree in [Tree::App, Tree::Runtime] {
        require(j.trees().contains(&tree))?;
        let base = original_tree(home, j, tree)?;
        for required in &home::REQUIRED[..4] {
            if let Ok(name) = Path::new(required).strip_prefix(tree.name()) {
                require(file(home, Path::new(&base).join(name))?)?;
            }
        }
        if tree == Tree::App {
            app = base;
        }
    }
    require(
        !pending.version().is_empty()
            && manifest_version(home, &records::MANIFEST.replacen("app", &app, 1)).as_deref()
                == Some(pending.version()),
    )?;
    let advanced = Path::new(&app)
        .join("src")
        .join(ADVANCED_PACKAGE)
        .join("__init__.py");
    require((origin == Edition::Advanced) == file(home, advanced)?)?;
    Ok(Some(pending))
}

fn trees(home: &Folder, journal: &Journal, retry: bool, out: &mut dyn Output) -> Result<bool> {
    for tree in [Tree::App, Tree::Runtime] {
        if !journal.trees().contains(&tree) {
            // No evidence that an added destination belongs to the old installation.
            say(out, M::RestoreFailed);
            say(
                out,
                M::Path(Location(&home.path().join(tree.name()).to_string_lossy())),
            );
            say(out, M::AsideSafe);
            return Err(Fault::Damaged.into());
        }
    }
    let mut spare = Vec::new();
    let mut restore = Vec::new();
    let mut keep = false;
    for &tree in journal.trees() {
        let target = Path::new(tree.name());
        let aside = journal.aside(tree);
        let action = match journal.recovery(home, tree)? {
            Action::PreserveBoth if retry => Action::ReplacePartial,
            other => other,
        };
        match action {
            Action::NoAside => {
                original_tree(home, journal, tree)?;
                require(home.inspect(target)? == Some(Kind::Directory))?;
            }
            Action::PreserveBoth => keep = true,
            Action::ReplacePartial | Action::Restore => {
                if action == Action::ReplacePartial {
                    // Quarantine rather than delete an interrupted, unverified tree.
                    let name = Folder::retained_name(tree.name())?;
                    require(home.inspect(Path::new(&name))?.is_none())?;
                    spare.push((target.into(), name.into(), home.evidence(target)?));
                }
                restore.push((
                    aside.clone().into(),
                    target.into(),
                    home.evidence(Path::new(&aside))?,
                ));
            }
        }
    }
    require(!keep || (restore.is_empty() && home::payload(home)?))?;
    for &tree in journal.trees() {
        let aside = journal.aside(tree);
        if restore.iter().any(|(from, _, _)| Path::new(&aside) == from) {
            let note = receipt(journal, tree);
            let id = fingerprint(home, &aside)?;
            if let Some((saved, _)) = home.read(&note, 128)? {
                require(saved == id.as_bytes())?;
            } else {
                let stage = format!("{note}.writing");
                let path = Path::new(&stage);
                if home.inspect(path)?.is_some() {
                    let dest = Folder::retained_name(&stage)?;
                    home.move_sibling(path, Path::new(&dest), &home.evidence(path)?)?;
                    say(
                        out,
                        M::Path(Location(&home.path().join(dest).to_string_lossy())),
                    );
                    say(out, M::AsideSafe);
                }
                home.publish(Path::new(&note), id.as_bytes(), false)?;
            }
        }
    }
    let retained = spare.len();
    spare.extend(restore);
    exchange(home, &spare, out)?;
    for (_, path, _) in &spare[..retained] {
        say(
            out,
            M::Path(Location(&home.path().join(path).to_string_lossy())),
        );
        say(out, M::AsideSafe);
    }
    Ok(keep)
}

fn migration(
    home: &Folder,
    store: &Store<'_>,
    legacy: bool,
    retry: bool,
    stamp: Stamp,
    out: &mut dyn Output,
) -> Result<()> {
    let inventory = store.migration()?;
    if inventory == Default::default() {
        return Ok(());
    }
    // No historical digest exists. Only the old layout actually consumes
    // these backups. Preserve ambiguous material beside any other layout.
    if !legacy && !retry {
        return Err(defer(out, Recovery::UndoMigration));
    }
    if inventory.settings {
        let mut steps = Vec::new();
        let current = Path::new(SETTINGS);
        let saved = Path::new(SETTINGS_BACKUP);
        if home.inspect(current)?.is_some() {
            let dest = format!("{SETTINGS}.rust-{}", stamp.digits());
            require(home.inspect(Path::new(&dest))?.is_none())?;
            steps.push((current.into(), dest.into(), home.evidence(current)?));
        }
        steps.push((saved.into(), current.into(), home.evidence(saved)?));
        exchange(home, &steps, out)?;
        say(out, M::SettingsRestored);
    }
    for root in ROOTS {
        let copy = root.backup();
        let source = Path::new(&copy);
        if home.inspect(source)?.is_none() {
            continue;
        }
        let path = Path::new(root.name());
        let prior = home
            .inspect(path)?
            .map(|_| home.evidence(path))
            .transpose()?;
        if retry && let Some(proof) = prior.as_ref() {
            let dest = Folder::retained_name(root.name())?;
            if home.inspect(Path::new(&dest))?.is_some() {
                return Err(Fault::Damaged.into());
            }
            exchange(
                home,
                &[
                    (path.into(), dest.clone().into(), proof.clone()),
                    (source.into(), path.into(), home.evidence(source)?),
                ],
                out,
            )?;
            say(
                out,
                M::Path(Location(&home.path().join(dest).to_string_lossy())),
            );
        } else {
            home.restore_backup(source, path, &home.evidence(source)?, prior.as_ref())?;
        }
        say(
            out,
            M::PutBack(Location(&home.path().join(path).to_string_lossy())),
        );
    }
    Ok(())
}

fn pick(
    home: &Folder,
    store: &Store<'_>,
    site: &Installation<'_>,
    worker: &dyn Worker,
    version: &str,
    out: &mut dyn Output,
) -> Result<()> {
    let Some((backup, action)) = store.review_pick(version)? else {
        return Ok(());
    };
    let path = Path::new("config").join(backup.name());
    let state = Path::new(STATE);
    match action {
        Restore::Unchanged => return Ok(()),
        Restore::KeepWithWarning => {
            say(
                out,
                M::HistoryLeft(Location(&home.path().join(path).to_string_lossy())),
            );
            for extension in ["-journal", "-wal"] {
                require(
                    home.inspect(Path::new(&format!("{STATE}{extension}")))?
                        .is_none(),
                )?;
            }
            return Ok(());
        }
        Restore::Eligible => {}
    }
    let form = backup.name().as_bytes()[7]
        .checked_sub(b'0')
        .ok_or(Fault::Damaged)?;
    let legacy = state.with_extension("sqlite.writing");
    if home.inspect(&legacy)?.is_some() {
        say(
            out,
            M::Path(Location(&home.path().join(legacy).to_string_lossy())),
        );
        say(out, M::AsideSafe);
    }
    let original = home.evidence(state)?;
    let copy = home.evidence(&path)?;
    for attempt in 0..5 {
        let restored = home.restore_history(
            &path,
            state,
            &copy,
            &original,
            |path| worker.readable(path, form),
            || {
                matches!(
                    store.review_pick(version),
                    Ok(Some((ref current, Restore::Eligible))) if current == &backup
                )
            },
        );
        match restored {
            Ok(()) => {
                say(out, M::HistoryRestored);
                return Ok(());
            }
            Err(e) if attempt < 4 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                site.clock.pause(Duration::from_millis(300));
            }
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

pub(super) fn recover(
    site: &Installation<'_>,
    home: &Folder,
    store: &Store<'_>,
    stamp: Stamp,
    io: &mut Services<'_, impl Environment, impl Transport>,
) -> Result<Option<Resolution>> {
    let journal = store.journal()?;
    let picked = store.pick()?;
    idle(site, home, None)?;
    stopped(site, io.worker, io.out)?;
    let original = journal
        .as_ref()
        .map(|j| retry_copy(home, j, store))
        .transpose()
        .map_err(|_| {
            say(io.out, M::InstallArchiveAgain);
            defer(io.out, Recovery::UndoMigration)
        })?
        .flatten();
    let keep = if let Some(j) = &journal {
        trees(home, j, original.is_some(), io.out)
            .inspect_err(|_| say(io.out, M::InstallArchiveAgain))?
    } else {
        false
    };
    let installed = version(home).ok_or(Fault::Damaged)?;
    let legacy = !file(home, CORE)? && file(home, home::REQUIRED[3])?;
    require(home::can_restart(home))?;
    migration(home, store, legacy, original.is_some(), stamp, io.out)?;
    if !legacy {
        require(home::payload(home)?)?;
    }
    let pending = records::pending(home, &installed)?;
    let (mut running, skip) = match pending {
        State::Interrupted(ref record, _) => (record.running, record.skip),
        State::OwedStart => (true, store.previous_sign_in() == Some(false)),
        State::Clear => (false, store.previous_sign_in() == Some(false)),
    };
    let skip = if let Some(p) = original {
        running |= p.running;
        p.skip
    } else {
        skip
    };
    if let Some(record) = picked {
        require(record.installed() == installed)?;
        running |= record.was_running(&installed);
        pick(home, store, site, io.worker, &installed, io.out)?;
    }
    if keep {
        // No record of setup acceptance. Leave the old asides intact,
        // retire the copy interlock only for a validated target and repair.
        require(store.pick()?.is_none())?;
        Records::retire(home, JOURNAL)?;
        return Ok(None);
    }
    let code = reader::register(site, &installed, running, skip, io.worker, io.out)?;
    let owed = code == 2 && running;
    if owed {
        store.save(
            &Pending::new(
                Origin::Existing(edition(home)?),
                true,
                skip,
                &installed,
                None,
            ),
            Choice::Set,
        )?;
    }
    require(store.complete(owed)?)?;
    store.retire_pick()?;
    Records::retire(home, JOURNAL)?;
    if let Some(j) = journal {
        for &tree in j.trees() {
            let note = receipt(&j, tree);
            if let Ok(Some((saved, _))) = home.read(&note, 128)
                && fingerprint(home, tree.name()).is_ok_and(|id| id.as_bytes() == saved)
            {
                let _ = home.retire(Path::new(&note));
            }
        }
    }
    say(
        io.out,
        if legacy {
            M::LegacyRestored
        } else {
            M::FilesRestored
        },
    );
    end(io.out, Outcome::Failed(F::Rollback(Rollback::Restored)));
    Ok(Some(Resolution::Restored(if code == 2 {
        Registration::Unconfirmed
    } else {
        Registration::Confirmed
    })))
}
