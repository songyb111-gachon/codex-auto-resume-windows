//! The installer opens each directory without following a reparse point and keeps
//! the ancestors open without delete sharing until it finishes using the child.
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

pub mod codex;
mod dashboard;
mod programs;
pub use dashboard::close_dashboard;
mod replacement;
pub use replacement::Evidence;
mod settings;
pub use programs::{FileUse, MAX_PROGRAMS, Program, child_created, programs, release_launcher};

const OPEN: u32 = FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0;
const SHARE: u32 = FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0;
const DEPTH: usize = 128;

/// A virus scanner or the search index opens what was just written, and until it lets go Windows refuses a move with
/// "access denied" or "used by another process". The move is asked again, for two seconds at most.
fn patiently(mut ask: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..40 {
        match ask() {
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32)) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            done => return done,
        }
    }
    ask()
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Directory,
    File(u64),
    Link,
}

fn kind(file: &File) -> io::Result<Kind> {
    let m = file.metadata()?;
    Ok(
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            Kind::Link
        } else if m.is_dir() {
            Kind::Directory
        } else {
            Kind::File(m.len())
        },
    )
}

fn attributes(path: &Path) -> io::Result<File> {
    examine(path, FILE_READ_ATTRIBUTES.0)
}

/// Windows checks sharing only for a handle that reads, writes or deletes: one that
/// asks for the attributes alone lets the folder be renamed under us.
fn pin(path: &Path) -> io::Result<File> {
    examine(path, FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0)
}

fn examine(path: &Path, access: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(SHARE)
        .custom_flags(OPEN)
        .open(path)
}

fn valid(name: &std::ffi::OsStr) -> io::Result<()> {
    let name = name.to_str().ok_or(ErrorKind::InvalidInput)?;
    if name.is_empty() || name.ends_with([' ', '.']) || name.contains([':', '/', '\\', '\0']) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((base.starts_with("COM") || base.starts_with("LPT"))
        && base.chars().count() == 4
        && base.ends_with([
            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '\u{b9}', '\u{b2}', '\u{b3}',
        ]))
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(())
}

/// Reject parent navigation, streams and device names before opening even the first component.
fn check(path: &Path, absolute: bool) -> io::Result<()> {
    if absolute != path.is_absolute() || path.as_os_str().is_empty() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut parts = path.components();
    if absolute
        && (!matches!(parts.next(),Some(Component::Prefix(v))
        if matches!(v.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
            || parts.next() != Some(Component::RootDir))
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut count = 0;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(ErrorKind::InvalidInput.into());
        };
        valid(name)?;
        count += 1;
    }
    if count == 0 || count > DEPTH {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(())
}

pub struct Folder {
    path: PathBuf,
    pins: Vec<std::sync::Arc<File>>,
}

impl Folder {
    pub fn open(path: &Path) -> io::Result<Self> {
        check(path, true)?;
        Self {
            path: PathBuf::new(),
            pins: Vec::new(),
        }
        .extend(path)
    }

    // Reuse the open ancestor handles across publications. Recheck each
    // pinned object for a changed kind before opening the next component.
    fn below(&self, path: &Path) -> io::Result<Self> {
        for pin in &self.pins {
            if kind(pin)? != Kind::Directory {
                return Err(ErrorKind::InvalidData.into());
            }
        }
        Self {
            path: self.path.clone(),
            pins: self.pins.clone(),
        }
        .extend(path)
    }

    fn extend(mut self, path: &Path) -> io::Result<Self> {
        // Only the last folder needs the stronger handle. Windows renames no folder
        // while anything below it is open, and one above may be closed to listing.
        let last = path.components().count();
        for (n, part) in path.components().enumerate() {
            self.path.push(part.as_os_str());
            if matches!(part, Component::Normal(_)) {
                if self.pins.len() >= DEPTH {
                    return Err(ErrorKind::InvalidInput.into());
                }
                let mut file = attributes(&self.path)?;
                if kind(&file)? == Kind::Directory && n + 1 == last {
                    file = pin(&self.path)?;
                }
                if kind(&file)? != Kind::Directory {
                    return Err(ErrorKind::InvalidData.into());
                }
                self.pins.push(std::sync::Arc::new(file));
            }
        }
        Ok(self)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn parent(&self, child: &Path) -> io::Result<Self> {
        check(child, false)?;
        self.below(child.parent().ok_or(ErrorKind::InvalidInput)?)
    }

    pub fn visible_file(&self, child: &Path) -> io::Result<bool> {
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
        let _guard = self.parent(child)?;
        let file = self.ordinary(child)?;
        Ok(
            file.metadata()?.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0
                == 0
                && crate::files::open_identity(&file).is_some(),
        )
    }

    pub fn inspect(&self, child: &Path) -> io::Result<Option<Kind>> {
        let inspect = || {
            let _guard = self.parent(child)?;
            kind(&attributes(&self.path.join(child))?)
        };
        match inspect() {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            other => other.map(Some),
        }
    }

    pub fn visit(
        &self,
        child: Option<&Path>,
        mut visit: impl FnMut(&str) -> io::Result<bool>,
    ) -> io::Result<()> {
        if let Some(path) = child {
            check(path, false)?;
        }
        let folder = self.below(child.unwrap_or(Path::new("")))?;
        for entry in fs::read_dir(folder.path())? {
            let name = entry?.file_name();
            valid(&name)?;
            if !visit(name.to_str().ok_or(ErrorKind::InvalidData)?)? {
                break;
            }
        }
        Ok(())
    }

    fn ordinary(&self, child: &Path) -> io::Result<File> {
        let _guard = self.parent(child)?;
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(OPEN)
            .open(self.path.join(child))?;
        if !matches!(kind(&file)?, Kind::File(_)) {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(file)
    }

    pub fn header(&self, child: &Path) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.ordinary(child)?.take(256).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn prefix(&self, child: &Path) -> io::Result<(Vec<u8>, u64)> {
        let file = self.ordinary(child)?;
        let length = file.metadata()?.len();
        let mut bytes = Vec::new();
        file.take(72).read_to_end(&mut bytes)?;
        Ok((bytes, length))
    }

    pub fn child_folder(&self, child: &Path) -> io::Result<Self> {
        check(child, false)?;
        self.below(child)
    }

    pub fn directory_id(&self) -> io::Result<(String, u64)> {
        let identity =
            crate::homelock::folder_identity(&self.path).ok_or(ErrorKind::InvalidData)?;
        let created = self
            .pins
            .last()
            .ok_or(ErrorKind::InvalidData)?
            .metadata()?
            .creation_time();
        Ok((identity, created))
    }

    pub fn take_claim(&self) -> io::Result<Option<[u8; 32]>> {
        match crate::setup::take_claim(&self.path, None) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            answer => answer,
        }
    }

    pub fn private_to_installer(&self) -> io::Result<()> {
        let sid = crate::kernel::user_sid().ok_or(ErrorKind::PermissionDenied)?;
        let rules = format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
        if crate::restart::folder_acl(&self.path, &rules) {
            Ok(())
        } else {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    pub fn record(&self, child: &Path, limit: u32) -> io::Result<Option<(Vec<u8>, u64)>> {
        let file = match self.ordinary(child) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        let info = file.metadata()?;
        if info.len() > u64::from(limit) {
            return Err(ErrorKind::InvalidData.into());
        }
        // Room for all of it at once: one that grows holds a large program twice over.
        let mut bytes = Vec::with_capacity(info.len() as usize + 1);
        file.take(u64::from(limit) + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != info.len() {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(Some((bytes, info.last_write_time())))
    }

    pub fn retire(&self, child: &Path) -> io::Result<()> {
        let _guard = self.parent(child)?;
        match self.inspect(child)? {
            None => Ok(()),
            Some(Kind::File(_)) => {
                crate::setup::retire_ordinary(&self.path.join(child), None).map(|_| ())
            }
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    pub fn retained_name(base: &str) -> io::Result<String> {
        let token = crate::random::token_hex(16).map_err(|_| ErrorKind::Other)?;
        Ok(format!("{base}.retained-{token}"))
    }

    /// An abandoned name proves no ownership. Keep the entire entry,
    /// including directories, without opening descendants. Never overwrite.
    pub fn preserve(&self, child: &Path) -> io::Result<()> {
        let _pin = self.parent(child)?;
        let original = self.evidence(child)?;
        let name = child.to_str().ok_or(ErrorKind::InvalidData)?;
        let base = if name.starts_with("app\\") {
            name.replace('\\', "-")
        } else {
            name.to_owned()
        };
        let dest = Self::retained_name(&base)?;
        self.check_entry(child, &original)?;
        crate::files::rename(&self.path.join(child), &self.path.join(&dest))?;
        self.check_entry(Path::new(&dest), &original)
    }

    /// Only the owning adapter may discard a prior temporary. Never truncate it.
    /// Keep the parent pinned from the exclusive create through publication.
    pub fn temporary(&self, child: &Path) -> io::Result<Temporary> {
        let parent = self.parent(child)?;
        let dest = self.path.join(child);
        let mut temp = dest.as_os_str().to_owned();
        temp.push(".writing");
        let temp = PathBuf::from(temp);
        if matches!(self.inspect(child)?, Some(Kind::Link | Kind::Directory)) {
            return Err(ErrorKind::InvalidData.into());
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&temp)?;
        let identity = crate::files::open_identity(&file).ok_or(ErrorKind::InvalidData)?;
        let born = file.metadata()?.creation_time();
        Ok(Temporary {
            file,
            cleanup: Unpublished {
                path: temp,
                identity: Some(identity),
                born,
            },
            parent,
            dest,
        })
    }

    /// For an optional, time-bound note only. A partial note cannot pass
    /// the reader's exact comparison. Never open an existing name for writing.
    pub fn create_note(&self, child: &Path, bytes: &[u8]) -> io::Result<u64> {
        if bytes.len() > 32 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let _guard = self.parent(child)?;
        let mut note = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(self.path.join(child))?;
        note.write_all(bytes)?;
        note.sync_all()?;
        drop(note);
        match self.record(child, 32)? {
            Some((actual, stamp)) if actual == bytes => Ok(stamp),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    pub fn publish(&self, child: &Path, bytes: &[u8], replace: bool) -> io::Result<u64> {
        self.temporary(child)?.flush(bytes)?.publish(replace)
    }
}

/// A temporary cannot replace the live record until the complete body was flushed.
pub struct Temporary {
    // Close our exclusive handle first. Keep the parent pinned through cleanup.
    file: File,
    cleanup: Unpublished,
    parent: Folder,
    dest: PathBuf,
}
struct Unpublished {
    path: PathBuf,
    identity: Option<(u32, u64)>,
    born: u64,
}
impl Drop for Unpublished {
    fn drop(&mut self) {
        if self.identity.is_some() {
            let _ = crate::setup::retire_matching(
                &self.path,
                None,
                self.identity.map(|id| (id, self.born)),
            );
        }
    }
}
pub struct Flushed<'a> {
    staged: Temporary,
    bytes: &'a [u8],
}

impl Temporary {
    pub fn flush(mut self, bytes: &[u8]) -> io::Result<Flushed<'_>> {
        self.file.write_all(bytes)?;
        self.file.sync_all()?;
        Ok(Flushed {
            staged: self,
            bytes,
        })
    }
}
impl Flushed<'_> {
    pub fn publish(self, replace: bool) -> io::Result<u64> {
        let Temporary {
            parent,
            dest,
            mut cleanup,
            file,
        } = self.staged;
        drop(file);
        let temp = &cleanup.path;
        patiently(|| {
            if crate::files::regular_identity(temp) != cleanup.identity
                || attributes(temp)?.metadata()?.creation_time() != cleanup.born
            {
                return Err(ErrorKind::InvalidData.into());
            }
            if replace {
                crate::files::replace(temp, &dest)
            } else {
                crate::files::rename(temp, &dest)
            }
        })?;
        cleanup.identity = None;
        let name = dest.file_name().ok_or(ErrorKind::InvalidData)?;
        let written = parent.ordinary(Path::new(name))?;
        let stamp = written.metadata()?.last_write_time();
        let mut check = Vec::with_capacity(self.bytes.len() + 1);
        written
            .take(self.bytes.len() as u64 + 1)
            .read_to_end(&mut check)?;
        if check != self.bytes {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(stamp)
    }
}
