//! A single Toolhelp walk. Existing kernel callers keep a partial list on
//! enumeration failure. Deployment must distinguish that from a complete scan.
use super::*;
use std::io;
use windows::Win32::Foundation::ERROR_NO_MORE_FILES;

pub(crate) fn walk(mut visit: impl FnMut(u32, u32, String) -> io::Result<()>) -> io::Result<()> {
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is owned and entry has the required initialized size.
    unsafe {
        let snapshot = Handle::new(
            CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
                .map_err(|_| io::Error::last_os_error())?,
        )
        .ok_or_else(io::Error::last_os_error)?;
        Process32FirstW(snapshot.raw(), &mut entry).map_err(|_| io::Error::last_os_error())?;
        loop {
            visit(
                entry.th32ProcessID,
                entry.th32ParentProcessID,
                crate::paths::from_wide(&entry.szExeFile),
            )?;
            if let Err(error) = Process32NextW(snapshot.raw(), &mut entry) {
                return if error.code() == ERROR_NO_MORE_FILES.to_hresult() {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error())
                };
            }
        }
    }
}
