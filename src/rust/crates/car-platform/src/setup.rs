//! Process-local services for the stand-alone archive carrier.
use std::{
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HMODULE,
        System::{
            Console::{GetConsoleProcessList, SetConsoleCtrlHandler},
            LibraryLoader::*,
            ProcessStatus::K32EnumProcessModules,
            SystemInformation::GetSystemDirectoryW,
            Threading::GetCurrentProcess,
        },
    },
    core::{BOOL, PCWSTR, w},
};

pub fn system32_only() -> bool {
    // SAFETY: no borrowed state escapes these calls. Empty means remove the cwd.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32).is_ok()
            && SetDllDirectoryW(w!("")).is_ok()
    }
}

pub fn system_cmd() -> std::io::Result<PathBuf> {
    Ok(system_directory()?.join("cmd.exe"))
}

pub fn system_directory() -> std::io::Result<PathBuf> {
    let mut path = vec![0; 32768];
    // SAFETY: the binding passes the supplied slice's size.
    let n = unsafe { GetSystemDirectoryW(Some(&mut path)) } as usize;
    if n == 0 || n >= path.len() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&path[..n])))
}

/// The executable's own read-only RT_RCDATA 101 remains mapped for its lifetime.
pub fn archive_resource() -> Option<&'static [u8]> {
    // SAFETY: integer resource identifiers (MAKEINTRESOURCE), null module is
    // this executable. LockResource returns exactly SizeofResource bytes.
    unsafe {
        let key = FindResourceW(None, PCWSTR(101 as *const u16), PCWSTR(10 as *const u16));
        if key.0.is_null() {
            return None;
        }
        let n = SizeofResource(None, key) as usize;
        if n == 0 || n > isize::MAX as usize {
            return None;
        }
        let data = LockResource(LoadResource(None, key).ok()?);
        if data.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(data.cast(), n))
    }
}

/// Report only modules of this process for the loader audit.
pub fn loaded_modules() -> std::io::Result<Vec<String>> {
    let mut modules = vec![HMODULE::default(); 128];
    let size = std::mem::size_of::<HMODULE>();
    loop {
        let mut needed = 0;
        // SAFETY: byte count covers only the live buffer, pseudo handle is ours.
        unsafe {
            K32EnumProcessModules(
                GetCurrentProcess(),
                modules.as_mut_ptr(),
                (modules.len() * size) as u32,
                &mut needed,
            )
            .ok()?
        };
        let count = needed as usize / size;
        if count <= modules.len() {
            modules.truncate(count);
            break;
        }
        modules.resize(count, HMODULE::default());
    }
    let mut buf = vec![0; 32768];
    modules
        .into_iter()
        .map(|module| {
            // SAFETY: these handles are only queried, never dereferenced or freed.
            let n = unsafe { GetModuleFileNameW(Some(module), &mut buf) } as usize;
            if n == 0 || n >= buf.len() {
                return Err(std::io::Error::last_os_error());
            }
            Ok(String::from_utf16_lossy(&buf[..n]))
        })
        .collect()
}

pub fn console_processes() -> u32 {
    // SAFETY: the binding passes the array length.
    unsafe { GetConsoleProcessList(&mut [0; 2]) }
}

#[cfg(feature = "ui")]
pub fn tell(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let line: Vec<_> = text.encode_utf16().chain([0]).collect();
    // SAFETY: both strings are terminated and live throughout the modal call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(line.as_ptr()),
            w!("Codex Auto Resume"),
            MB_ICONERROR,
        );
    }
}

static CLOSED: OnceLock<Instant> = OnceLock::new();
static DONE: AtomicBool = AtomicBool::new(false);
static OUTLIVE: AtomicBool = AtomicBool::new(false);

pub fn closing() -> bool {
    CLOSED.get().is_some()
}
pub fn left() -> Duration {
    Duration::from_millis(4500)
        .saturating_sub(CLOSED.get().map_or(Duration::ZERO, Instant::elapsed))
}
pub fn outlive_ctrl_c() {
    OUTLIVE.store(true, Ordering::Release)
}
pub fn wait_parent(pid: u32) {
    const SYNCHRONIZE: u32 = 0x00100000;
    if crate::realworld::stand_in_processes().is_none()
        && let Some(parent) = crate::win::open_process(SYNCHRONIZE, pid)
    {
        crate::win::wait(parent.raw(), 15_000);
    }
}
pub fn cleaned() {
    DONE.store(true, Ordering::Release)
}
pub fn watch() {
    // SAFETY: installed once for the carrier's lifetime. Only static state.
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(heard), true);
    }
}
unsafe extern "system" fn heard(kind: u32) -> BOOL {
    std::panic::catch_unwind(|| match kind {
        0 | 1 => OUTLIVE.load(Ordering::Acquire).into(),
        2 | 5 | 6 => {
            CLOSED.get_or_init(Instant::now);
            while !DONE.load(Ordering::Acquire) && !left().is_zero() {
                std::thread::sleep(left().min(Duration::from_millis(10)));
            }
            false.into()
        }
        _ => false.into(),
    })
    .unwrap_or_default()
}
