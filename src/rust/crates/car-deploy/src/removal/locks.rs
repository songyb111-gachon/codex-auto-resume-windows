//! Shared home locks are optional cleanup. A denied open, an unreadable
//! directory, or another installation holding a lock cannot fail removal.
use super::*;
use car_platform::deployment::Evidence;

fn lock(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(stem) = lower.strip_suffix(".lock") else {
        return false;
    };
    let hex = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    hex(stem, 64)
        || stem
            .strip_prefix("id-")
            .and_then(|s| s.split_once('-'))
            .is_some_and(|(drive, id)| hex(drive, 8) && hex(id, 16))
}

fn below(parent: &Folder, name: &str, out: &mut dyn Output) -> Answer<Option<Folder>> {
    let path = Path::new(name);
    match Home::inspect(parent, path)? {
        None => Ok(None),
        Some(Kind::Directory) => parent.child_folder(path).map(Some).map_err(unreadable),
        Some(Kind::Link) => {
            say(
                out,
                M::SkipLink(Location(&parent.path().join(path).to_string_lossy())),
            );
            Err(Unreadable::Invalid)
        }
        _ => Err(Unreadable::Changed),
    }
}

fn empty(parent: &Folder, name: &str, dir: Folder) -> Answer<bool> {
    if !data::children(&dir)?.is_empty() {
        return Ok(false);
    }
    let (id, born) = dir.directory_id().map_err(unreadable)?;
    drop(dir);
    parent
        .retire_member(Path::new(name), &Evidence::Folder(id, born))
        .map_err(unreadable)?;
    Ok(true)
}

fn sweep(local: &Folder, out: &mut dyn Output) -> Answer<()> {
    let top_name = "codex-auto-resume";
    let Some(top) = below(local, top_name, out)? else {
        return Ok(());
    };
    let folder = top.path().join("homes");
    let path = Location(&folder.to_string_lossy());
    let mut held = 0;
    if let Some(dir) = below(&top, "homes", out)? {
        for name in data::children(&dir)? {
            let child = Path::new(&name);
            if lock(&name)
                && let Ok(id @ Evidence::File { size: 0, .. }) = dir.evidence(child)
            {
                // retire_member rechecks identity and opens exclusively.
                if dir.retire_member(child, &id).is_ok() {
                    continue;
                }
                held += 1;
            }
            say(
                out,
                M::Path(Location(&folder.join(child).to_string_lossy())),
            );
        }
        if !empty(&top, "homes", dir)? {
            say(
                out,
                if held > 0 {
                    M::LocksHeld(held, path)
                } else {
                    M::OtherFiles(path)
                },
            );
            return Ok(());
        }
    }
    let _ = empty(local, top_name, top);
    say(out, M::LocksRemoved(path));
    Ok(())
}

pub(super) fn clean(local: Option<&Path>, out: &mut dyn Output) {
    if let Some(local) = local.filter(|p| p.is_absolute()) {
        match Folder::open(local) {
            Ok(dir) if sweep(&dir, out).is_ok() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => say(
                out,
                M::Path(Location(
                    &local.join(r"codex-auto-resume\homes").to_string_lossy(),
                )),
            ),
        }
    }
}
