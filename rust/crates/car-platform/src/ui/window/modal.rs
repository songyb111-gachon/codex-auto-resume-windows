//! A held owner and two owned windows on the same pump. Creation never
//! shows either window. The caller presents the first frame before reveal.
use super::*;
use crate::ui::frame::Bounds;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW;

impl Window {
    /// SoftChrome.cs 2630. Ignore invisible resize margins when centring.
    pub fn visible_frame(&self) -> Pixels {
        let full = self.place();
        let mut rect = RECT::default();
        // SAFETY: live window, writable RECT of the size supplied.
        let read = unsafe {
            DwmGetWindowAttribute(
                self.handle(),
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut rect).cast(),
                size_of::<RECT>() as u32,
            )
        };
        let seen = screen::from_rect(&rect);
        if read.is_ok()
            && seen.w > 0
            && seen.h > 0
            && full.common(seen) == seen
            && [
                seen.x - full.x,
                seen.y - full.y,
                full.right() - seen.right(),
                full.bottom() - seen.bottom(),
            ]
            .iter()
            .all(|&n| n <= 64)
        {
            seen
        } else {
            full
        }
    }
}

/// SoftChrome.cs 315, 2619.
pub fn centred(owner: Pixels, work: Pixels, (w, h): (i32, i32)) -> Pixels {
    let mut x = owner.x + (owner.w - w) / 2;
    let mut y = owner.y + (owner.h - h) / 2;
    if work.w > 0 && work.h > 0 {
        x = x.min(work.right() - w).max(work.x);
        y = y.min(work.bottom() - h).max(work.y);
    }
    Pixels::new(x, y, w, h)
}

/// ButtonBase mnemonic syntax, including a literal && and a CJK suffix.
/// A title and a message are literal and must not pass through here.
pub fn button_word(text: &str) -> (String, Option<char>) {
    let mut name = String::new();
    let mut key = None;
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        if c != '&' {
            name.push(c);
            continue;
        }
        if let Some(next) = letters.next() {
            if next != '&' && key.is_none() {
                key = Some(next);
            }
            name.push(next);
        }
    }
    (name, key)
}

pub struct Veil {
    window: Window,
    picture: Picture,
    at: (i32, i32),
}
impl Veil {
    pub fn new<R: Receiver + 'static>(
        owner: &Window,
        receiver: &Rc<RefCell<R>>,
        at: Pixels,
        paint: impl FnOnce(&mut [u8]),
    ) -> Drawn<Self> {
        let mut picture = Picture::new((at.w, at.h))?;
        paint(picture.bytes());
        let window = Window::new(
            Plan {
                kind: Kind::Veil(owner),
                title: "",
                at,
                sizes: Sizes::new((at.w as f32, at.h as f32), (0., 0.)),
                framed: None,
            },
            receiver,
        )?;
        Ok(Self {
            window,
            picture,
            at: (at.x, at.y),
        })
    }
    fn behind(&self, dialog: &Window) -> Drawn<()> {
        // SAFETY: two live windows on this thread. Keep the layer out of
        // the topmost band and below the dialog even when it is inactive.
        unsafe {
            SetWindowPos(
                self.window.handle(),
                Some(dialog.handle()),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        }
        .step("place dialog veil")
    }
}

pub struct Modal {
    pub veil: Option<Veil>,
    pub dialog: Window,
}
impl Modal {
    pub fn new<R: Receiver + 'static>(
        plan: Plan<'_>,
        receiver: &Rc<RefCell<R>>,
        work: Pixels,
        veil: Option<Veil>,
    ) -> Drawn<Self> {
        let Kind::Dialog {
            owner, holds: true, ..
        } = plan.kind
        else {
            return Err(crate::ui::DrawError {
                step: "a modal dialog needs a held owner",
                code: 0,
            });
        };
        let dialog = Window::new(plan, receiver)?;
        dialog.set_sizes(dialog.sizes());
        let full = dialog.place();
        let seen = dialog.visible_frame();
        let at = centred(owner.visible_frame(), work, (seen.w, seen.h));
        dialog.move_to(Pixels::new(
            at.x + full.x - seen.x,
            at.y + full.y - seen.y,
            full.w,
            full.h,
        ));
        Ok(Self { dialog, veil })
    }
    pub fn fade(&self, alpha: u8) -> Drawn<()> {
        self.dialog.fade(alpha)?;
        if let Some(v) = &self.veil {
            v.window.lay(&v.picture, v.at, alpha)?;
        }
        Ok(())
    }
    /// Called once after the first complete paint, and when the owner returns.
    pub fn reveal(&self, alpha: u8) -> Drawn<()> {
        self.fade(alpha)?;
        self.dialog.show(Show::Normal);
        if let Some(v) = &self.veil {
            v.behind(&self.dialog)?;
        }
        self.dialog.drawn();
        Ok(())
    }
    pub fn hide(&self) {
        if let Some(v) = &self.veil {
            v.window.show(Show::Hidden);
        }
        self.dialog.show(Show::Hidden);
    }
}
#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn centre_and_clamp() {
        let owner = Pixels::new(-300, 10, 500, 400);
        assert_eq!(
            centred(owner, Pixels::default(), (300, 100)),
            Pixels::new(-200, 160, 300, 100)
        );
        assert_eq!(
            centred(owner, Pixels::new(-100, 0, 800, 200), (300, 100)),
            Pixels::new(-100, 100, 300, 100)
        );
    }
    #[test]
    #[ignore = "under gui_lock, never shown"]
    fn held_until_drop() {
        use super::super::tests::{Book, FAR, alone, plan};
        let _guard = alone();
        let book = Rc::new(RefCell::new(Book::default()));
        let owner = Window::new(plan(Kind::Main, false), &book).unwrap();
        for _ in 0..2 {
            let veil = Veil::new(&owner, &book, FAR, |bytes| bytes.fill(0)).unwrap();
            let kind = Kind::Dialog {
                owner: &owner,
                holds: true,
                sizable: false,
            };
            let modal = Modal::new(plan(kind, false), &book, FAR, Some(veil)).unwrap();
            assert!(!owner.enabled());
            assert!(!shown(modal.dialog.handle()));
            assert!(!shown(modal.veil.as_ref().unwrap().window.handle()));
            modal.fade(0).unwrap();
            modal.fade(255).unwrap();
            drop(modal);
            assert!(owner.enabled());
        }
    }
}
