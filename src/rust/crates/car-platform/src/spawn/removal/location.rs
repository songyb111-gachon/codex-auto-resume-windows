//! Prefer a local temporary directory whose ancestors can all be pinned.
use super::*;
use std::path::{Component, Prefix};

fn fixed(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let drive = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    // SAFETY: a terminated local drive root, without a user-supplied suffix.
    unsafe { GetDriveTypeW(windows::core::PCWSTR(drive.as_ptr())) == 3 }
}

pub(super) fn local(path: &Path) -> io::Result<Folder> {
    check(path.is_absolute() && fixed(path))?;
    Folder::open(path)
}

pub(super) fn choose_root(temp: &Path, personal: impl FnOnce() -> Option<PathBuf>) -> PathBuf {
    if local(temp).is_ok() {
        return temp.to_owned();
    }
    if let Some(base) = personal() {
        for candidate in [base.join("Temp"), base] {
            if let Ok(pin) = local(&candidate)
                && let Some(sid) = crate::kernel::user_sid()
                && crate::acl::security(pin.path()).is_some_and(|acl| acl.owner == sid)
                && OpenOptions::new()
                    .access_mode(FILE_ADD_SUBDIRECTORY.0)
                    .custom_flags(OPEN)
                    .open(pin.path())
                    .is_ok()
            {
                return candidate;
            }
        }
    }
    temp.to_owned()
}

// The original temporary directory is the last resort when local storage
// is unavailable. Pin the fresh child and create the image exclusively.
// No recovery by path is allowed on this route.
pub(super) fn compatible(path: &Path, source: &mut File) -> io::Result<Pair> {
    check(path.is_absolute())?;
    fs::create_dir(path)?;
    let folder = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags(OPEN)
        .open(path)?;
    stamp(&folder, true)?;
    let name = path.join(PROGRAM);
    let mut out = File::create_new(&name)?;
    io::copy(source, &mut out)?;
    let image = arm(&out).or_else(|_| attributes(&name))?;
    check(stamp(&out, false)? == stamp(&image, false)?)?;
    Ok(Pair { image, folder })
}
