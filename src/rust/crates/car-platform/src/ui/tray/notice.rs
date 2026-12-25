//! Read-only notification preferences and the appbar end when the icon
//! rectangle is unavailable. No process or foreground change.
use super::*;
pub fn duration_ms() -> Option<u64> {
    let mut seconds = 0u32;
    // SAFETY: SPI_GETMESSAGEDURATION fills one DWORD.
    unsafe {
        SystemParametersInfoW(
            SPI_GETMESSAGEDURATION,
            0,
            Some(std::ptr::from_mut(&mut seconds).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?
    }
    (seconds > 0).then_some(seconds as u64 * 1000)
}
pub fn corner() -> Option<Pixels> {
    let _dpi = PerMonitor::enter();
    let mut data = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    // SAFETY: the shell fills the sized local APPBARDATA.
    if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) } == 0 {
        return None;
    }
    let r = data.rc;
    if r.right <= r.left || r.bottom <= r.top {
        return None;
    }
    Some(if matches!(data.uEdge, 0 | 2) {
        Pixels::new(r.left, r.bottom - 2, r.right - r.left, 1)
    } else {
        Pixels::new(r.right - 2, r.top, 1, r.bottom - r.top)
    })
}
