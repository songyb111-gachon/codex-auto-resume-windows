//! Read-only installer discovery. Query image and birth time on the same
//! limited-query handle. No token, package, command line or process memory.
use crate::{kernel, realworld, win};
use std::io::{self, ErrorKind};
use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

pub const MAX_PROGRAMS: usize = 65_536;

#[derive(Debug, Clone)]
pub struct Program {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub image: Option<String>,
    pub created: Option<u64>,
}

pub fn programs() -> io::Result<Vec<Program>> {
    let mut rows = Vec::new();
    let mut remaining = 16 * 1024 * 1024usize;
    let mut add = |row: Program| {
        if rows.len() >= MAX_PROGRAMS {
            return Err(ErrorKind::InvalidData.into());
        }
        remaining = remaining
            .checked_sub(row.name.len() + row.image.as_ref().map_or(0, String::len))
            .ok_or(ErrorKind::InvalidData)?;
        rows.push(row);
        Ok::<(), io::Error>(())
    };
    if let Some(fake) = realworld::stand_in_processes() {
        for row in fake {
            add(Program {
                pid: row.pid,
                parent: row.parent,
                name: row.name,
                image: row.path,
                created: row.created,
            })?;
        }
    } else {
        kernel::table::walk(|pid, parent, name| {
            if pid == 0 {
                return Ok(());
            }
            let handle = win::open_process(PROCESS_QUERY_LIMITED_INFORMATION.0, pid);
            let image = handle
                .as_ref()
                .and_then(|h| kernel::image_of(h.raw(), 32768));
            let created = handle
                .as_ref()
                .and_then(|h| win::process_created(h.raw()))
                .filter(|&time| time != 0);
            add(Program {
                pid,
                parent,
                name,
                image,
                created,
            })
        })?;
    }
    Ok(rows)
}

/// Equivalent to the installer's Test-FileFree. An access denial is not
/// evidence of a sharing violation. Keep it distinguishable for the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileUse {
    Missing,
    Free,
    InUse,
    AccessDenied,
}
impl super::Folder {
    pub fn file_use(&self, child: &std::path::Path) -> io::Result<FileUse> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
        let _pin = self.parent(child)?;
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(super::OPEN)
            .open(self.path().join(child));
        match opened {
            Ok(file) if matches!(super::kind(&file)?, super::Kind::File(_)) => Ok(FileUse::Free),
            Ok(_) => Err(ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(FileUse::Missing),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => Ok(FileUse::AccessDenied),
            Err(e)
                if [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION]
                    .into_iter()
                    .any(|error| Some(error.0 as i32) == e.raw_os_error()) =>
            {
                Ok(FileUse::InUse)
            }
            Err(e) => Err(e),
        }
    }
}

/// When a child of ours was created, by the handle its start gave: its id alone could already be another's.
pub fn child_created(child: &crate::spawn::Child) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    win::process_created(windows::Win32::Foundation::HANDLE(child.as_raw_handle()))
}

/// Release only the launcher selected by the installer's owned-root scan.
/// Path and creation time are checked on the same handle used to end it.
pub fn release_launcher(pid: u32, created: u64, image: &str) -> bool {
    use windows::Win32::System::Threading::PROCESS_TERMINATE;
    if realworld::stand_in_processes().is_some()
        || created == 0
        || !std::path::Path::new(image)
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("codex-auto-resume-mcp.exe"))
    {
        return false;
    }
    let Some(h) = win::open_process(
        (PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE).0,
        pid,
    ) else {
        return false;
    };
    win::process_created(h.raw()) == Some(created)
        && kernel::image_of(h.raw(), 32768).is_some_and(|live| live.eq_ignore_ascii_case(image))
        && win::terminate(h.raw(), 1).is_ok()
}
