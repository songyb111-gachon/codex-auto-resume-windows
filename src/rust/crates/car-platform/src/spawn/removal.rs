//! The temporary uninstaller and the two handles that outlive its image.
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
    io::{ErrorKind, Write},
    os::windows::{fs::MetadataExt, io::FromRawHandle},
    path::PathBuf,
};
use windows::Win32::{
    Foundation::{GENERIC_WRITE, UNICODE_STRING},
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
        (GENERIC_WRITE.0, nt::FILE_NON_DIRECTORY_FILE)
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
// the image goes before its folder whatever values were free.
fn rising<const N: usize>(files: [&File; N]) -> io::Result<Vec<OwnedHandle>> {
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
    fn inherited(text: &str) -> Option<(Self, &str, bool)> {
        let mut fields = text.split_whitespace();
        let (image, folder, parent) = (fields.next()?, fields.next()?, fields.next()?);
        let saved = match fields.next()? {
            "saved" => true,
            "held" => false,
            _ => return None,
        };
        if fields.next().is_some() {
            return None;
        }
        let copy = |s: &str| {
            let value = s.parse::<usize>().ok()?;
            if value == 0 || value > u32::MAX as usize || value % 4 != 0 {
                return None;
            }
            Some(File::from(inheritable_copy(HANDLE(value as *mut _)).ok()?))
        };
        Some((
            Self {
                image: copy(image)?,
                folder: copy(folder)?,
            },
            parent,
            saved,
        ))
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

    fn start(&self, plan: Spawn, forward: Option<(&str, bool)>) -> io::Result<Child> {
        super::launch_guard(plan.argv()).map_err(io::Error::other)?;
        self.hand(plan, forward)
    }

    fn hand(&self, mut plan: Spawn, forward: Option<(&str, bool)>) -> io::Result<Child> {
        let copies = rising([&self.image, &self.folder])?;
        let handles: Vec<_> = copies.iter().map(|h| HANDLE(h.as_raw_handle())).collect();
        let mut env: Vec<_> = std::env::vars_os()
            .filter(|(k, _)| !k.eq_ignore_ascii_case(PAIR))
            .collect();
        if let Some((parent, saved)) = forward {
            let mode = if saved { "saved" } else { "held" };
            env.push((
                PAIR.into(),
                format!(
                    "{} {} {parent} {mode}",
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
use location::choose_root;

pub fn temporary_root() -> PathBuf {
    let root = choose_root(&std::env::temp_dir(), || records().ok());
    crate::setup::long_path(&root).unwrap_or(root)
}

fn records() -> io::Result<PathBuf> {
    crate::realengine::known(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)
        .map(PathBuf::from)
        .ok_or_else(|| ErrorKind::NotFound.into())
}

struct Roots {
    temp: Folder,
    notes: Folder,
    parent: String,
}
fn check(condition: bool) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

impl Roots {
    fn open(temp: &Path, notes: &Path) -> io::Result<Self> {
        let temp = Folder::open(temp)?;
        let notes = location::local(notes)?;
        let parent = stamp(&attributes(temp.path())?, true)?;
        Ok(Self {
            temp,
            notes,
            parent,
        })
    }

    fn save(&self, leaf: &str, pair: &Pair) -> io::Result<()> {
        let mut file = fresh(
            &attributes(self.notes.path())?,
            &format!("{leaf}.pending"),
            false,
        )?;
        let result = self
            .content(leaf, pair)
            .and_then(|text| file.write_all(text.as_bytes()))
            .and_then(|()| file.sync_all());
        if result.is_err() {
            let _ = crate::setup::dispose(&file);
        }
        result
    }

    fn content(&self, leaf: &str, pair: &Pair) -> io::Result<String> {
        Ok(format!(
            "1 {leaf} {} {} {}",
            self.parent,
            stamp(&pair.folder, true)?,
            stamp(&pair.image, false)?
        ))
    }

    fn read(&self, leaf: &str) -> io::Result<(File, String)> {
        use std::io::Read;
        check(leaf.strip_prefix(PREFIX).is_some_and(|token| {
            token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
        }))?;
        let path = self.notes.path().join(format!("{leaf}.pending"));
        let mut note = OpenOptions::new()
            .access_mode(ACCESS | windows::Win32::Foundation::GENERIC_READ.0)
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
        check(note.metadata()?.len() <= 256)?;
        let mut text = String::new();
        note.read_to_string(&mut text)?;
        Ok((note, text))
    }

    fn retry(&self, leaf: &str) -> io::Result<()> {
        let (note, content) = self.read(leaf)?;
        let fields = content.split(' ').collect::<Vec<_>>();
        let ["1", name, parent, folder_id, image_id] = fields.as_slice() else {
            return Err(ErrorKind::InvalidData.into());
        };
        check(
            *name == leaf
                && *parent == self.parent
                && [folder_id, image_id]
                    .iter()
                    .all(|id| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit())),
        )?;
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
            check(stamp(&folder, true)? == *folder_id)?;
            for item in fs::read_dir(&path)? {
                check(item?.file_name() == PROGRAM)?;
            }
            if let Some(image) = open(&path.join(PROGRAM))? {
                check(stamp(&image, false)? == *image_id)?;
                crate::setup::dispose(&image)?;
            }
            crate::setup::dispose(&folder)?;
        }
        crate::setup::dispose(&note)
    }

    fn recover(&self) {
        if let Ok(entries) = fs::read_dir(self.notes.path()) {
            for item in entries.flatten() {
                let name = item.file_name();
                if let Some(leaf) = name.to_str().and_then(|s| s.strip_suffix(".pending")) {
                    let _ = self.retry(leaf);
                }
            }
        }
    }
}

/// The copy stays owned through the foreground grant, including launch failure.
pub struct Temporary {
    parent: Option<Folder>,
    parent_id: String,
    pair: Pair,
    plan: Spawn,
    leaf: String,
    source: PathBuf,
}

impl Temporary {
    pub fn prepare(exe: &Path, home: &Path, temp: &Path) -> io::Result<Self> {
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
        let pair = if parent.is_some() {
            let folder = fresh(&attributes(temp)?, &leaf, true)?;
            let mut out = fresh(&folder, PROGRAM, false)?;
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
            parent,
            parent_id,
            pair,
            plan,
            leaf,
            source: exe.to_owned(),
        })
    }

    pub fn plan(&self) -> &Spawn {
        &self.plan
    }

    pub fn launch(&self) -> io::Result<u32> {
        check(self.source == std::env::current_exe()?)?;
        self.launch_with(records(), |saved| {
            self.pair
                .start(self.plan.clone(), Some((&self.parent_id, saved)))
                .map(|child| child.id())
        })
    }

    fn launch_with(
        &self,
        notes: io::Result<PathBuf>,
        start: impl FnOnce(bool) -> io::Result<u32>,
    ) -> io::Result<u32> {
        let image = Path::new(&self.plan.argv()[0]);
        let saved = self
            .parent
            .as_ref()
            .zip(notes.ok())
            .is_some_and(|(parent, path)| {
                let Ok(roots) = Roots::open(parent.path(), &path) else {
                    return false;
                };
                roots.recover();
                roots.save(&self.leaf, &self.pair).is_ok()
            });
        self.pair.verify_transfer(image, &self.parent_id)?;
        start(saved)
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
    saved: bool,
}

impl Cleanup {
    pub fn receive() -> io::Result<Self> {
        let text = std::env::var(PAIR).map_err(|_| ErrorKind::InvalidData)?;
        Self::checked(std::env::current_exe()?, &text)
    }

    fn checked(image: PathBuf, text: &str) -> io::Result<Self> {
        let (pair, parent, saved) = Pair::inherited(text).ok_or(ErrorKind::InvalidData)?;
        pair.verify_transfer(&image, parent)?;
        Ok(Self {
            pair,
            image,
            parent: parent.to_owned(),
            saved,
        })
    }

    pub fn root(&self) -> &Path {
        self.image
            .parent()
            .and_then(Path::parent)
            .expect("verified direct copy")
    }

    pub fn recorded(&self) -> bool {
        self.saved
    }

    pub fn finish(&self) -> io::Result<()> {
        self.hand_over(|pair, plan| pair.start(plan, None))
    }

    fn hand_over(&self, hold: impl FnOnce(&Pair, Spawn) -> io::Result<Child>) -> io::Result<()> {
        self.pair.verify_transfer(&self.image, &self.parent)?;
        hold(&self.pair, Pair::holder()?).map(drop)
    }
}

#[cfg(test)]
mod tests;
