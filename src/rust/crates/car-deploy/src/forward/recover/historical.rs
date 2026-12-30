//! Records left by an installer without the private coordinator.
//! Never promote the most recent directory or backup just by its name.
use super::*;
use records::journal::Recovery as Action;
use std::time::Duration;

fn trees(home: &Folder, journal: &Journal, out: &mut dyn Output) -> Result<bool> {
    let mut spare = Vec::new();
    let mut restore = Vec::new();
    let mut keep = false;
    for &tree in journal.trees() {
        let target = Path::new(tree.name());
        let aside = journal.aside(tree);
        let action = journal.recovery(home, tree)?;
        match action {
            Action::NoAside => require(home.inspect(target)? == Some(Kind::Directory))?,
            Action::PreserveBoth => keep = true,
            Action::ReplacePartial | Action::Restore => {
                if action == Action::ReplacePartial {
                    // Quarantine rather than delete an interrupted, unverified tree.
                    let name =
                        Aside::new(Item::Tree(tree), journal.stamp(), Purpose::Displaced)?.name();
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
    spare.extend(restore);
    exchange(home, &spare, out)?;
    Ok(keep)
}

fn migration(
    home: &Folder,
    store: &Store<'_>,
    legacy: bool,
    stamp: Stamp,
    out: &mut dyn Output,
) -> Result<()> {
    let inventory = store.migration()?;
    if inventory == Default::default() {
        return Ok(());
    }
    // No historical digest exists. Only the old layout actually consumes
    // these backups. Preserve ambiguous material beside any other layout.
    if !legacy {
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
        home.restore_backup(source, path, &home.evidence(source)?, prior.as_ref())?;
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
    let original = home.evidence(state)?;
    let copy = home.evidence(&path)?;
    for attempt in 0..5 {
        let restored = home.restore_history(&path, state, &copy, &original, || {
            matches!(
                store.review_pick(version),
                Ok(Some((ref current, Restore::Eligible))) if current == &backup
            )
        });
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
    let keep = if let Some(j) = &journal {
        trees(home, j, io.out)?
    } else {
        false
    };
    let installed = version(home).ok_or(Fault::Damaged)?;
    let legacy = !file(home, CORE)? && file(home, home::REQUIRED[3])?;
    require(home::can_restart(home))?;
    migration(home, store, legacy, stamp, io.out)?;
    if !legacy {
        require(home::payload(home)?)?;
    }
    let pending = records::pending(home, &installed)?;
    let (mut running, skip) = match pending {
        State::Interrupted(ref record, _) => (record.running, record.skip),
        State::OwedStart => (true, store.previous_sign_in() == Some(false)),
        State::Clear => (false, store.previous_sign_in() == Some(false)),
    };
    if let Some(record) = picked {
        require(record.installed() == installed)?;
        running |= record.was_running(&installed);
        pick(home, store, site, &installed, io.out)?;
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
    say(io.out, M::FilesRestored);
    Ok(Some(Resolution::Restored(if code == 2 {
        Registration::Unconfirmed
    } else {
        Registration::Confirmed
    })))
}
