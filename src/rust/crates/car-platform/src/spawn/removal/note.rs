//! The note of a copy, by which it is found and removed once it has ended. It
//! is written before each thing it names is filled, held open while its copy
//! lives, and goes when the copy is cleared.
use super::{
    ACCESS, File, Folder, OPEN, PREFIX, PROGRAM, Pair, attributes, check, fresh, location, stamp,
};
use crate::setup::dispose;
use std::{
    cell::Cell,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::windows::fs::{FileExt, OpenOptionsExt},
    path::Path,
};
use windows::Win32::{Foundation::GENERIC_READ, Storage::FileSystem::FILE_SHARE_READ};

const SUFFIX: &str = ".pending";
const ID: usize = 40;
const LONGEST: u64 = 256;

fn head(leaf: &str, parent: &str) -> String {
    format!("1 {leaf} {parent}")
}

/// Taken back when it is dropped, unless its copy was handed on.
pub(super) struct Note {
    file: File,
    left: Cell<bool>,
}

impl Note {
    /// Nothing of the copy is made yet. Without a note it is made all the same.
    pub(super) fn begin(temp: &Folder, notes: &Path, leaf: &str) -> io::Result<Self> {
        let roots = Roots::open(temp, notes)?;
        roots.recover();
        let folder = attributes(roots.notes.path())?;
        let note = Self {
            file: fresh(&folder, &format!("{leaf}{SUFFIX}"), false)?,
            left: Cell::new(false),
        };
        note.write(&head(leaf, &roots.parent))?;
        Ok(note)
    }

    /// `file` was just made, and is still empty.
    pub(super) fn add(self, file: &File, dir: bool) -> io::Result<Self> {
        self.write(&format!(" {}", stamp(file, dir)?))?;
        Ok(self)
    }

    fn write(&self, text: &str) -> io::Result<()> {
        (&self.file).write_all(text.as_bytes())?;
        self.file.sync_all()
    }

    /// A handle this program was given: the note of this copy, or nothing.
    pub(super) fn received(file: File, leaf: &str, parent: &str, pair: &Pair) -> Option<Self> {
        let text = format!(
            "{} {} {}",
            head(leaf, parent),
            stamp(&pair.folder, true).ok()?,
            stamp(&pair.image, false).ok()?
        );
        stamp(&file, false).ok()?;
        let mut found = vec![0; text.len() + 1];
        let read = file.seek_read(&mut found, 0).ok()?;
        (found[..read] == *text.as_bytes()).then_some(Self {
            file,
            left: Cell::new(true),
        })
    }

    pub(super) fn file(&self) -> &File {
        &self.file
    }

    /// The copy runs, and has this note.
    pub(super) fn leave(&self) {
        self.left.set(true);
    }

    /// Gone with the last handle to it, so an interruption before then keeps it.
    pub(super) fn retire(&self) -> io::Result<()> {
        dispose(&self.file)
    }
}

impl Drop for Note {
    fn drop(&mut self) {
        if !self.left.replace(true) {
            let _ = self.retire();
        }
    }
}

pub(super) struct Roots<'a> {
    temp: &'a Folder,
    notes: Folder,
    parent: String,
}

impl<'a> Roots<'a> {
    pub(super) fn open(temp: &'a Folder, notes: &Path) -> io::Result<Self> {
        Ok(Self {
            temp,
            notes: location::local(notes)?,
            parent: stamp(&attributes(temp.path())?, true)?,
        })
    }

    fn read(&self, leaf: &str) -> io::Result<(File, String)> {
        check(leaf.strip_prefix(PREFIX).is_some_and(|token| {
            token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
        }))?;
        let path = self.notes.path().join(format!("{leaf}{SUFFIX}"));
        // The holder of a live note has write and delete access to it.
        let mut note = OpenOptions::new()
            .access_mode(ACCESS | GENERIC_READ.0)
            .custom_flags(OPEN)
            .share_mode(FILE_SHARE_READ.0)
            .open(&path)?;
        stamp(&note, false)?;
        let sid = crate::kernel::user_sid().ok_or(ErrorKind::PermissionDenied)?;
        let acl = crate::acl::security(&path).ok_or(ErrorKind::PermissionDenied)?;
        check(
            acl.owner == sid
                && acl.entries.is_some_and(|entries| {
                    !entries.is_empty() && entries.iter().all(|ace| ace.sid == sid)
                }),
        )?;
        check(note.metadata()?.len() <= LONGEST)?;
        let mut text = String::new();
        note.read_to_string(&mut text)?;
        Ok((note, text))
    }

    pub(super) fn retry(&self, leaf: &str) -> io::Result<()> {
        let (note, content) = self.read(leaf)?;
        // Power that goes while a line is written leaves it short, or NULs.
        let text = content.trim_end_matches('\0');
        let head = head(leaf, &self.parent);
        let Some(ids) = text.strip_prefix(&head) else {
            // Cut in its first words, before anything was made.
            check(head.starts_with(text))?;
            return dispose(&note);
        };
        let (folder_id, image_id) = ids_of(ids)?;
        let path = self.temp.path().join(leaf);
        // No delete or write sharing. A live copy or another cleanup wins.
        let open = |path: &Path| match OpenOptions::new()
            .access_mode(ACCESS)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(OPEN)
            .open(path)
        {
            Ok(file) => Ok(Some(file)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        };
        if let Some(folder) = open(&path)? {
            let found = stamp(&folder, true)?;
            // The name alone, which nobody else knew, is enough for a folder
            // that must be empty, and an identified folder for an empty image.
            let known = folder_id.is_some_and(|id| id == found);
            check(known || folder_id.is_none())?;
            for item in fs::read_dir(&path)? {
                check(known && item?.file_name() == PROGRAM)?;
            }
            if let Some(image) = open(&path.join(PROGRAM))? {
                let found = stamp(&image, false)?;
                check(match image_id {
                    Some(id) => id == found,
                    None => known && image.metadata()?.len() == 0,
                })?;
                dispose(&image)?;
            }
            dispose(&folder)?;
        }
        dispose(&note)
    }

    pub(super) fn recover(&self) {
        if let Ok(entries) = fs::read_dir(self.notes.path()) {
            for item in entries.flatten() {
                let name = item.file_name();
                if let Some(leaf) = name.to_str().and_then(|s| s.strip_suffix(SUFFIX)) {
                    let _ = self.retry(leaf);
                }
            }
        }
    }
}

/// The folder's and the image's identities, as far as they were written: each
/// is there in full before the thing after it is made.
fn ids_of(text: &str) -> io::Result<(Option<&str>, Option<&str>)> {
    let whole = |id: &str| -> io::Result<bool> {
        check(id.len() <= ID && id.bytes().all(|b| b.is_ascii_hexdigit()))?;
        Ok(id.len() == ID)
    };
    let fields: Vec<_> = text.split(' ').collect();
    match fields[..] {
        [""] => Ok((None, None)),
        ["", folder] => Ok((whole(folder)?.then_some(folder), None)),
        ["", folder, image] => {
            check(whole(folder)?)?;
            Ok((Some(folder), whole(image)?.then_some(image)))
        }
        _ => Err(ErrorKind::InvalidData.into()),
    }
}
