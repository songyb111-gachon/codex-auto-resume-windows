//! A new owner may repair complete files but cannot inherit approval to delete.
use super::*;

pub(super) fn location(home: &Folder) -> String {
    hex(&sha256(home.path().as_os_str().as_encoded_bytes()))
}

pub(super) fn changed(home: &Folder, record: &Coordinator) -> Result<bool> {
    let intent = &record.intent;
    if record
        .progress
        .evidence
        .as_ref()
        .is_some_and(|e| e.root != location(home))
    {
        return Ok(true);
    }
    let (id, born) = home.directory_id()?;
    let sid = car_platform::kernel::user_sid().ok_or(Unreadable::Denied)?;
    if id != intent.home || born != intent.created || sid != intent.user {
        return Ok(true);
    }
    if let Some((bytes, _)) = home.read(JOURNAL, 1024 * 1024)? {
        return Ok(Journal::previous_root(
            &bytes,
            home.path().to_str().ok_or(Fault::Damaged)?,
        )?);
    }
    Ok(false)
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
    if home.inspect(Path::new(PICK))?.is_some() {
        return Ok(false);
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
