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

// Windows itself or an administrator made many a profile's folders.
pub(super) fn trusted(owner: &str, user: &str) -> bool {
    [user, "S-1-5-18", "S-1-5-32-544"].contains(&owner)
}

pub(super) fn choose_root(temp: &Path, personal: impl FnOnce() -> Option<PathBuf>) -> PathBuf {
    if local(temp).is_ok() {
        return temp.to_owned();
    }
    if let Some(base) = personal() {
        for candidate in [base.join("Temp"), base] {
            if let Ok(pin) = local(&candidate)
                && let Some(sid) = crate::kernel::user_sid()
                && crate::acl::security(pin.path()).is_some_and(|acl| trusted(&acl.owner, &sid))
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
    let made = fill(path, source);
    if made.is_err() {
        // Only an empty folder goes this way.
        let _ = fs::remove_dir(path);
    }
    made
}

fn fill(path: &Path, source: &mut File) -> io::Result<Pair> {
    // The folder goes with the last handle to it, and only where it is empty.
    // Until then nobody renames it. Where a share cannot do that, it stays.
    let hold = |access: u32, more: u32| {
        OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY.0 | access)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
            .custom_flags(OPEN | more)
            .open(path)
    };
    let folder =
        hold(ACCESS, FILE_FLAG_DELETE_ON_CLOSE.0).or_else(|_| hold(FILE_READ_ATTRIBUTES.0, 0))?;
    stamp(&folder, true)?;
    let name = path.join(PROGRAM);
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_WRITE.0 | ACCESS)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(&name)?;
    let image = io::copy(source, &mut out)
        .and_then(|_| arm(&out).or_else(|_| attributes(&name)))
        .and_then(|image| {
            check(stamp(&out, false)? == stamp(&image, false)?)?;
            Ok(image)
        });
    if image.is_err() {
        let _ = crate::setup::dispose(&out);
    }
    Ok(Pair {
        image: image?,
        folder,
    })
}
