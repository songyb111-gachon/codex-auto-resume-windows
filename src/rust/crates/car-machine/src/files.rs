//! The product's files: how one is opened, marked as ours, replaced and removed.
//!
//! Every file the product opens goes through [`options`] (or [`read`], [`open`]): shared for reading and writing and never
//! for deleting, so nobody deletes or renames a file while we hold it. The installer's removal of the watcher's locks and
//! the log's rotation count on that, and so do the older versions beside us; `std::fs` alone shares deletion too.

use std::borrow::Cow;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

pub const OWNER_MARKER: &str = ".owned-by-codex-auto-resume";
pub const OWNER_TEXT_ON_DISK: &str =
    "Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.\r\n";

/// Refuse even a link to a sibling. Only absence is permission to create.
pub fn ordinary(path: &Path, directory: bool) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            // Windows symlink_metadata classifies name surrogates (including
            // junctions) as links. A synced placeholder is the file itself.
            if directory {
                meta.is_dir()
            } else {
                meta.is_file()
            }
        }
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

pub fn mark(directory: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let marker = directory.join(OWNER_MARKER);
    if !ordinary(&marker, false) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    if marker.is_file() {
        return Ok(());
    }
    match options().write(true).create_new(true).open(&marker) {
        Ok(mut file) => file.write_all(OWNER_TEXT_ON_DISK.as_bytes()),
        Err(error)
            if error.kind() == std::io::ErrorKind::AlreadyExists
                && ordinary(&marker, false)
                && marker.is_file() =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// The host can need a log even before the core has loaded.
pub fn log_path(home: &Path, name: &str) -> Option<std::path::PathBuf> {
    let logs = home.join("logs");
    if !ordinary(home, true) || !ordinary(&logs, true) {
        return None;
    }
    std::fs::create_dir_all(&logs).ok()?;
    let path = logs.join(name);
    if !ordinary(&logs, true) || !ordinary(&path, false) {
        return None;
    }
    mark(&logs).ok()?;
    Some(path)
}

/// FILE_SHARE_READ | FILE_SHARE_WRITE.
#[cfg(windows)]
const SHARE: u32 = 0x1 | 0x2;

/// The options of an open with our share mode; the caller sets read, write, append, create as it needs.
pub fn options() -> OpenOptions {
    let mut options = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(SHARE);
    }
    options
}

/// The longest name, in UTF-16 units, a call is given as it is written: Windows takes up to 259 (247 of a folder), and
/// SQLite adds `-journal` to a database's.
#[cfg(windows)]
const PLAIN_NAME: usize = 239;

/// A file's name for a call that is not std's (std does this by itself): one that Windows' own limit of 260 characters
/// would refuse in its extended form, `\\?\C:\...` or `\\?\UNC\server\share\...`, made whole first because Windows takes
/// an extended name to the letter; any other as it is. The programs' manifests lift the limit too, but only where the
/// PC allows it (LongPathsEnabled, off by default), so a home under a long folder works on every PC.
/// For opening a file only: a name that is shown, kept or compared is the plain one.
#[cfg(windows)]
pub fn extended(path: &Path) -> Cow<'_, Path> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    let plain = |path: &Path| path.as_os_str().encode_wide().count() <= PLAIN_NAME;
    if path.is_absolute() && plain(path) {
        return Cow::Borrowed(path);
    }
    let whole = match std::path::absolute(path) {
        Ok(whole) if !plain(&whole) => whole,
        _ => return Cow::Borrowed(path),
    };
    let name: Vec<u16> = whole.as_os_str().encode_wide().collect();
    let begins = |text: &str| name.starts_with(&text.encode_utf16().collect::<Vec<u16>>());
    let (prefix, rest) = if begins(r"\\?\") || begins(r"\\.\") {
        return Cow::Borrowed(path);
    } else if begins(r"\\") {
        (r"\\?\UNC", &name[1..])
    } else {
        (r"\\?\", &name[..])
    };
    let long: Vec<u16> = prefix.encode_utf16().chain(rest.iter().copied()).collect();
    Cow::Owned(PathBuf::from(std::ffi::OsString::from_wide(&long)))
}

#[cfg(not(windows))]
pub fn extended(path: &Path) -> Cow<'_, Path> {
    Cow::Borrowed(path)
}

/// `File::open` (read only), with our share mode.
pub fn open(path: impl AsRef<Path>) -> std::io::Result<File> {
    options().read(true).open(path)
}

/// What the name itself stands for, a link not followed, opened only to be asked about: whoever holds the file does not
/// refuse it, and it holds up nobody.
#[cfg(windows)]
pub fn inspect(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const READ_ATTRIBUTES: u32 = 0x80;
    const EVERY_SHARE: u32 = SHARE | 0x4;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    OpenOptions::new()
        .access_mode(READ_ATTRIBUTES)
        .share_mode(EVERY_SHARE)
        .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(windows))]
pub fn inspect(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

/// ERROR_SHARING_VIOLATION: another handle holds the file. ERROR_ACCESS_DENIED: it may not be opened, or is being deleted.
pub const IN_USE: i32 = 32;
pub const DENIED: i32 = 5;

/// `path` made and opened so that nobody else can open it, and deleted by Windows as it is closed, whoever closes it.
pub fn sole(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // GENERIC_WRITE | DELETE, shared with no one, FILE_FLAG_DELETE_ON_CLOSE.
        options
            .access_mode(0x4000_0000 | 0x0001_0000)
            .share_mode(0)
            .custom_flags(0x0400_0000);
    }
    options.write(true).create(true).truncate(false).open(path)
}

/// Why Windows refused a file call, as far as the log, a refusal and the settings' reader tell one from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFault {
    NotFound,
    Denied,
    Exists,
    NotAFolder,
    BrokenPipe,
    Other,
}

impl FileFault {
    pub fn of(error: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        let Some(code) = error.raw_os_error() else {
            return match error.kind() {
                ErrorKind::NotFound => Self::NotFound,
                ErrorKind::PermissionDenied => Self::Denied,
                ErrorKind::AlreadyExists => Self::Exists,
                _ => Self::Other,
            };
        };
        Self::of_code(code)
    }

    /// The groups are those every version so far has reported Windows' codes in.
    pub fn of_code(code: i32) -> Self {
        match code {
            2 | 3 | 15 | 18 | 53 | 67 | 161 | 206 => Self::NotFound,
            5 | 16 | 19..=34 | 36 | 65 | 82 | 83 | 108 | 132 | 158 | 167 => Self::Denied,
            80 | 183 => Self::Exists,
            267 => Self::NotAFolder,
            109 | 232 => Self::BrokenPipe,
            _ => Self::Other,
        }
    }

    /// The word the log and the wire have for it.
    pub const fn class(self) -> &'static str {
        match self {
            Self::NotFound => "FileNotFoundError",
            Self::Denied => "PermissionError",
            Self::Exists => "FileExistsError",
            Self::NotAFolder => "NotADirectoryError",
            Self::BrokenPipe => "BrokenPipeError",
            Self::Other => "OSError",
        }
    }
}

/// `std::fs::read`, with our share mode.
pub fn read(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    let mut file = open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// `std::fs::write` (created or truncated), with our share mode.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(contents.as_ref())
}

// `std::fs::rename` retries MoveFileExW's ERROR_ACCESS_DENIED with a POSIX-semantics rename, which replaces a target
// another handle holds open with FILE_SHARE_DELETE. Ours never may: a held target is refused. The product's binaries hand
// in car-platform's `files::{replace, rename}`, MoveFileExW and nothing more; these two are the defaults with std alone,
// and they refuse the same cases with the same codes.

/// Whether another handle holds `path` open: an open asking DELETE access and sharing nothing fails with a sharing
/// violation (32) while any other handle with any access is open, whatever that handle shares.
fn held(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let probe = OpenOptions::new()
            .access_mode(DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path);
        matches!(probe, Err(error) if error.raw_os_error() == Some(32))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Deletes a file, a read-only one refused (std's `remove_file` removes it all the same).
pub fn unlink(path: impl AsRef<Path>) -> std::io::Result<()> {
    let path = path.as_ref();
    if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.permissions().readonly()) {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    std::fs::remove_file(path)
}

/// Moves `from` over `to`: ERROR_ACCESS_DENIED where another handle holds `to` open.
pub fn replace(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<()> {
    if held(to.as_ref()) {
        return Err(std::io::Error::from_raw_os_error(DENIED));
    }
    std::fs::rename(from, to)
}

/// Moves `from` to `to`: ERROR_ALREADY_EXISTS where there is a `to`.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<()> {
    if std::fs::symlink_metadata(to.as_ref()).is_ok() {
        return Err(std::io::Error::from_raw_os_error(183));
    }
    std::fs::rename(from, to)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// A file held through these opens cannot be deleted or renamed; one held by std's default can.
    #[test]
    fn a_held_file_cannot_be_deleted_or_renamed() {
        let folder = std::env::temp_dir().join(format!("car-machine-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("held");
        write(&path, b"x").unwrap();
        {
            let _held = options().read(true).write(true).open(&path).unwrap();
            assert!(std::fs::remove_file(&path).is_err(), "deleted while held");
            assert!(
                std::fs::rename(&path, folder.join("moved")).is_err(),
                "renamed while held"
            );
            // Reading and writing beside it are shared.
            assert_eq!(read(&path).unwrap(), b"x");
            write(&path, b"y").unwrap();
        }
        {
            let _held = OpenOptions::new().read(true).open(&path).unwrap();
            assert!(
                std::fs::remove_file(&path).is_ok(),
                "std's default shares delete"
            );
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// `replace` refuses a target held open with share-delete, where std's rename replaces it;
    /// `rename` refuses an existing target.
    #[test]
    fn a_held_target_is_not_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder =
            std::env::temp_dir().join(format!("car-machine-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("new"), folder.join("target"));
        std::fs::write(&from, b"new").unwrap();
        std::fs::write(&to, b"old").unwrap();
        {
            let _held = OpenOptions::new()
                .read(true)
                .share_mode(0x1 | 0x2 | 0x4)
                .open(&to)
                .unwrap();
            let refused = replace(&from, &to).unwrap_err();
            assert_eq!(refused.raw_os_error(), Some(5));
        }
        assert_eq!(std::fs::read(&to).unwrap(), b"old");
        assert_eq!(rename(&from, &to).unwrap_err().raw_os_error(), Some(183));
        replace(&from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"new");
        assert!(!from.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The extended form is for a name too long as it is written alone: made whole, once, in both shapes a name has.
    #[test]
    fn only_a_name_past_the_limit_is_extended() {
        let of = |text: &str| extended(Path::new(text)).to_string_lossy().into_owned();
        for units in [100, PLAIN_NAME] {
            let name = format!(r"C:\{}", "\u{ac00}".repeat(units - 3));
            assert_eq!(of(&name), name);
        }
        let long = "\u{ac00}".repeat(PLAIN_NAME - 2);
        assert_eq!(of(&format!(r"C:\{long}")), format!(r"\\?\C:\{long}"));
        assert_eq!(
            of(&format!("C:/a/../b/{long}/.")),
            format!(r"\\?\C:\b\{long}")
        );
        assert_eq!(
            of(&format!(r"\\server\share\{long}")),
            format!(r"\\?\UNC\server\share\{long}")
        );
        let extended = format!(r"\\?\C:\{long}");
        assert_eq!(of(&extended), extended);
        // A relative name is measured where it leads, and stays as it is while that is short.
        assert_eq!(of("settings.json"), "settings.json");
        let folder = std::env::current_dir().unwrap();
        assert_eq!(of(&long), format!(r"\\?\{}\{long}", folder.display()));
        assert_eq!(of(""), "");
    }
}
