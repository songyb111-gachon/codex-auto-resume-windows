//! IMM32 for the window's current edit. No private input context. Complete
//! before changing focus and before moving the selection with a mouse press.
use super::{Rect, to_pixels, window::Window};
use std::ops::Range;
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    UI::WindowsAndMessaging::*,
};

#[derive(Default, Debug, PartialEq)]
pub struct Update {
    pub result: Option<String>,
    pub preedit: Option<String>,
    pub cursor: Option<usize>,
    pub attributes: Option<Vec<u8>>,
    pub clauses: Option<Vec<usize>>,
}
pub enum Message {
    Start,
    Change(Update),
    End,
    Complete,
    Feed(bool),
    Confirm(Range<usize>),
}
pub struct Feed {
    pub text: String,
    pub target: Range<usize>,
}

impl Feed {
    // RECONVERTSTRING counts lengths in units, offsets from the string in bytes.
    fn bytes(&self) -> Vec<u8> {
        let text: Vec<u16> = self.text.encode_utf16().collect();
        let n = text.len() as u32;
        let start = self.target.start.min(text.len()) as u32;
        let len = (self.target.len() as u32).min(n - start);
        let mut out: Vec<_> = [32 + 2 * (n + 1), 0, n, 32, len, 2 * start, len, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        out.extend(text.into_iter().chain([0]).flat_map(u16::to_le_bytes));
        out
    }
}

#[repr(C)]
struct Candidate {
    index: u32,
    style: u32,
    point: POINT,
    exclude: RECT,
}
#[repr(C)]
struct Composition {
    style: u32,
    point: POINT,
    area: RECT,
}

#[link(name = "imm32")]
unsafe extern "system" {
    fn ImmGetContext(w: HWND) -> isize;
    fn ImmReleaseContext(w: HWND, c: isize) -> i32;
    fn ImmGetCompositionStringW(c: isize, what: u32, p: *mut u8, size: u32) -> i32;
    fn ImmSetCandidateWindow(c: isize, form: *const Candidate) -> i32;
    fn ImmSetCompositionWindow(c: isize, form: *const Composition) -> i32;
    fn ImmNotifyIME(c: isize, action: u32, index: u32, value: u32) -> i32;
}
struct Context(HWND, isize);
impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: returned by ImmGetContext on this thread.
        unsafe {
            ImmReleaseContext(self.0, self.1);
        }
    }
}
impl Context {
    fn get(w: HWND) -> Option<Self> {
        // SAFETY: window of this thread.
        let c = unsafe { ImmGetContext(w) };
        (c != 0).then(|| Self(w, c))
    }
    fn read(&self, flags: u32) -> Update {
        let size = |what| {
            // SAFETY: no buffer for size or cursor queries.
            unsafe { ImmGetCompositionStringW(self.1, what, std::ptr::null_mut(), 0) }
        };
        let take = |what| {
            if flags & what == 0 {
                return None;
            }
            let n = usize::try_from(size(what)).ok()?;
            let mut bytes = vec![0; n];
            if n != 0 {
                // SAFETY: writable buffer of n bytes, checked again after copy.
                let got =
                    unsafe { ImmGetCompositionStringW(self.1, what, bytes.as_mut_ptr(), n as u32) };
                if got < 0 || got as usize > n {
                    return None;
                }
                bytes.truncate(got as usize);
            }
            Some(bytes)
        };
        let string = |what| {
            take(what).map(|b| {
                String::from_utf16_lossy(
                    &b.as_chunks::<2>()
                        .0
                        .iter()
                        .copied()
                        .map(u16::from_le_bytes)
                        .collect::<Vec<_>>(),
                )
            })
        };
        Update {
            result: string(0x800),
            preedit: string(8),
            cursor: (flags & 0x80 != 0)
                .then(|| usize::try_from(size(0x80)).ok())
                .flatten(),
            attributes: take(0x10),
            clauses: take(0x20).map(|b| {
                b.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&x| u32::from_le_bytes(x) as usize)
                    .collect()
            }),
        }
    }
}
fn candidate(r: Rect, scale: f32) -> Candidate {
    let px = |x| to_pixels(x, scale);
    let (left, top) = (px(r.x), px(r.y));
    let exclude = RECT {
        left,
        top,
        right: px(r.end_x()).max(left + 1),
        bottom: px(r.end_y()).max(top + 1),
    };
    Candidate {
        index: 0,
        style: 0x80,
        point: POINT {
            x: left,
            y: exclude.bottom,
        },
        exclude,
    }
}
pub fn place(window: &Window, r: Rect, scale: f32) {
    if let Some(c) = Context::get(window.handle()) {
        let form = candidate(r, scale);
        let inline = Composition {
            style: 2,
            point: POINT {
                x: form.exclude.left,
                y: form.exclude.top,
            },
            area: RECT::default(),
        };
        // SAFETY: both input records live until their synchronous calls return.
        unsafe {
            ImmSetCompositionWindow(c.1, &inline);
            ImmSetCandidateWindow(c.1, &form);
        }
    }
}

/// Register once. Both callbacks look up the focused, writable field. Do not
/// keep a mutable borrow across ImmNotifyIME, which may synchronously reenter.
pub fn attach(
    window: &Window,
    active: impl Fn() -> bool + 'static,
    dispatch: impl Fn(Message) -> Option<Feed> + 'static,
) {
    let w = window.handle();
    window.answer_with(Box::new(move |m, wp, lp| {
        if !matches!(
            m,
            WM_IME_STARTCOMPOSITION
                | WM_IME_ENDCOMPOSITION
                | WM_IME_COMPOSITION
                | WM_IME_REQUEST
                | WM_IME_SETCONTEXT
                | WM_KILLFOCUS
                | WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
        ) || !active()
        {
            return None;
        }
        match m {
            WM_IME_SETCONTEXT => {
                // SAFETY: forward this same message without ISC_SHOWUICOMPOSITIONWINDOW.
                return Some(
                    unsafe { DefWindowProcW(w, m, wp, LPARAM(lp.0 & !0x80000000isize)) }.0,
                );
            }
            WM_IME_STARTCOMPOSITION => dispatch(Message::Start),
            WM_IME_ENDCOMPOSITION => dispatch(Message::End),
            WM_IME_COMPOSITION => dispatch(Message::Change(Context::get(w)?.read(lp.0 as u32))),
            WM_IME_REQUEST if wp.0 == 5 && lp.0 != 0 => {
                // SAFETY: IMR_CONFIRMRECONVERTSTRING supplies a RECONVERTSTRING.
                // Read only its fixed header and check offsets before dispatch.
                let ptr = lp.0 as *const u32;
                let fields = unsafe {
                    if ptr.read_unaligned() < 32 {
                        return Some(0);
                    }
                    ptr.cast::<[u32; 8]>().read_unaligned()
                };
                let [_, _, len, _, count, offset, _, _] = fields;
                let start = offset as usize / 2;
                let end = start + count as usize;
                if !offset.is_multiple_of(2) || end > len as usize {
                    return Some(0);
                }
                return Some(dispatch(Message::Confirm(start..end)).is_some() as isize);
            }
            WM_IME_REQUEST if matches!(wp.0, 4 | 7) => {
                let data = dispatch(Message::Feed(wp.0 == 4))?.bytes();
                if lp.0 != 0 {
                    // SAFETY: IMR_RECONVERTSTRING / IMR_DOCUMENTFEED supply a writable
                    // RECONVERTSTRING. Check dwSize before copying any part of it.
                    unsafe {
                        let dst = lp.0 as *mut u8;
                        if dst.cast::<u32>().read_unaligned() < data.len() as u32 {
                            return Some(0);
                        }
                        dst.copy_from_nonoverlapping(data.as_ptr(), data.len());
                    }
                }
                return Some(data.len() as isize);
            }
            WM_KILLFOCUS | WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                complete_context(w);
                dispatch(Message::Complete);
                return None;
            }
            _ => return None,
        };
        Some(0)
    }));
}
fn complete_context(w: HWND) {
    if let Some(c) = Context::get(w) {
        // SAFETY: NI_COMPOSITIONSTR, CPS_COMPLETE, no pointer arguments.
        unsafe {
            ImmNotifyIME(c.1, 0x15, 1, 0);
        }
    }
}
pub fn complete(window: &Window) {
    complete_context(window.handle());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusion_and_feed_units() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let c = candidate(Rect::new(20., 40., 1., 16.), scale);
            assert_eq!(c.point.y, (56. * scale) as i32);
            assert_eq!(c.exclude.left, (20. * scale) as i32);
        }
        let b = Feed {
            text: "😀 한국".into(),
            target: 3..5,
        }
        .bytes();
        assert_eq!(b.len(), 44);
        assert_eq!(b[20], 6);
        assert_eq!(b[24], 2);
    }
    #[test]
    #[ignore = "hidden window under gui_lock"]
    fn reconversion_size_and_buffer() {
        use crate::ui::window::{
            Kind,
            tests::{alone, made, send},
        };
        let _lock = alone();
        let (w, _) = made(Kind::Main, false);
        attach(
            &w,
            || true,
            |_| {
                Some(Feed {
                    text: "한".into(),
                    target: 0..1,
                })
            },
        );
        for op in [4, 7] {
            let size = send(&w, WM_IME_REQUEST, op, 0);
            assert_eq!(size, 36);
            let mut buf = [0u32; 9];
            buf[0] = 36;
            assert_eq!(
                send(&w, WM_IME_REQUEST, op, buf.as_mut_ptr() as isize),
                size
            );
            assert_eq!(buf[8], '한' as u32);
        }
    }
}
