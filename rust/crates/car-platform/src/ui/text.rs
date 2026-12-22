//! Words on the screen, through DirectWrite (WINDOW-DESIGN.md 3.5): the face each language is set in, a paragraph laid
//! out in a room, and where each of its letters stands.
//!
//! **A Korean word is never broken inside.** DirectWrite ends a line between any two Hangul syllables, whatever
//! wrapping it is asked for (measured by the prototype); the C# window broke such text itself (SoftTheme.cs `Wrap`).
//! Here the string DirectWrite is given, and only that one, holds a word joiner (U+2060) at each place inside a word
//! where it might end a line ([`Shown`]). The joiner is drawn as nothing and takes no room. Everything else - the
//! accessible name, a selection, the clipboard, every offset that comes in or goes out - is of the words as they were
//! given ([`Paragraph::text`], [`Paragraph::slice`]): a joiner that is ours never leaves this file. A word wider than
//! its whole room is still broken where it must be, as the C# window and the panel (`overflow-wrap`) break it.
//!
//! Offsets are UTF-16 units of the given text, as Windows' own text calls, the IME and UI Automation count.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::core::{BOOL, HSTRING};

use super::{DrawError, Drawing, Drawn, Point, Rect, Step};
use crate::typeface::{SCRIPT_FACES, SEGOE};

/// The room of a line that is only measured: wider than any screen, and still exact to a sixteenth of a DIP in `f32`.
const UNBOUNDED: f32 = 1_000_000.0;
/// How many laid-out paragraphs are kept; past it the half that was not asked for the longest goes.
pub const KEPT: usize = 1024;
/// How many ways of setting a line are kept; past it they are made again.
const FORMATS: usize = 64;

/// How heavy a role is drawn. CSS's 400 and 500 are both `Regular`, as in the C# window (`Soft.Weighted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    /// 600: the face's own semibold where the language's face has one, its Bold otherwise.
    Strong,
}

/// How large and how heavy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub size: f32,
    pub weight: Weight,
}

/// What a text does with the room it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fit {
    /// One line, whatever its room.
    Line,
    /// One line, ended with an ellipsis where its room ends.
    Ellipsis,
    /// As many lines as it takes, each ending between words.
    Words,
}

/// Where a line stands in its room, along the way it is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Start,
    Centre,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Reading {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// All a text is laid out by, its words aside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub style: Style,
    pub fit: Fit,
    pub align: Align,
    /// The room across, in DIPs; anything not finite is a line with no end.
    pub room: f32,
}

impl Setting {
    /// One line of `style` in no particular room: how wide it is.
    pub fn line(style: Style) -> Setting {
        Setting {
            style,
            fit: Fit::Line,
            align: Align::Start,
            room: f32::INFINITY,
        }
    }

    /// `style` wrapped between its words in `room`.
    pub fn words(style: Style, room: f32) -> Setting {
        Setting {
            style,
            fit: Fit::Words,
            align: Align::Start,
            room,
        }
    }
}

/// How much room a laid-out text takes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extent {
    pub width: f32,
    pub height: f32,
    pub lines: usize,
}

/// One line of a paragraph: which units of the given text it holds (the space or break it ends at left out), and
/// where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub range: Range<usize>,
    pub top: f32,
    pub height: f32,
    pub baseline: f32,
    /// It ends because the next word had no room, not because the text says so.
    pub wrapped: bool,
}

fn is_hangul(c: char) -> bool {
    matches!(c,
        '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}' |
        '\u{AC00}'..='\u{D7AF}' | '\u{D7B0}'..='\u{D7FF}')
}

/// A vowel or a final consonant that joins the letter before it into one syllable, or a mark on it: nothing may come
/// between the two.
fn is_attached(c: char) -> bool {
    matches!(c,
        '\u{1160}'..='\u{11FF}' | '\u{D7B0}'..='\u{D7FF}' | '\u{0300}'..='\u{036F}' |
        '\u{200C}'..='\u{200D}' | '\u{20D0}'..='\u{20FF}' | '\u{302A}'..='\u{302F}' |
        '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0100}'..='\u{E01EF}')
}

/// A character a line may end before or after: Chinese and Japanese are set without spaces (`Soft.BreaksAnywhere`).
fn breaks_anywhere(c: char) -> bool {
    matches!(c, '\u{2E80}'..='\u{312F}' | '\u{3190}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}')
}

/// A character Windows may end a line after though no space follows it.
fn breaks_after(c: char) -> bool {
    matches!(
        c,
        '-' | '/' | '|' | '?' | '!' | '%' | '\\' | '\u{00AD}' | '\u{2010}' | '\u{2012}'
            ..='\u{2014}' | '\u{2026}'
    )
}

/// Whether a line of Korean text has to be kept from ending between `a` and `b`.
fn joins(a: char, b: char) -> bool {
    !(a.is_whitespace()
        || b.is_whitespace()
        || a.is_control()
        || b.is_control()
        || is_attached(b)
        || breaks_anywhere(a)
        || breaks_anywhere(b))
        && (is_hangul(a) || is_hangul(b) || breaks_after(a))
}

/// The string DirectWrite is given for a text, and the way back from its offsets to the text's.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    units: Vec<u16>,
    /// The offsets of the given text a joiner stands before, in order.
    joined: Vec<usize>,
}

/// U+2060 WORD JOINER.
const JOINER: u16 = 0x2060;

impl Shown {
    /// `text` with a joiner wherever a line of Korean may not end; text with no Korean in it is itself.
    pub fn of(text: &str) -> Shown {
        if !text.chars().any(is_hangul) {
            return Shown {
                units: text.encode_utf16().collect(),
                joined: Vec::new(),
            };
        }
        let mut units = Vec::with_capacity(text.len());
        let mut joined = Vec::new();
        let mut before = None;
        let mut at = 0;
        for c in text.chars() {
            if before.is_some_and(|a| joins(a, c)) {
                units.push(JOINER);
                joined.push(at);
            }
            units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            at += c.len_utf16();
            before = Some(c);
        }
        Shown { units, joined }
    }

    /// What DirectWrite is given.
    pub fn units(&self) -> &[u16] {
        &self.units
    }

    /// Where the unit at `at` of the given text is in what is shown: past the joiner before it.
    fn forward(&self, at: usize) -> usize {
        at + self.joined.partition_point(|&joined| joined <= at)
    }

    /// The same for the end of a run: before the joiner that follows it.
    fn forward_end(&self, at: usize) -> usize {
        at + self.joined.partition_point(|&joined| joined < at)
    }

    /// The offset in the given text of the shown unit at `at`; a joiner's own is the letter's after it.
    fn back(&self, at: usize) -> usize {
        // Joiner number k stands at joined[k] + k.
        let (mut low, mut high) = (0, self.joined.len());
        while low < high {
            let middle = (low + high) / 2;
            if self.joined[middle] + middle < at {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        at - low
    }
}

/// `range`, in UTF-16 units of `text`, as the text it holds. A range that ends inside a character ends after it.
fn units_of(text: &str, range: Range<usize>) -> &str {
    let mut start = None;
    let mut at = 0;
    for (byte, c) in text.char_indices() {
        if start.is_none() && at >= range.start {
            start = Some(byte);
        }
        if at >= range.end {
            return &text[start.unwrap_or(byte)..byte];
        }
        at += c.len_utf16();
    }
    &text[start.unwrap_or(text.len())..]
}

/// The face the words of `language` are set in, as Windows sets them on a Windows of that language
/// (docs/BRAND.md; `typeface::SCRIPT_FACES`): Segoe UI for every language it covers.
pub fn face_of(language: &str) -> &'static str {
    SCRIPT_FACES
        .iter()
        .find(|(code, _)| *code == language)
        .map_or(SEGOE, |(_, face)| face)
}

/// What 600 is in `face`: Segoe UI and Yu Gothic UI have a semibold; Malgun Gothic, the Chinese faces and Leelawadee
/// UI are drawn in their Bold (SurfaceFonts.cs `FontCandidates`).
fn strong_of(face: &str) -> DWRITE_FONT_WEIGHT {
    if face == SEGOE || face == "Yu Gothic UI" {
        DWRITE_FONT_WEIGHT_SEMI_BOLD
    } else {
        DWRITE_FONT_WEIGHT_BOLD
    }
}

/// A text laid out: DirectWrite's layout of what is shown, and the words as they were given.
pub struct Paragraph {
    layout: IDWriteTextLayout,
    shown: Shown,
    text: Box<str>,
    setting: Setting,
    extent: Extent,
}

impl Paragraph {
    /// The words as they were given: the accessible name, and what is copied.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The words between two offsets, as they were given: a selection, or what is copied of it.
    pub fn slice(&self, range: Range<usize>) -> &str {
        units_of(&self.text, range)
    }

    pub fn setting(&self) -> &Setting {
        &self.setting
    }

    pub fn extent(&self) -> Extent {
        self.extent
    }

    pub(super) fn layout(&self) -> &IDWriteTextLayout {
        &self.layout
    }

    fn line_metrics(&self) -> Vec<DWRITE_LINE_METRICS> {
        let mut count = 0;
        // SAFETY: asks for the number of lines alone; it answers ERROR_INSUFFICIENT_BUFFER and sets `count`.
        let _ = unsafe { self.layout.GetLineMetrics(None, &mut count) };
        let mut found = vec![DWRITE_LINE_METRICS::default(); count as usize];
        // SAFETY: a buffer of this frame, as long as the slice says.
        if unsafe { self.layout.GetLineMetrics(Some(&mut found), &mut count) }.is_err() {
            found.clear();
        }
        found
    }

    /// Whether some of it is not seen: a line wider than its room, or one ended with an ellipsis.
    pub fn is_cut(&self) -> bool {
        match self.setting.fit {
            Fit::Ellipsis => self
                .line_metrics()
                .iter()
                .any(|line| line.isTrimmed.as_bool()),
            // A hundredth of a DIP is DirectWrite's own rounding, not a letter.
            Fit::Line | Fit::Words => self.extent.width > self.setting.room + 0.01,
        }
    }

    /// The narrowest room its words go in unbroken: how wide its widest word is.
    pub fn narrowest(&self) -> Drawn<f32> {
        // SAFETY: a plain question to a layout this value owns.
        unsafe { self.layout.DetermineMinWidth() }.step("DetermineMinWidth")
    }

    /// Its lines, in order.
    pub fn lines(&self) -> Vec<Line> {
        let (mut start, mut top) = (0usize, 0.0f32);
        let found = self.line_metrics();
        let last = found.len().saturating_sub(1);
        found
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let next = start + line.length as usize;
                let end = next - line.trailingWhitespaceLength as usize;
                let answer = Line {
                    range: self.shown.back(start)..self.shown.back(end),
                    top,
                    height: line.height,
                    baseline: top + line.baseline,
                    wrapped: line.newlineLength == 0 && index < last,
                };
                start = next;
                top += line.height;
                answer
            })
            .collect()
    }

    /// Where the caret stands before the unit at `at`, a DIP wide. `upstream`: at a place where a line was wrapped,
    /// the end of the line above rather than the start of the one below.
    pub fn caret(&self, at: usize, upstream: bool) -> Drawn<Rect> {
        let trailing = upstream && at > 0;
        let place = if trailing {
            self.shown.forward(at - 1)
        } else {
            self.shown.forward(at)
        };
        let (mut x, mut y) = (0.0, 0.0);
        let mut found = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: three values of this frame are written; an offset past the end answers the end.
        unsafe {
            self.layout
                .HitTestTextPosition(place as u32, trailing, &mut x, &mut y, &mut found)
        }
        .step("HitTestTextPosition")?;
        Ok(Rect::new(x, y, 1.0, found.height))
    }

    /// The offset the point `at` falls on, and whether that is the end of a wrapped line rather than the next one's
    /// start.
    pub fn hit(&self, at: Point) -> Drawn<(usize, bool)> {
        let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
        let mut found = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: three values of this frame are written; a point outside answers the nearest letter.
        unsafe {
            self.layout
                .HitTestPoint(at.x, at.y, &mut trailing, &mut inside, &mut found)
        }
        .step("HitTestPoint")?;
        let unit = found.textPosition as usize
            + if trailing.as_bool() {
                found.length as usize
            } else {
                0
            };
        let unit = self.shown.back(unit);
        let lines = self.lines();
        let Some(line) = lines
            .iter()
            .find(|line| at.y < line.top + line.height)
            .or(lines.last())
        else {
            return Ok((0, false));
        };
        let unit = unit.clamp(line.range.start, line.range.end);
        Ok((unit, line.wrapped && unit == line.range.end))
    }

    /// The boxes that cover the units of `range`: one for each line it crosses, and more where the direction turns.
    pub fn boxes(&self, range: Range<usize>) -> Drawn<Vec<Rect>> {
        if range.is_empty() {
            return Ok(Vec::new());
        }
        let start = self.shown.forward(range.start);
        let length = self.shown.forward_end(range.end) - start;
        let mut count = 0;
        // SAFETY: asks for the number of boxes alone, written to a value of this frame.
        let _ = unsafe {
            self.layout
                .HitTestTextRange(start as u32, length as u32, 0.0, 0.0, None, &mut count)
        };
        let mut found = vec![DWRITE_HIT_TEST_METRICS::default(); count as usize];
        // SAFETY: a buffer of this frame, as long as the slice says.
        unsafe {
            self.layout.HitTestTextRange(
                start as u32,
                length as u32,
                0.0,
                0.0,
                Some(&mut found),
                &mut count,
            )
        }
        .step("HitTestTextRange")?;
        Ok(found
            .iter()
            .map(|each| Rect::new(each.left, each.top, each.width, each.height))
            .collect())
    }

    /// The box its ink fills, which is not the box its letters are set in: a title is lined up by its first letter's
    /// own edge (audit G3), asked of the font rather than looked for in a picture.
    pub fn ink(&self) -> Drawn<Rect> {
        // SAFETY: a plain question to a layout this value owns.
        let over = unsafe { self.layout.GetOverhangMetrics() }.step("GetOverhangMetrics")?;
        // SAFETY: as above.
        let (across, down) = unsafe { (self.layout.GetMaxWidth(), self.layout.GetMaxHeight()) };
        let (x, y) = (-over.left, -over.top);
        Ok(Rect::new(
            x,
            y,
            across + over.right - x,
            down + over.bottom - y,
        ))
    }
}

/// A setting as a key: its lengths by their bits.
fn key(text: &str, setting: &Setting) -> u64 {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    setting.style.size.to_bits().hash(&mut hash);
    setting.style.weight.hash(&mut hash);
    setting.fit.hash(&mut hash);
    setting.align.hash(&mut hash);
    setting.room.to_bits().hash(&mut hash);
    hash.finish()
}

struct Kept {
    paragraph: Rc<Paragraph>,
    used: u64,
}

#[derive(Default)]
struct Shelf {
    paragraphs: HashMap<u64, Kept>,
    asked: u64,
}

struct Format {
    style: Style,
    fit: Fit,
    align: Align,
    format: IDWriteTextFormat,
}

/// Lays out one language's words. It keeps what it laid out, by the words and everything they were laid out by, up to
/// [`KEPT`]; [`Typesetter::forget`] drops all of it, for a window that is hidden.
pub struct Typesetter {
    drawing: Drawing,
    face: &'static str,
    locale: HSTRING,
    reading: Reading,
    formats: RefCell<Vec<Format>>,
    shelf: RefCell<Shelf>,
}

impl Typesetter {
    /// For the words of `language` (a catalog's name), read `reading`.
    pub fn new(drawing: &Drawing, language: &str, reading: Reading) -> Typesetter {
        Typesetter {
            drawing: drawing.clone(),
            face: face_of(language),
            locale: HSTRING::from(language),
            reading,
            formats: RefCell::default(),
            shelf: RefCell::default(),
        }
    }

    pub fn face(&self) -> &'static str {
        self.face
    }

    pub fn reading(&self) -> Reading {
        self.reading
    }

    fn format(&self, setting: &Setting) -> Drawn<IDWriteTextFormat> {
        let Setting {
            style, fit, align, ..
        } = *setting;
        let mut formats = self.formats.borrow_mut();
        if let Some(found) = formats
            .iter()
            .find(|each| each.style == style && each.fit == fit && each.align == align)
        {
            return Ok(found.format.clone());
        }
        let dwrite = &self.drawing.0.dwrite;
        let weight = match style.weight {
            Weight::Regular => DWRITE_FONT_WEIGHT_NORMAL,
            Weight::Strong => strong_of(self.face),
        };
        // SAFETY: calls on a format this frame made, with strings and values that outlive them. A family this Windows
        // does not have is stood in for by DirectWrite's own fallback, letter by letter.
        let format = unsafe {
            let format = dwrite
                .CreateTextFormat(
                    &HSTRING::from(self.face),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    style.size,
                    &self.locale,
                )
                .step("CreateTextFormat")?;
            format
                .SetReadingDirection(match self.reading {
                    Reading::LeftToRight => DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
                    Reading::RightToLeft => DWRITE_READING_DIRECTION_RIGHT_TO_LEFT,
                })
                .step("SetReadingDirection")?;
            // DirectWrite's leading edge follows the reading direction, as Start does.
            format
                .SetTextAlignment(match align {
                    Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Align::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })
                .step("SetTextAlignment")?;
            format
                .SetWordWrapping(match fit {
                    Fit::Words => DWRITE_WORD_WRAPPING_WRAP,
                    Fit::Line | Fit::Ellipsis => DWRITE_WORD_WRAPPING_NO_WRAP,
                })
                .step("SetWordWrapping")?;
            if fit == Fit::Ellipsis {
                let sign = dwrite
                    .CreateEllipsisTrimmingSign(&format)
                    .step("CreateEllipsisTrimmingSign")?;
                format
                    .SetTrimming(
                        &DWRITE_TRIMMING {
                            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                            delimiter: 0,
                            delimiterCount: 0,
                        },
                        &sign,
                    )
                    .step("SetTrimming")?;
            }
            format
        };
        // A handful of roles, each in two or three ways; those of a text size that is no more go with the rest.
        if formats.len() >= FORMATS {
            formats.clear();
        }
        formats.push(Format {
            style,
            fit,
            align,
            format: format.clone(),
        });
        Ok(format)
    }

    fn lay_out(&self, text: &str, setting: &Setting) -> Drawn<Paragraph> {
        let format = self.format(setting)?;
        let shown = Shown::of(text);
        if u32::try_from(shown.units.len()).is_err() {
            return Err(DrawError {
                step: "a text longer than DirectWrite counts",
                code: 0,
            });
        }
        let room = if setting.room.is_finite() {
            setting.room.max(0.0)
        } else {
            UNBOUNDED
        };
        // SAFETY: the layout copies the units; the format is this value's.
        let layout = unsafe {
            self.drawing
                .0
                .dwrite
                .CreateTextLayout(&shown.units, &format, room, UNBOUNDED)
        }
        .step("CreateTextLayout")?;
        let mut found = DWRITE_TEXT_METRICS::default();
        // SAFETY: one structure of this frame is written.
        unsafe { layout.GetMetrics(&mut found) }.step("IDWriteTextLayout.GetMetrics")?;
        Ok(Paragraph {
            layout,
            shown,
            text: text.into(),
            setting: *setting,
            extent: Extent {
                width: found.width,
                height: found.height,
                lines: found.lineCount as usize,
            },
        })
    }

    /// `text` laid out by `setting`, kept for the next time it is asked for.
    pub fn paragraph(&self, text: &str, setting: &Setting) -> Drawn<Rc<Paragraph>> {
        let key = key(text, setting);
        {
            let shelf = &mut *self.shelf.borrow_mut();
            shelf.asked += 1;
            if let Some(kept) = shelf.paragraphs.get_mut(&key)
                && *kept.paragraph.text == *text
                && kept.paragraph.setting == *setting
            {
                kept.used = shelf.asked;
                return Ok(kept.paragraph.clone());
            }
        }
        let made = Rc::new(self.lay_out(text, setting)?);
        let shelf = &mut *self.shelf.borrow_mut();
        if shelf.paragraphs.len() >= KEPT {
            let mut used: Vec<u64> = shelf.paragraphs.values().map(|kept| kept.used).collect();
            used.sort_unstable();
            let middle = used[used.len() / 2];
            shelf.paragraphs.retain(|_, kept| kept.used > middle);
        }
        shelf.paragraphs.insert(
            key,
            Kept {
                paragraph: made.clone(),
                used: shelf.asked,
            },
        );
        Ok(made)
    }

    /// How many paragraphs are kept.
    pub fn kept(&self) -> usize {
        self.shelf.borrow().paragraphs.len()
    }

    /// Drops every paragraph and format kept: the window was hidden, or its text size changed.
    pub fn forget(&self) {
        *self.shelf.borrow_mut() = Shelf::default();
        self.formats.borrow_mut().clear();
    }
}

#[cfg(test)]
mod tests;
