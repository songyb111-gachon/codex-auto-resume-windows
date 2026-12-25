//! Explorer's menu is used only when the drawn menu could not open.
use super::*;
use crate::ui::popup::Entry;
use windows::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
};
use windows::core::PCSTR;

struct Menu(HMENU);
impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: only the menu created below, with no owner after tracking.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}
impl Tray {
    pub fn native(&self, items: &[Entry], at: (i32, i32)) -> Option<u32> {
        let _dpi = PerMonitor::enter();
        let hwnd = self.hidden.window;
        // SAFETY: the borrowed labels last through AppendMenuW, the window
        // and menu through the modal call. The icon's own menu is flat.
        unsafe {
            let menu = Menu(CreatePopupMenu().ok()?);
            for i in items {
                let mut flags = MF_STRING;
                if !i.enabled {
                    flags |= MF_GRAYED
                }
                if i.checked {
                    flags |= MF_CHECKED
                }
                if i.rule {
                    flags = MF_SEPARATOR
                }
                AppendMenuW(menu.0, flags, i.command, &HSTRING::from(&i.title)).ok()?;
            }
            let _ = SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                menu.0,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                at.0,
                at.1,
                None,
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            (id.0 > 0).then_some(id.0 as u32)
        }
    }
    /// TrayMenu.PreferAppMode. Earlier releases used another signature.
    pub fn prefer_dark(&self, dark: bool) -> bool {
        if !crate::measurehands::windows_build()
            .and_then(|v| v.rsplit('.').next()?.parse::<u32>().ok())
            .is_some_and(|b| b >= 18362)
        {
            return false;
        }
        type SetMode = unsafe extern "system" fn(i32) -> i32;
        type Flush = unsafe extern "system" fn();
        // SAFETY: only the OS's uxtheme and the two build-gated ordinals,
        // with the same signatures as TrayMenu.cs. Neither pointer escapes.
        unsafe {
            let Ok(lib) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            else {
                return false;
            };
            let ok = match (
                GetProcAddress(lib, PCSTR(135usize as *const u8)),
                GetProcAddress(lib, PCSTR(136usize as *const u8)),
            ) {
                (Some(mode), Some(flush)) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(mode)(
                        if dark { 2 } else { 0 },
                    );
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, Flush>(flush)();
                    true
                }
                _ => false,
            };
            let _ = FreeLibrary(lib);
            ok
        }
    }
}
