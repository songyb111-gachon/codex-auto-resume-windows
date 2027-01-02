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
        in_place(home, j, tree)?;
        tree.name().to_owned()
    };
    Ok(name)
}

/// A tree of the journal with nothing aside. The installers that wrote it move
/// `app` first and put it back first. So `app` is the original there, and so is
/// `runtime` unless a new `app` stands beside the old one after a finished copy.
fn in_place(home: &Folder, j: &Journal, tree: Tree) -> Result<()> {
    if let Some((saved, _)) = home.read(&receipt(j, tree), 128)? {
        return require(saved == fingerprint(home, tree.name())?.as_bytes());
    }
    let there = |name: &str| -> Result<bool> { Ok(home.inspect(Path::new(name))?.is_some()) };
    if tree == Tree::App || !there(&j.aside(Tree::App))? || !there(Tree::App.name())? {
        return Ok(());
    }
    // An `app` that was held stays half copied while `runtime` is put back.
    require(
        j.copied() == Some(false)
            && file(home, home::REQUIRED[1])?
            && file(home, home::REQUIRED[2])?,
    )
}

/// A finished copy whose trees had begun to change places again.
fn returning(home: &Folder, j: &Journal) -> Result<bool> {
    let there = |name: &str| -> Result<bool> { Ok(home.inspect(Path::new(name))?.is_some()) };
    let mut asides = 0;
    let mut gone = false;
    for &tree in j.trees() {
        asides += usize::from(there(&j.aside(tree))?);
        gone |= !there(tree.name())?;
    }
    Ok(asides > 0 && (gone || asides < j.trees().len()))
}

// Historical Rust installers left no private coordinator. Require agreement
// between the pending origin, journal and both complete original trees.
fn retry_copy(home: &Folder, j: &Journal, store: &Store<'_>) -> Result<Option<Pending>> {
    let migration = store.migration()?;
    if migration == Default::default() || migration.settings || j.trees().len() == 1 {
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

/// Whether an installation has to go over what stands there now: the finished
/// copy, or what was already half an installation before that copy began.
fn trees(
    home: &Folder,
    journal: &Journal,
    retry: bool,
    goes_on: bool,
    out: &mut dyn Output,
) -> Result<bool> {
    let half = journal.trees().len() == 1;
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
                in_place(home, journal, tree)?;
                require(home.inspect(target)? == Some(Kind::Directory))?;
            }
            Action::PreserveBoth => keep = true,
            Action::ReplacePartial | Action::Restore => {
                if action == Action::ReplacePartial {
                    // The sweep of the installation that follows takes it, or the watcher's.
                    let name = Aside::unused(home, Item::Tree(tree), journal.stamp())?;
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
    spare.extend(restore);
    exchange(home, &spare, out)?;
    if goes_on {
        trees_back(home, &spare, out);
    }
    Ok(keep || half)
}

fn forget_receipts(home: &Folder, j: &Journal) {
    for &tree in j.trees() {
        let note = receipt(j, tree);
        if let Ok(Some((saved, _))) = home.read(&note, 128)
            && fingerprint(home, tree.name()).is_ok_and(|id| id.as_bytes() == saved)
        {
            let _ = home.retire(Path::new(&note));
        }
    }
}

fn migration(
    home: &Folder,
    store: &Store<'_>,
    legacy: bool,
    retry: bool,
    journal: bool,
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
    // The copy is made before the journal, and the settings are converted after it. Without one they are the originals
    // still, and the copy may be a part of them.
    if inventory.settings && !journal && home.inspect(Path::new(SETTINGS))?.is_some() {
        let copy = Path::new(SETTINGS_BACKUP);
        let kept = Folder::retained_name(SETTINGS_BACKUP)?;
        home.move_sibling(copy, Path::new(&kept), &home.evidence(copy)?)?;
        say(
            out,
            M::Path(Location(&home.path().join(kept).to_string_lossy())),
        );
        say(out, M::AsideSafe);
    } else if inventory.settings {
        let mut steps = Vec::new();
        let current = Path::new(SETTINGS);
        let saved = Path::new(SETTINGS_BACKUP);
        if home.inspect(current)?.is_some() {
            let dest = settings_aside(store.unused_stamp(&store.inventory()?, stamp)?);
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
        // A program that runs cannot be replaced, only renamed.
        if retry
            && root != RootFile::Uninstaller
            && let Some(proof) = prior.as_ref()
        {
            let dest = Aside::unused(home, Item::File(root), stamp)?;
            exchange(
                home,
                &[
                    (path.into(), dest.clone().into(), proof.clone()),
                    (source.into(), path.into(), home.evidence(source)?),
                ],
                out,
            )?;
            let _ = home.retire(Path::new(&dest));
        } else {
            home.restore_backup(source, path, &home.evidence(source)?, prior.as_ref())?;
        }
        say(
            out,
            M::FileBack(Location(&home.path().join(path).to_string_lossy())),
        );
    }
    Ok(())
}

pub(crate) fn pick(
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
    goes_on: bool,
    io: &mut Services<'_, impl Environment, impl Transport>,
) -> Result<Option<Resolution>> {
    let journal = store.journal()?;
    let picked = store.pick()?;
    idle(
        site,
        home,
        None,
        journal.as_ref().map_or(stamp, Journal::stamp),
    )?;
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
    if let Some(j) = &journal {
        let back = original.is_some() || picked.is_some() || returning(home, j)?;
        if trees(home, j, back, goes_on, io.out)
            .inspect_err(|_| say(io.out, M::InstallArchiveAgain))?
        {
            // No record of setup acceptance. Retire the copy interlock and repair.
            // Copies left beside a whole installation go with that repair.
            forget_receipts(home, j);
            Records::retire(home, JOURNAL)?;
            return Ok(None);
        }
    }
    let installed = version(home).ok_or(Fault::Damaged)?;
    let legacy = !file(home, CORE)? && file(home, home::REQUIRED[3])?;
    require(home::can_restart(home))?;
    migration(
        home,
        store,
        legacy,
        original.is_some(),
        journal.is_some(),
        stamp,
        io.out,
    )?;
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
    // A pick from another version than this one was overtaken by an installation.
    if let Some(record) = picked.filter(|p| p.installed() == installed) {
        running |= record.was_running(&installed);
        pick(home, store, site, io.worker, &installed, io.out)?;
    }
    // The version that follows sets itself up in its place, and starts the watcher that is still owed.
    let code = if goes_on {
        2
    } else {
        reader::register(site, &installed, running, skip, io.worker, io.out)?
    };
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
    if let Some(j) = &journal {
        forget_receipts(home, j);
    }
    if goes_on {
        return Ok(None);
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
