//! The Windows calls of the advanced edition's measurement hands (seat S7.3d2, D3): `measure.py`'s `_power_look` and
//! `_wake_after` (MWAKE), `_versions`' `sys.getwindowsversion()`, and the kernel calls `codex/wmi_escape.py`'s
//! `_kernel()` hands MW's chain. MIPC's pipe look is [`crate::ipc_pipe::look`].
//!
//! Only the product's own measurement hands (car-adv `product::measuring`) call these, and only when a person runs a
//! measurement (the owner's Q2): no test calls them - a real wake timer set with resume wakes a sleeping PC, and the
//! chain starts processes. Nothing here writes a power setting.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS, SetInformationJobObject,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Power::{GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::System::Threading::{
    CancelWaitableTimer, CreateWaitableTimerW, OpenProcess, PROCESS_ACCESS_RIGHTS,
    SetWaitableTimer, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows::core::{PCWSTR, s, w};

/// A handle as ctypes gives one back: an integer, 0 for none.
pub type Handle = isize;

fn handle_of(value: Handle) -> HANDLE {
    HANDLE(value as *mut core::ffi::c_void)
}

fn raw_of(handle: HANDLE) -> Handle {
    handle.0 as Handle
}

type GetVersion = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;

/// `sys.getwindowsversion()` as `"%d.%d.%d" % (major, minor, build)`: Windows' own numbers (`ntdll!RtlGetVersion`,
/// which no compatibility manifest bends), or None where they cannot be read.
pub fn windows_build() -> Option<String> {
    // SAFETY: ntdll is loaded in every process; RtlGetVersion's signature is NTSTATUS(PRTL_OSVERSIONINFOW).
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let found = GetProcAddress(ntdll, s!("RtlGetVersion"))?;
        let read: GetVersion = std::mem::transmute::<_, GetVersion>(found);
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        if read(&mut info) != 0 {
            return None;
        }
        Some(format!(
            "{}.{}.{}",
            info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
        ))
    }
}

/// What `GetPwrCapabilities` says of this PC: a lid (byte 2), and Modern Standby (`AoAc`, byte 20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerCapabilities {
    pub lid_present: bool,
    pub modern_standby: bool,
}

/// `GetPwrCapabilities(buffer)`: None where it answered FALSE.
pub fn power_capabilities() -> Option<PowerCapabilities> {
    let mut found = SYSTEM_POWER_CAPABILITIES::default();
    // SAFETY: a valid out structure.
    if !unsafe { GetPwrCapabilities(&mut found) } {
        return None;
    }
    Some(PowerCapabilities {
        lid_present: found.LidPresent,
        modern_standby: found.AoAc,
    })
}

/// `QueryUnbiasedInterruptTime` in seconds: the interrupt time, which stands still while the PC sleeps (0.0 where it
/// cannot be read, as ctypes' zeroed value).
pub fn unbiased_seconds() -> f64 {
    let mut value = 0u64;
    // SAFETY: a valid out parameter.
    let _ = unsafe { QueryUnbiasedInterruptTime(&mut value) };
    value as f64 / 10_000_000.0
}

/// `CreateWaitableTimerW(NULL, TRUE, NULL)`: an unnamed manual-reset timer of this process's own, 0 where none.
pub fn manual_timer() -> Handle {
    // SAFETY: no attributes, no name; the handle is the caller's to close.
    unsafe { CreateWaitableTimerW(None, true, PCWSTR::null()) }.map_or(0, raw_of)
}

/// `SetWaitableTimer(timer, &due, 0, NULL, NULL, resume)`: whether it answered TRUE (`due` relative where negative,
/// in 100-nanosecond steps).
pub fn set_timer(timer: Handle, due: i64, resume: bool) -> bool {
    // SAFETY: `due` outlives the call; no completion routine.
    unsafe { SetWaitableTimer(handle_of(timer), &due, 0, None, None, resume) }.is_ok()
}

/// `CancelWaitableTimer(timer)`.
pub fn cancel_timer(timer: Handle) -> bool {
    // SAFETY: a timer handle this process made.
    unsafe { CancelWaitableTimer(handle_of(timer)) }.is_ok()
}

/// `WaitForSingleObject(handle, millis)`.
pub fn wait_for_single_object(handle: Handle, millis: u32) -> u32 {
    // SAFETY: a handle this process holds.
    unsafe { WaitForSingleObject(handle_of(handle), millis) }.0
}

/// `CloseHandle(handle)`.
pub fn close_handle(handle: Handle) -> bool {
    // SAFETY: a handle this process opened, closed once by its caller.
    unsafe { CloseHandle(handle_of(handle)) }.is_ok()
}

/// `CreateJobObjectW(NULL, NULL)`: 0 where none was made.
pub fn create_job_object() -> Handle {
    // SAFETY: no attributes, no name.
    unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_or(0, raw_of)
}

/// `SetInformationJobObject(job, class, &info, sizeof(info))` with a JOBOBJECT_EXTENDED_LIMIT_INFORMATION whose only
/// limit is `limit_flags`.
pub fn set_information_job_object(job: Handle, class: i32, limit_flags: u32) -> bool {
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT(limit_flags);
    // SAFETY: `info` outlives the call and its size is passed.
    unsafe {
        SetInformationJobObject(
            handle_of(job),
            JOBOBJECTINFOCLASS(class),
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    }
    .is_ok()
}

/// `AssignProcessToJobObject(job, process)`.
pub fn assign_process_to_job_object(job: Handle, process: Handle) -> bool {
    // SAFETY: two handles this process holds.
    unsafe { AssignProcessToJobObject(handle_of(job), handle_of(process)) }.is_ok()
}

/// `OpenProcess(access, inherit, pid)`: 0 where it cannot be opened (or the pid is no DWORD).
pub fn open_process(access: u32, inherit: bool, pid: i64) -> Handle {
    let Ok(pid) = u32::try_from(pid) else {
        return 0;
    };
    // SAFETY: a pid; the handle is the caller's to close.
    unsafe { OpenProcess(PROCESS_ACCESS_RIGHTS(access), inherit, pid) }.map_or(0, raw_of)
}

/// `TerminateProcess(process, code)`.
pub fn terminate_process(process: Handle, code: u32) -> bool {
    // SAFETY: a process handle this process opened with PROCESS_TERMINATE.
    unsafe { TerminateProcess(handle_of(process), code) }.is_ok()
}

type Resume = unsafe extern "system" fn(HANDLE) -> i32;

/// `ntdll!NtResumeProcess(process)`; what it answers is not looked at (as the reference's).
pub fn resume_process(process: Handle) {
    // SAFETY: ntdll is loaded in every process; the function's signature is NTSTATUS(HANDLE).
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return;
        };
        let Some(found) = GetProcAddress(ntdll, s!("NtResumeProcess")) else {
            return;
        };
        let resume: Resume = std::mem::transmute::<_, Resume>(found);
        let _ = resume(handle_of(process));
    }
}
