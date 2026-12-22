//! The words on a control: what they are, how much room they take, and drawing them in a colour that is on its way.
//!
//! The C# window writes with GDI, which keeps a sixth of the line's height free before a text and a quarter after it.
//! Every width of its controls has that in it, so [`Margin::Kept`] keeps it here.

use car_platform::ui::text::{Align, Extent, Fit, Setting};
use car_platform::ui::{Colour, Point, Rect};

use crate::layout::{Measuring, Widths};
use crate::theme::{Role, TextSize};
use crate::tree::{Change, Paint};

/// A line measured to fit is given this much more, or its own rounding could break it.
const HAIR: f32 = 0.02;

/// What is free before and after the words, beyond a control's own room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Margin {
    None,
    Kept,
    /// Both after them.
    After,
}

/// A control's words. Where the room is too small they go on in the next line; they are never cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    text: String,
    role: Role,
    align: Align,
    margin: Margin,
}

/// `length` in the next whole pixels up, in DIPs.
fn up(length: f32, scale: f32) -> f32 {
    (length * scale - 1e-3).ceil() / scale
}

impl Words {
    pub fn new(text: impl Into<String>, role: Role, align: Align, margin: Margin) -> Words {
        Words {
            text: text.into(),
            role,
            align,
            margin,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn set(&mut self, text: &str) -> Option<Change> {
        (self.text != text).then(|| {
            text.clone_into(&mut self.text);
            Change::Size
        })
    }

    pub fn setting(&self, text: TextSize, room: f32) -> Setting {
        Setting {
            style: self.role.style(text),
            fit: Fit::Words,
            align: self.align,
            room: room.max(0.0),
        }
    }

    /// What is free before and after them, where a line of theirs is `line` tall.
    pub fn margins(&self, line: f32, scale: f32) -> (f32, f32) {
        match self.margin {
            Margin::None => (0.0, 0.0),
            Margin::Kept => (up(line / 6.0, scale), up(line / 4.0, scale)),
            Margin::After => (0.0, up(line / 6.0, scale) + up(line / 4.0, scale)),
        }
    }

    pub fn widths(&self, with: &Measuring<'_>) -> Widths {
        if self.text.is_empty() {
            return Widths::default();
        }
        let style = self.role.style(with.text);
        let line = with.measure.extent(&self.text, &Setting::line(style));
        let (before, after) = self.margins(line.height, with.scale);
        let whole = |width: f32| before + up(width, with.scale) + after + HAIR;
        Widths {
            least: whole(with.measure.narrowest(&self.text, style)),
            ideal: whole(line.width),
        }
    }

    /// How much room they take in `room` across, which holds what is free beside them too.
    pub fn extent(&self, with: &Measuring<'_>, room: f32) -> Extent {
        if self.text.is_empty() {
            return Extent::default();
        }
        let style = self.role.style(with.text);
        let line = with.measure.extent(&self.text, &Setting::line(style));
        let (before, after) = self.margins(line.height, with.scale);
        with.measure
            .extent(&self.text, &self.setting(with.text, room - before - after))
    }

    /// Draws them in `rect`, in the middle of its height.
    pub fn draw(&self, with: &Paint<'_, '_>, rect: Rect, ink: Colour) {
        self.set_in(with, rect, ink, |tall| (rect.h - tall) / 2.0);
    }

    /// Draws them down from the top of `rect`.
    pub fn draw_down(&self, with: &Paint<'_, '_>, rect: Rect, ink: Colour) {
        self.set_in(with, rect, ink, |_| 0.0);
    }

    /// Draws them in one line in the middle of the height of `rect`, an ellipsis where they do not fit, `role` for their
    /// weight.
    pub fn draw_line(&self, with: &Paint<'_, '_>, rect: Rect, role: Role, ink: Colour) {
        let style = role.style(with.text);
        let Ok(line) = with.setter.paragraph(&self.text, &Setting::line(style)) else {
            return;
        };
        let (before, after) = self.margins(line.extent().height, with.painter.scale());
        let room = Rect::new(before, 0.0, (rect.w - before - after).max(0.0), rect.h);
        let room = with.flow.place(room, rect.w).moved(rect.x, rect.y);
        let setting = Setting {
            style,
            fit: Fit::Ellipsis,
            ..self.setting(with.text, room.w)
        };
        self.write(with, room, &setting, ink);
    }

    /// How wide one line of them is in `role`, with what is free beside it, and how tall.
    pub fn line(&self, with: &Measuring<'_>, role: Role) -> Extent {
        let line = with
            .measure
            .extent(&self.text, &Setting::line(role.style(with.text)));
        let (before, after) = self.margins(line.height, with.scale);
        Extent {
            width: before + up(line.width, with.scale) + after,
            height: up(line.height, with.scale),
            lines: line.lines,
        }
    }

    /// Draws them in `rect` laid out by `setting`, in the middle of its height.
    pub fn write(&self, with: &Paint<'_, '_>, rect: Rect, setting: &Setting, ink: Colour) {
        if let Ok(words) = with.setter.paragraph(&self.text, setting) {
            let top = rect.y + (rect.h - words.extent().height) / 2.0;
            with.painter.text(&words, Point::new(rect.x, top), ink);
        }
    }

    fn set_in(&self, with: &Paint<'_, '_>, rect: Rect, ink: Colour, down: impl Fn(f32) -> f32) {
        if self.text.is_empty() {
            return;
        }
        let one = Setting::line(self.role.style(with.text));
        // What cannot be laid out is not drawn; the layout gave it no room either.
        let Ok(line) = with.setter.paragraph(&self.text, &one) else {
            return;
        };
        let (before, after) = self.margins(line.extent().height, with.painter.scale());
        let room = Rect::new(before, 0.0, rect.w - before - after, rect.h);
        let room = with.flow.place(room, rect.w);
        let setting = self.setting(with.text, room.w);
        if let Ok(words) = with.setter.paragraph(&self.text, &setting) {
            let top = rect.y + down(words.extent().height);
            with.painter
                .text(&words, Point::new(rect.x + room.x, top), ink);
        }
    }
}
