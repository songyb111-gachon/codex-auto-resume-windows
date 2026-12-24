//! SoftEdit.cs: find the six commands together in one USER32 menu, including MUI.
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HMODULE},
        System::LibraryLoader::*,
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR, w},
};
pub type Words = [String; 6];
fn find(menu: HMENU, depth: u8) -> Option<Words> {
    let mut words = Words::default();
    // SAFETY: every submenu belongs to the still-live root. GetMenuStringW
    // writes no more than the supplied slice.
    unsafe {
        for i in 0..GetMenuItemCount(Some(menu)) {
            let sub = GetSubMenu(menu, i);
            if !sub.0.is_null() {
                if depth < 2
                    && let Some(found) = find(sub, depth + 1)
                {
                    return Some(found);
                }
                continue;
            }
            let slot = match GetMenuItemID(menu, i) {
                0xc7 | 0x304 => 0,
                0x300 => 1,
                0x301 => 2,
                0x302 => 3,
                0x303 => 4,
                0xb1 => 5,
                _ => continue,
            };
            if words[slot].is_empty() {
                let mut buf = [0; 256];
                let n = GetMenuStringW(menu, i as u32, Some(&mut buf), MF_BYPOSITION);
                if n > 0 {
                    words[slot] = String::from_utf16_lossy(&buf[..n as usize]);
                }
            }
        }
    }
    words.iter().all(|s| !s.is_empty()).then_some(words)
}
unsafe extern "system" fn each(module: HMODULE, _: PCWSTR, name: PCWSTR, param: isize) -> BOOL {
    // SAFETY: synchronous callback from read. Resource and output live for
    // this call, and destroying the root frees every submenu.
    unsafe {
        if let Ok(menu) = LoadMenuW(Some(HINSTANCE(module.0)), name) {
            let found = find(menu, 0);
            let _ = DestroyMenu(menu);
            if found.is_some() {
                *(param as *mut Option<Words>) = found;
                return false.into();
            }
        }
    }
    true.into()
}
fn read() -> Option<Words> {
    let mut found = None;
    let param = std::ptr::from_mut(&mut found) as isize;
    // SAFETY: USER32 stays loaded, RT_MENU is an integer resource and
    // neither enumerator keeps param after returning.
    unsafe {
        let module = Some(GetModuleHandleW(w!("user32.dll")).ok()?);
        let kind = PCWSTR(4 as _);
        if EnumResourceNamesExW(module, kind, Some(each), param, 3, 0).is_err() && found.is_none() {
            let _ = EnumResourceNamesW(module, kind, Some(each), param);
        }
    }
    found
}
pub fn words() -> Words {
    thread_local! {static WORDS:Words=read().unwrap_or_else(||["&Undo","Cu&t","&Copy","&Paste","&Delete","Select &All"].map(String::from));}
    WORDS.with(Clone::clone)
}
#[test]
fn six_from_windows() {
    assert_eq!(read(), Some(words()));
}
