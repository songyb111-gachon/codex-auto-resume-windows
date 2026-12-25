//! Hit routing for non-activating pictures. No callback into a borrowed widget.
use super::{Pixels, window::Window};
use std::{cell::Cell, rc::Rc};
use windows::Win32::UI::WindowsAndMessaging::{HTTRANSPARENT, WM_NCHITTEST};

#[derive(Default, Clone)]
pub struct Hits(Rc<Cell<Option<Pixels>>>);
impl Hits {
    pub fn attach(window: &Window) -> Self {
        let hits = Self::default();
        let test = hits.clone();
        window.answer_with(Box::new(move |message, _, l| {
            if message != WM_NCHITTEST {
                return None;
            }
            let x = l.0 as i16 as i32;
            let y = (l.0 >> 16) as i16 as i32;
            (!test.takes(x, y)).then_some(HTTRANSPARENT as isize)
        }));
        hits
    }
    pub fn card(&self, card: Option<Pixels>) {
        self.0.set(card)
    }
    fn takes(&self, x: i32, y: i32) -> bool {
        self.0
            .get()
            .is_some_and(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
    }
}
#[test]
fn shadows_and_closing_pictures_pass_hits() {
    // SoftCombo.cs:1735-1746, SoftMenu.cs:596-606,1100-1113.
    let h = Hits::default();
    h.card(Some(Pixels::new(-400, 30, 120, 80)));
    assert!(h.takes(-400, 30));
    assert!(!h.takes(-280, 50));
    h.card(None);
    assert!(!h.takes(-400, 30));
}

use windows::{
    Win32::{
        Foundation::LPARAM,
        Globalization::{CompareStringEx, FIND_STARTSWITH, FindNLSStringEx, NORM_IGNORECASE},
    },
    core::HSTRING,
};

/// The caller supplies the comparison culture. The empty name is invariant.
pub fn starts(locale: &str, words: &str, wanted: &str) -> bool {
    if words.is_empty() || wanted.is_empty() {
        return wanted.is_empty();
    }
    let text: Vec<_> = words.encode_utf16().collect();
    let prefix: Vec<_> = wanted.encode_utf16().collect();
    // SAFETY: counted UTF-16 input slices live throughout the call. No out parameters.
    unsafe {
        FindNLSStringEx(
            &HSTRING::from(locale),
            FIND_STARTSWITH
                | NORM_IGNORECASE.0
                | windows::Win32::Globalization::NORM_LINGUISTIC_CASING.0,
            &text,
            &prefix,
            None,
            None,
            None,
            LPARAM(0),
        ) >= 0
    }
}
pub fn compare(locale: &str, a: &str, b: &str) -> std::cmp::Ordering {
    let left: Vec<_> = a.encode_utf16().collect();
    let right: Vec<_> = b.encode_utf16().collect();
    // SAFETY: counted UTF-16 input slices live throughout the call. No out parameters.
    match unsafe {
        CompareStringEx(
            &HSTRING::from(locale),
            NORM_IGNORECASE | windows::Win32::Globalization::NORM_LINGUISTIC_CASING,
            &left,
            &right,
            None,
            None,
            None,
        )
    }
    .0
    {
        0 => a.cmp(b),
        result => result.cmp(&2),
    }
}

use windows::Win32::UI::WindowsAndMessaging::*;
pub struct Entry {
    pub title: String,
    pub enabled: bool,
    pub checked: bool,
    pub rule: bool,
    pub command: usize,
    pub children: Vec<Entry>,
}
struct Owned(HMENU);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: this handle was created here and not transferred to a parent.
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}
fn make(items: &[Entry]) -> windows::core::Result<Owned> {
    // SAFETY: the title lives through AppendMenuW. On success the parent
    // takes the child's handle and frees it when destroyed.
    unsafe {
        let parent = Owned(CreatePopupMenu()?);
        for item in items {
            let mut flags = if item.rule { MF_SEPARATOR } else { MF_STRING };
            if !item.enabled {
                flags |= MF_GRAYED
            }
            if item.checked {
                flags |= MF_CHECKED
            }
            let child = if item.children.is_empty() {
                None
            } else {
                flags |= MF_POPUP;
                Some(make(&item.children)?)
            };
            let id = child.as_ref().map_or(item.command, |c| c.0.0 as usize);
            AppendMenuW(parent.0, flags, id, &HSTRING::from(&item.title))?;
            if let Some(child) = child {
                std::mem::forget(child)
            }
        }
        Ok(parent)
    }
}
pub(super) fn native_row(
    owner: windows::Win32::Foundation::HWND,
    items: &[Entry],
    at: (i32, i32),
    rtl: bool,
) -> Option<u32> {
    let menu = make(items).ok()?;
    let mut flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY;
    if rtl {
        flags |= TPM_LAYOUTRTL | TPM_RIGHTALIGN
    }
    // SAFETY: Layer owns this HWND throughout the synchronous tracking call.
    let id = unsafe {
        let chosen = TrackPopupMenu(menu.0, flags, at.0, at.1, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, Default::default(), Default::default());
        chosen
    };
    (id.0 > 0).then_some(id.0 as u32)
}
/// A native menu owns drawing, metrics, capture and accessibility during
/// its modal loop. Call with the window receiver released.
pub fn native_menu(owner: &Window, items: &[Entry], at: (i32, i32), rtl: bool) -> Option<usize> {
    let menu = make(items).ok()?;
    let mut flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
    if rtl {
        flags |= TPM_LAYOUTRTL | TPM_RIGHTALIGN
    }
    // SAFETY: both windows and menu live through the synchronous menu loop.
    let id = unsafe { TrackPopupMenu(menu.0, flags, at.0, at.1, None, owner.handle(), None) };
    (id.0 > 0).then_some(id.0 as usize)
}
