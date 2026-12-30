//! The temporary uninstaller and the two handles that outlive its image.
use super::{Child, Spawn, SystemStarter, inheritable_copy, nt};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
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
    Foundation::{GENERIC_WRITE, NTSTATUS, UNICODE_STRING},
    Storage::FileSystem::*,
    System::IO::IO_STATUS_BLOCK,
};

pub const PREFIX: &str = "CodexAutoResume-Uninstall-";
const PROGRAM: &str = "CodexAutoResumeSettings.exe";
const OPEN: u32 = FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0;
const ACCESS: u32 = DELETE.0 | FILE_READ_ATTRIBUTES.0;

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtCreateFile(
        handle: *mut HANDLE,
        access: u32,
        attributes: *const nt::ObjectAttributes,
        status: *mut IO_STATUS_BLOCK,
        size: *const i64,
        flags: u32,
        share: u32,
        disposition: u32,
        options: u32,
        ea: *const core::ffi::c_void,
        length: u32,
    ) -> NTSTATUS;
}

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
        let rc = NtCreateFile(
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
    fn inherited() -> Option<Self> {
        let text = std::env::var(PAIR).ok()?;
        let (image, folder) = text.split_once(' ')?;
        let copy = |s: &str| {
            let value = s.parse::<usize>().ok()?;
            if value == 0 || value > u32::MAX as usize || value % 4 != 0 {
                return None;
            }
            Some(File::from(inheritable_copy(HANDLE(value as *mut _)).ok()?))
        };
        Some(Self {
            image: copy(image)?,
            folder: copy(folder)?,
        })
    }

    fn hold(&self) -> io::Result<Child> {
        let system = crate::setup::system_directory()?;
        let program = system.join("ping.exe");
        let plan = Spawn::new([
            program.to_str().ok_or(io::ErrorKind::InvalidData)?,
            "-n",
            "4",
            "127.0.0.1",
        ])
        .with_program_quoted()
        .with_cwd(&system);
        self.start(plan, false)
    }

    fn start(&self, mut plan: Spawn, forward: bool) -> io::Result<Child> {
        super::launch_guard(plan.argv()).map_err(io::Error::other)?;
        let copies = [
            inheritable_copy(HANDLE(self.image.as_raw_handle()))?,
            inheritable_copy(HANDLE(self.folder.as_raw_handle()))?,
        ];
        let handles = copies.each_ref().map(|h| HANDLE(h.as_raw_handle()));
        let mut env: Vec<_> = std::env::vars_os()
            .filter(|(k, _)| !k.eq_ignore_ascii_case(PAIR))
            .collect();
        if forward {
            env.push((
                PAIR.into(),
                format!("{} {}", handles[0].0 as usize, handles[1].0 as usize).into(),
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
        let notes = Folder::open(notes)?;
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
        file.write_all(self.content(leaf, pair)?.as_bytes())?;
        file.sync_all()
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
    parent: Folder,
    pair: Pair,
    plan: Spawn,
    leaf: String,
    source: PathBuf,
}

impl Temporary {
    pub fn prepare(exe: &Path, home: &Path, temp: &Path) -> io::Result<Self> {
        let parent = Folder::open(temp)?;
        let leaf = format!(
            "{PREFIX}{}",
            crate::random::token_hex(16).map_err(|_| ErrorKind::Other)?
        );
        let path = temp.join(&leaf);
        let image = path.join(PROGRAM);
        let mut source = OpenOptions::new().read(true).custom_flags(OPEN).open(exe)?;
        stamp(&source, false)?;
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
        let pair = Pair {
            image: image_handle,
            folder,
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
        let roots = Roots::open(self.parent.path(), &records()?)?;
        roots.recover();
        roots.save(&self.leaf, &self.pair)?;
        self.pair.verify(Path::new(&self.plan.argv()[0]))?;
        self.pair
            .start(self.plan.clone(), true)
            .map(|child| child.id())
    }
}

impl Pair {
    fn verify(&self, image: &Path) -> io::Result<()> {
        let path = image.parent().ok_or(ErrorKind::InvalidData)?;
        check(stamp(&attributes(path)?, true)? == stamp(&self.folder, true)?)?;
        check(stamp(&attributes(image)?, false)? == stamp(&self.image, false)?)
    }
}

/// Check the running image, inherited pair and private record before
/// handing just the two object handles to the short-lived holder.
pub fn finish(temp: &Path) -> io::Result<()> {
    finish_in(&Roots::open(temp, &records()?)?)
}

fn finish_in(roots: &Roots) -> io::Result<()> {
    let image = std::env::current_exe()?;
    let dir = image.parent().ok_or(ErrorKind::InvalidData)?;
    let leaf = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(ErrorKind::InvalidData)?;
    let pair = Pair::inherited().ok_or(ErrorKind::InvalidData)?;
    check(
        stamp(
            &attributes(dir.parent().ok_or(ErrorKind::InvalidData)?)?,
            true,
        )? == roots.parent,
    )?;
    pair.verify(&image)?;
    check(roots.read(leaf)?.1 == roots.content(leaf, &pair)?)?;
    pair.hold().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn interrupted_copy_is_removed_only_by_identity() {
        let temp = std::env::temp_dir();
        let notes = temp.join(crate::random::token_hex(16).unwrap());
        fs::create_dir(&notes).unwrap();
        let roots = Roots::open(&temp, &notes).unwrap();
        let leaf = format!("{PREFIX}{}", crate::random::token_hex(16).unwrap());
        let path = temp.join(&leaf);
        let image = path.join(PROGRAM);
        fs::create_dir(&path).unwrap();
        fs::write(&image, b"old").unwrap();
        let pair = Pair {
            image: attributes(&image).unwrap(),
            folder: attributes(&path).unwrap(),
        };
        roots.save(&leaf, &pair).unwrap();
        drop(pair);
        let other = temp.join(crate::random::token_hex(16).unwrap());
        fs::rename(&image, &other).unwrap();
        fs::write(&image, b"other").unwrap();
        roots.recover();
        assert_eq!(fs::read(&image).unwrap(), b"other");
        fs::remove_file(&image).unwrap();
        fs::rename(&other, &image).unwrap();
        let moved = temp.join(crate::random::token_hex(16).unwrap());
        fs::rename(&path, &moved).unwrap();
        fs::create_dir(&path).unwrap();
        fs::rename(moved.join(PROGRAM), &image).unwrap();
        roots.recover();
        assert_eq!(fs::read(&image).unwrap(), b"old");
        fs::rename(&image, moved.join(PROGRAM)).unwrap();
        fs::remove_dir(&path).unwrap();
        fs::rename(moved, &path).unwrap();
        let sibling = path.join("other");
        fs::write(&sibling, b"other").unwrap();
        assert!(roots.retry(&leaf).is_err());
        assert_eq!(fs::read(&image).unwrap(), b"old");
        fs::remove_file(sibling).unwrap();
        roots.retry(&leaf).unwrap();
        assert!(!path.exists());
        drop(roots);
        fs::remove_dir(notes).unwrap();
    }

    #[test]
    fn a_second_link_disqualifies_the_copy() {
        let path = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
        fs::create_dir(&path).unwrap();
        let image = path.join(PROGRAM);
        fs::write(&image, b"original").unwrap();
        let alias = path.join("alias");
        fs::hard_link(&image, &alias).unwrap();
        let read = attributes(&image).unwrap();
        assert!(stamp(&read, false).is_err());
        drop(read);
        fs::remove_file(alias).unwrap();
        fs::remove_file(image).unwrap();
        fs::remove_dir(path).unwrap();
    }

    #[test]
    fn handoff() {
        if std::env::var_os(PAIR).is_some() {
            let image = std::env::current_exe().unwrap();
            let root = image.parent().unwrap().parent().unwrap();
            finish_in(&Roots::open(root, root).unwrap()).unwrap();
            return;
        }
        let temp = std::env::temp_dir();
        let copy = Temporary::prepare(&std::env::current_exe().unwrap(), &temp, &temp).unwrap();
        let image = PathBuf::from(&copy.plan.argv()[0]);
        let path = image.parent().unwrap();
        let plan = Spawn::new([
            image.to_str().unwrap(),
            "--exact",
            "spawn::removal::tests::handoff",
        ])
        .with_cwd(path)
        .with_program_quoted();
        let roots = Roots::open(&temp, &temp).unwrap();
        let leaf = copy.leaf.clone();
        roots.save(&leaf, &copy.pair).unwrap();
        assert!(roots.retry(&leaf).is_err());
        let mut child = copy.pair.start(plan, true).unwrap();
        drop(copy);
        assert!(
            child
                .wait_timeout(Duration::from_secs(60))
                .unwrap()
                .unwrap()
                .success()
        );
        let start = Instant::now();
        while path.exists() && start.elapsed() < Duration::from_secs(12) {
            std::thread::sleep(Duration::from_millis(100));
        }
        eprintln!(
            "after exit {:?}, image remains {}, folder remains {}",
            start.elapsed(),
            image.exists(),
            path.exists()
        );
        assert!(!path.exists(), "{}", path.display());
        roots.retry(&leaf).unwrap();
    }
}
