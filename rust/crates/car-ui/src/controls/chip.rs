//! A state in a word (SoftTheme.cs `Soft.Chip`): the word in the state's colour on a pill with a breath of it. No line
//! and no shadow; in high contrast no pill either.

use car_brand::checkbox::LAYOUT;
use car_platform::ui::Rect;
use car_platform::ui::text::{Align, Fit, Setting};

use super::{
    Access, Kind, Value, exact,
    words::{Margin, Words},
};
use crate::layout::{Measuring, Widths};
use crate::theme::{Corner, Role, Token};
use crate::tree::{Change, Paint, Widget};

/// What is free above and below the word, together.
const ROOM: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    words: Words,
    tone: Token,
}

impl Chip {
    /// `tone` is the colour of what `text` says: success, waiting, danger, paused.
    pub fn new(text: impl Into<String>, tone: Token) -> Chip {
        Chip {
            words: Words::new(text, Role::Chip, Align::Centre, Margin::Kept),
            tone,
        }
    }

    pub fn set(&mut self, text: &str, tone: Token) -> Option<Change> {
        let again = (self.tone != tone).then_some(Change::Look);
        self.tone = tone;
        self.words.set(text).or(again)
    }

    pub fn access(&self) -> Access<'_> {
        Access::shown(Kind::Text, self.words.text(), Value::None)
    }
}

impl Widget for Chip {
    fn name(&self) -> &str {
        self.words.text()
    }

    fn widths(&self, with: &Measuring<'_>) -> Widths {
        if self.words.is_empty() {
            return Widths::default();
        }
        let pad = exact(2.0 * LAYOUT.at("chip_pad_x").f() as f32, with.scale);
        let ideal = self.words.widths(with).ideal + pad;
        let least = exact(LAYOUT.at("count_min_width").f() as f32, with.scale);
        Widths {
            least: least.min(ideal),
            ideal,
        }
    }

    fn height(&self, with: &Measuring<'_>, _width: f32) -> f32 {
        if self.words.is_empty() {
            return 0.0;
        }
        let line = self.words.extent(with, f32::INFINITY).height;
        (line * with.scale - 1e-3).ceil() / with.scale + exact(ROOM, with.scale)
    }

    fn paint(&self, with: &Paint<'_, '_>, rect: Rect) {
        if self.words.is_empty() {
            return;
        }
        let theme = with.skin.theme();
        let fill = if theme.is_contrast() {
            with.ground
        } else {
            theme.tint(Token::Surface, self.tone)
        };
        with.skin.fill(with.painter, rect, Corner::Round, fill);
        // One line: a chip is a pill, and a longer word ends in an ellipsis, as in the C# window.
        let setting = Setting {
            fit: Fit::Ellipsis,
            ..self.words.setting(with.text, rect.w)
        };
        self.words
            .write(with, rect, &setting, theme.colour(self.tone));
    }
}
