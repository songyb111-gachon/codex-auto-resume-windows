//! A new owner may repair complete files but cannot inherit approval to delete.
use super::*;

/// The folder itself, however its path was typed.
pub(super) fn location(home: &Folder) -> Result<String> {
    Ok(hex(&sha256(home::canonical(home.path())?.as_bytes())))
}

pub(super) fn changed(home: &Folder, record: &Coordinator) -> Result<bool> {
    let intent = &record.intent;
    if let Some(saved) = &record.progress.evidence
        && saved.root != location(home)?
    {
        return Ok(true);
    }
    let (id, born) = home.directory_id()?;
    let sid = car_platform::kernel::user_sid().ok_or(Unreadable::Denied)?;
    if id != intent.home || born != intent.created || sid != intent.user {
        return Ok(true);
    }
    if let Some((bytes, _)) = home.read(JOURNAL, 1024 * 1024)? {
        // One that cannot be read names no other folder.
        let here = home.path().to_str().ok_or(Fault::Damaged)?;
        return Ok(Journal::previous_root(&bytes, here).unwrap_or(false));
    }
    Ok(false)
}

/// Whether an installer that keeps no such record has finished here since. Until an installation ends its `app` is
/// tagged, whoever began it: a whole one without the tag, that is not the one this run found, was put there after it.
pub(super) fn superseded(home: &Folder, record: &Coordinator) -> Result<bool> {
    let p = &record.progress;
    let Some(saved) = p.evidence.as_ref() else {
        return Ok(false);
    };
    // Once this run has begun to check, its own files may stand there without the tag as well.
    let ours = if matches!(p.phase, Checking | Complete) {
        record.intent.target.as_ref().is_none_or(|target| {
            version(home).as_ref() == Some(&target.version)
                && edition(home).ok() == Some(target.edition)
        })
    } else {
        !p.pending
    };
    Ok(!ours
        && file(home, records::MANIFEST)?
        && home.inspect(Path::new(records::TAG))?.is_none()
        && home.inspect(Path::new(JOURNAL))?.is_none()
        && fingerprint(home, "app")? != saved.trees[0])
}

/// End what that run still planned. Accounts it had set aside to delete go back: that was approved for a change which
/// is no longer the last one.
pub(super) fn let_go(home: &Folder, record: &Coordinator, out: &mut dyn Output) -> Result<()> {
    let name = format!(".accounts-{:032x}", record.intent.transaction);
    give_back(home, Path::new(&name), out)?;
    Ok(Records::retire(home, PHASE)?)
}

pub(super) fn give_back(home: &Folder, staged: &Path, out: &mut dyn Output) -> Result<()> {
    if home.inspect(staged)?.is_some() {
        let back = crate::forward::setup::set_back(home, staged)?;
        say(
            out,
            M::AccountsChanged(Location(&home.path().join(back).to_string_lossy())),
        );
    }
    let mut note = staged.as_os_str().to_owned();
    note.push(home::APPROVED);
    Ok(home.retire(Path::new(&note))?)
}

// The runtime carries no independent release number. Save the two content
// manifests together so a runtime cannot qualify by filenames alone.
pub(in crate::forward) fn manifest(home: &Folder) -> Result<String> {
    let tag = Path::new(records::TAG).file_name().ok_or(Fault::Damaged)?;
    let app = home
        .child_folder(Path::new("app"))?
        .tree_manifest(Some(Path::new(tag)))?;
    let runtime = home
        .child_folder(Path::new("runtime"))?
        .tree_manifest(None)?;
    Ok(hex(&sha256(&[app, runtime].concat())))
}

pub(super) fn complete(home: &Folder, record: &Coordinator) -> Result<bool> {
    if record.progress.phase == Verified {
        return Ok(home.inspect(Path::new(JOURNAL))?.is_none());
    }
    for required in home::REQUIRED[..4].iter().chain(home::WATCHER.iter()) {
        require(file(home, required)?)?;
    }
    let release = Release {
        version: version(home).ok_or(Fault::Damaged)?,
        edition: edition(home)?,
    };
    let proof = record.progress.evidence.as_ref().ok_or(Fault::Damaged)?;
    let found = manifest(home)?;
    let i = &record.intent;
    Ok(
        (i.source.as_ref() == Some(&release) && proof.manifests[0] == found)
            || (i.target.as_ref() == Some(&release) && proof.manifests[1] == found),
    )
}

pub(in crate::forward) fn detach(
    home: &Folder,
    record: &Coordinator,
    proof: &VerifiedHome<'_>,
) -> Result<()> {
    let store = Store::inspect_only(proof, home)?;
    let (bytes, _) = home.read(PHASE, 2 * 1024 * 1024)?.ok_or(Fault::Damaged)?;
    require(Coordinator::read(&bytes)? == *record && complete(home, record)?)?;
    if record.progress.phase == Verified {
        Records::retire(home, PHASE)?;
        return Ok(());
    }
    // Keep old material outside the sweeper vocabulary. Keep the private
    // record until last, including across a second interruption.
    if let Some((bytes, _)) = home.read(JOURNAL, 1024 * 1024)? {
        Journal::previous_root(&bytes, home.path().to_str().ok_or(Fault::Damaged)?)?;
    }
    for aside in store.inventory()?.asides {
        home.preserve(Path::new(&aside.name()))?;
    }
    for name in ROOTS.map(|r| r.backup()).iter().map(String::as_str).chain([
        SETTINGS_BACKUP,
        records::PENDING,
        records::CHOICE,
        records::TAG,
        PICK,
        JOURNAL,
        PHASE,
    ]) {
        let path = Path::new(name);
        if home.inspect(path)?.is_some() {
            home.preserve(path)?;
        }
    }
    Ok(())
}

/// Neither version is whole here. Set aside, under names that nothing sweeps, all
/// that the interrupted run left, and leave the next setup only the public line
/// that says what was installed. The approvals stay behind with the record.
pub(super) fn take_over(
    home: &Folder,
    record: &Coordinator,
    proof: &VerifiedHome<'_>,
) -> Result<()> {
    let store = Store::inspect_only(proof, home)?;
    let (bytes, _) = home.read(PHASE, 2 * 1024 * 1024)?.ok_or(Fault::Damaged)?;
    require(Coordinator::read(&bytes)? == *record)?;
    let (i, p) = (&record.intent, &record.progress);
    let saved = p.evidence.as_ref().ok_or(Fault::Damaged)?;
    let copied = match p.phase {
        TreesCopied => p.checkpoint == Checkpoint::Completed,
        RootsReplacing | SetupStarting | SetupAccepted | Committing | Checking | Complete => true,
        _ => false,
    };
    let choice = if saved.fresh {
        Choice::New
    } else if saved.keep {
        Choice::Keep
    } else {
        Choice::Set
    };
    let pending = if let Some(source) = &i.source {
        let release = i.target.as_ref().filter(|_| copied).unwrap_or(source);
        let origin = Origin::Existing(release.edition);
        Pending::new(origin, i.running, i.skip_startup, &release.version, None)
    } else {
        let origin = if saved.returning {
            Origin::Returning
        } else {
            Origin::First
        };
        Pending::new(origin, i.running, i.skip_startup, "", Some(choice))
    };
    for tree in ["app", "runtime"] {
        let path = Path::new(tree);
        if home.inspect(path)?.is_some() {
            home.preserve(path)?;
        }
    }
    store.save(&pending, choice)?;
    for aside in store.inventory()?.asides {
        home.preserve(Path::new(&aside.name()))?;
    }
    for name in ROOTS.map(|r| r.backup()).iter().map(String::as_str).chain([
        SETTINGS_BACKUP,
        PICK,
        JOURNAL,
        PHASE,
    ]) {
        let path = Path::new(name);
        if home.inspect(path)?.is_some() {
            home.preserve(path)?;
        }
    }
    Ok(())
}
