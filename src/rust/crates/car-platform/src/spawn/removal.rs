//! The temporary uninstaller and the handles that outlive its image.
use super::{Child, Spawn, SystemStarter, inheritable_copy, nt};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, OwnedHandle},
    },
    path::Path,
};
use windows::Win32::Foundation::HANDLE;

use crate::deployment::Folder;
use std::{
    io::ErrorKind,
    os::windows::{fs::MetadataExt, io::FromRawHandle},
    path::PathBuf,
};
use windows::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE, UNICODE_STRING},
    Storage::FileSystem::*,
    System::IO::IO_STATUS_BLOCK,
};

pub const PREFIX: &str = "CodexAutoResume-Uninstall-";
const PROGRAM: &str = "CodexAutoResumeSettings.exe";
const OPEN: u32 = FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0;
const ACCESS: u32 = DELETE.0 | FILE_READ_ATTRIBUTES.0;

fn attributes(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(OPEN)
        .open(path)
}

// FILE_CREATE returns the actual object we created. A separate create and
// open by name would give a replacement a chance to become the original.
fn fresh(parent: &File, leaf: &str, directory: bool) -> io::Result<File> {
    use windows::Win32::Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        PSECURITY_DESCRIPTOR,
    };
    let sid = crate::kernel::user_sid().ok_or(ErrorKind::PermissionDenied)?;
    let rules = windows::core::HSTRING::from(format!("O:{sid}D:P(A;OICI;FA;;;{sid})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let mut text = super::wide(leaf);
    let size = u16::try_from(text.len() * 2).map_err(|_| ErrorKind::InvalidInput)?;
    let name = UNICODE_STRING {
        Length: size,
        MaximumLength: size,
        Buffer: windows::core::PWSTR(text.as_mut_ptr()),
    };
    let mut file = HANDLE::default();
    let mut status = IO_STATUS_BLOCK::default();
    const DIRECTORY_FILE: u32 = 1;
    const DELETE_ON_CLOSE: u32 = 0x1000;
    let (access, kind) = if directory {
        (FILE_LIST_DIRECTORY.0, DIRECTORY_FILE | DELETE_ON_CLOSE)
    } else {
        (
            (GENERIC_READ | GENERIC_WRITE).0,
            nt::FILE_NON_DIRECTORY_FILE,
        )
    };
    // SAFETY: fixed single-component names, a live parent, and a self-relative
    // descriptor kept through creation. Own only the handle returned on success.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rules,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let security = crate::win::Local::new(descriptor.0).ok_or(ErrorKind::InvalidData)?;
        let object = nt::ObjectAttributes {
            length: size_of::<nt::ObjectAttributes>() as u32,
            root_directory: HANDLE(parent.as_raw_handle()),
            object_name: &name,
            attributes: 0x40,
            security_descriptor: security.ptr(),
            security_quality_of_service: std::ptr::null(),
        };
        let rc = nt::NtCreateFile(
            &mut file,
            access | nt::SYNCHRONIZE | ACCESS,
            &object,
            &mut status,
            std::ptr::null(),
            0,
            (FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0,
            nt::FILE_CREATE,
            kind | nt::FILE_SYNCHRONOUS_IO_NONALERT | FILE_FLAG_OPEN_REPARSE_POINT.0,
            std::ptr::null(),
            0,
        );
        if rc.0 < 0 {
            return Err(nt::refused(rc));
        }
        Ok(File::from_raw_handle(file.0))
    }
}

fn arm(file: &File) -> io::Result<File> {
    // SAFETY: reopen this exact live object, never arm a path looked up again.
    unsafe {
        let handle = ReOpenFile(
            HANDLE(file.as_raw_handle()),
            ACCESS,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_DELETE_ON_CLOSE | FILE_FLAG_OPEN_REPARSE_POINT,
        )?;
        Ok(File::from_raw_handle(handle.0))
    }
}

// Windows closes an ended process's handles from the lowest value up, and a
// folder goes only when it is empty. Give the copies rising values, so that
// the image goes before its folder, and its note last, whatever values were free.
fn rising(files: &[&File]) -> io::Result<Vec<OwnedHandle>> {
    let mut passed = Vec::new();
    let mut copies: Vec<OwnedHandle> = Vec::new();
    for file in files {
        loop {
            let copy = inheritable_copy(HANDLE(file.as_raw_handle()))?;
            if copies
                .last()
                .is_none_or(|last| last.as_raw_handle() < copy.as_raw_handle())
            {
                copies.push(copy);
                break;
            }
            passed.push(copy); // Held, so that its value is not given again.
        }
    }
    Ok(copies)
}

fn stamp(file: &File, dir: bool) -> io::Result<String> {
    let meta = file.metadata()?;
    let info = crate::files::inspect_handle(file).ok_or(ErrorKind::InvalidData)?;
    if meta.is_dir() != dir
        || (!dir && (!meta.is_file() || info.nNumberOfLinks != 1))
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(format!(
        "{:08x}{:08x}{:08x}{:016x}",
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        meta.creation_time()
    ))
}

const PAIR: &str = "CAR_REMOVAL_HANDLES";
struct Pair {
    image: File,
    folder: File,
}

impl Pair {
    fn inherited(text: &str) -> Option<(Self, Option<File>, &str)> {
        let fields: Vec<_> = text.split_whitespace().collect();
        let [image, folder, note, parent] = fields[..] else {
            return None;
        };
        let copy = |s: &str| {
            let value = s.parse::<usize>().ok()?;
            if value == 0 || value > u32::MAX as usize || value % 4 != 0 {
                return None;
            }
            Some(File::from(inheritable_copy(HANDLE(value as *mut _)).ok()?))
        };
        let pair = Self {
            image: copy(image)?,
            folder: copy(folder)?,
        };
        // Without its note the copy is removed all the same.
        Some((pair, copy(note), parent))
    }

    // It outlives this program by some seconds: until then the image is in use
    // and cannot go.
    fn holder() -> io::Result<Spawn> {
        let system = crate::setup::system_directory()?;
        let program = system.join("ping.exe");
        Ok(Spawn::new([
            program.to_str().ok_or(io::ErrorKind::InvalidData)?,
            "-n",
            "11",
            "127.0.0.1",
        ])
        .with_program_quoted()
        .with_cwd(&system))
    }

    fn start(&self, plan: Spawn, note: Option<&File>, parent: Option<&str>) -> io::Result<Child> {
        super::launch_guard(plan.argv()).map_err(io::Error::other)?;
        self.hand(plan, note, parent)
    }

    fn hand(
        &self,
        mut plan: Spawn,
        note: Option<&File>,
        parent: Option<&str>,
    ) -> io::Result<Child> {
        let files: Vec<_> = [&self.image, &self.folder]
            .into_iter()
            .chain(note)
            .collect();
        let copies = rising(&files)?;
        let handles: Vec<_> = copies.iter().map(|h| HANDLE(h.as_raw_handle())).collect();
        let mut env: Vec<_> = std::env::vars_os()
            .filter(|(k, _)| !k.eq_ignore_ascii_case(PAIR))
            .collect();
        if let Some(parent) = parent {
            let note = handles[2..].first().map_or(0, |h| h.0 as usize);
            env.push((
                PAIR.into(),
                format!(
                    "{} {} {note} {parent}",
                    handles[0].0 as usize, handles[1].0 as usize
                )
                .into(),
            ));
        }
        plan = plan.with_env(env);
        SystemStarter
            .start_with_handles(&plan, false, &handles)
            .map_err(|e| match e {
                super::SpawnError::Os(e) => e,
                other => io::Error::other(other),
            })
    }
}

mod location;
mod note;
use location::choose_root;
use note::Note;

pub fn temporary_root() -> PathBuf {
    let root = choose_root(&std::env::temp_dir(), records);
    crate::setup::long_path(&root).unwrap_or(root)
}

/// Where the note of a copy is kept: this account's local data folder.
pub fn records() -> Option<PathBuf> {
    crate::realengine::known(&windows::Win32::UI::Shell::FOLDERID_LocalAppData).map(PathBuf::from)
}

fn check(condition: bool) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

/// The copy stays owned through the foreground grant, including launch failure.
/// The note is dropped after the copy it names.
pub struct Temporary {
    // Nobody renames the temporary folder until the copy runs.
    _pin: Option<Folder>,
    parent_id: String,
    pair: Pair,
    note: Option<Note>,
    plan: Spawn,
    source: PathBuf,
}

impl Temporary {
    /// `notes`, where there is one, is where a copy cut off is told from any
    /// other folder. A copy is made without it too.
    pub fn prepare(exe: &Path, home: &Path, temp: &Path, notes: Option<&Path>) -> io::Result<Self> {
        let parent = location::local(temp).ok();
        let parent_id = parent_stamp(temp)?;
        let leaf = format!(
            "{PREFIX}{}",
            crate::random::token_hex(16).map_err(|_| ErrorKind::Other)?
        );
        let path = temp.join(&leaf);
        let image = path.join(PROGRAM);
        // The installed program is only read. A second hard link to it is
        // nobody's harm: just the copy, which is deleted, must have one name.
        let mut source = File::open(exe)?;
        // Each thing is noted before the next is made, so that whatever a cut
        // leaves is known again. Declared before them, the note goes last.
        let mut note = parent
            .as_ref()
            .zip(notes)
            .and_then(|(temp, notes)| Note::begin(temp, notes, &leaf).ok());
        let pair = if parent.is_some() {
            let folder = fresh(&attributes(temp)?, &leaf, true)?;
            note = note.and_then(|note| note.add(&folder, true).ok());
            let mut out = fresh(&folder, PROGRAM, false)?;
            note = note.and_then(|note| note.add(&out, false).ok());
            let mut written = || -> io::Result<File> {
                io::copy(&mut source, &mut out)?;
                arm(&out)
            };
            let image_handle = match written() {
                Ok(file) => file,
                Err(e) => {
                    let _ = crate::setup::dispose(&out);
                    return Err(e);
                }
            };
            drop(out);
            Pair {
                image: image_handle,
                folder,
            }
        } else {
            location::compatible(&path, &mut source)?
        };
        pair.verify(&image)?;
        let plan = Spawn::new([
            image.to_str().ok_or(ErrorKind::InvalidData)?,
            "--uninstall-from",
            home.to_str().ok_or(ErrorKind::InvalidData)?,
            &std::process::id().to_string(),
        ])
        .with_program_quoted()
        .with_cwd(&path);
        Ok(Self {
            _pin: parent,
            parent_id,
            pair,
            note,
            plan,
            source: exe.to_owned(),
        })
    }

    pub fn plan(&self) -> &Spawn {
        &self.plan
    }

    pub fn launch(&self) -> io::Result<u32> {
        check(self.source == std::env::current_exe()?)?;
        self.launch_with(|note| {
            self.pair
                .start(self.plan.clone(), note, Some(&self.parent_id))
                .map(|child| child.id())
        })
    }

    fn launch_with(&self, start: impl FnOnce(Option<&File>) -> io::Result<u32>) -> io::Result<u32> {
        let image = Path::new(&self.plan.argv()[0]);
        self.pair.verify_transfer(image, &self.parent_id)?;
        let started = start(self.note.as_ref().map(Note::file))?;
        if let Some(note) = &self.note {
            note.leave();
        }
        Ok(started)
    }
}

impl Pair {
    fn verify(&self, image: &Path) -> io::Result<()> {
        let path = image.parent().ok_or(ErrorKind::InvalidData)?;
        check(stamp(&attributes(path)?, true)? == stamp(&self.folder, true)?)?;
        check(stamp(&attributes(image)?, false)? == stamp(&self.image, false)?)
    }
}

fn parent_stamp(path: &Path) -> io::Result<String> {
    // The original temporary root can be redirected. Only its existing
    // directory is resolved here. Neither child may be a reparse point.
    let root = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)?;
    stamp(&root, true)
}

impl Pair {
    fn verify_transfer(&self, image: &Path, parent: &str) -> io::Result<()> {
        let dir = image.parent().ok_or(ErrorKind::InvalidData)?;
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(ErrorKind::InvalidData)?;
        check(
            image.file_name().is_some_and(|leaf| leaf == PROGRAM)
                && name.strip_prefix(PREFIX).is_some_and(|token| {
                    token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
                }),
        )?;
        check(parent_stamp(dir.parent().ok_or(ErrorKind::InvalidData)?)? == parent)?;
        self.verify(image)
    }
}

/// The copy checks the original handles before showing removal, then
/// checks again before handoff. It never needs to rediscover the notes
/// directory, even if that directory supplied the local temporary root.
pub struct Cleanup {
    pair: Pair,
    image: PathBuf,
    parent: String,
    note: Option<Note>,
}

impl Cleanup {
    pub fn receive() -> io::Result<Self> {
        let text = std::env::var(PAIR).map_err(|_| ErrorKind::InvalidData)?;
        Self::checked(std::env::current_exe()?, &text)
    }

    fn checked(image: PathBuf, text: &str) -> io::Result<Self> {
        let (pair, note, parent) = Pair::inherited(text).ok_or(ErrorKind::InvalidData)?;
        pair.verify_transfer(&image, parent)?;
        let note = note.and_then(|file| {
            let leaf = image.parent()?.file_name()?.to_str()?;
            Note::received(file, leaf, parent, &pair)
        });
        Ok(Self {
            pair,
            image,
            parent: parent.to_owned(),
            note,
        })
    }

    pub fn root(&self) -> &Path {
        self.image
            .parent()
            .and_then(Path::parent)
            .expect("verified direct copy")
    }

    pub fn recorded(&self) -> bool {
        self.note.is_some()
    }

    pub fn finish(&self) -> io::Result<()> {
        self.hand_over(|pair, plan, note| pair.start(plan, note, None))
    }

    fn hand_over(
        &self,
        hold: impl FnOnce(&Pair, Spawn, Option<&File>) -> io::Result<Child>,
    ) -> io::Result<()> {
        self.pair.verify_transfer(&self.image, &self.parent)?;
        let note = self.note.as_ref();
        hold(&self.pair, Pair::holder()?, note.map(Note::file))?;
        // The holder has all three. Only now does the note go with the copy:
        // where it was refused, or is cut off itself, the note stays.
        note.map_or(Ok(()), Note::retire)
    }
}

#[cfg(test)]
mod tests;
