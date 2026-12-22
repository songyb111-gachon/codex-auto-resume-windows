//! A number in a well with two small buttons, one more and one less (SoftFields.cs `SoftNumber`). It is as wide as its
//! place in the C# window, and its buttons are Windows' own sixteen pixels at every scale.
//!
//! What is written in it is the editor's (W1a), which stands in [`Number::room`]; until there is one, the number is
//! drawn there. The arrows, the buttons and the pointer held on them ask for another number; the wheel does not.

use car_brand::checkbox::LAYOUT;
use car_platform::ui::text::Align;
use car_platform::ui::{Outline, Piece, Point, Rect};

use super::{
    Ability, Access, Action, Control, Focus, Input, Key, Keys, Kind, Reply, Touch, Value, Where,
    exact, middle,
    touch::Hold,
    words::{Margin, Words},
};
use crate::clock::{Clock, Glide, PRESS, TRANSITION};
use crate::layout::{Flow, Measuring, Widths};
use crate::paint::{Body, RING_WIDTH};
use crate::theme::{Corner, Recipe, Role, Token, mix};
use crate::tree::{Change, Paint, Widget};

/// What is free before the number and after the buttons.
const BEFORE: f32 = 8.0;
const AFTER: f32 = 4.0;
/// How far in the edit writes, and one pixel of its own.
const INDENT: f32 = 4.0;
/// How wide the buttons are, in device pixels.
const BUTTONS: f32 = 16.0;
/// How much taller than a line the edit and its buttons are, in device pixels, and what is free round them.
const TALLER: f32 = 3.0;
const ROUND: f32 = 4.0;
/// How wide a wedge is, where there is room for it with this much beside.
const WEDGE: f32 = 7.0;
const BESIDE: f32 = 4.0;

/// Which of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    More,
    Less,
}

/// It is to be this from now on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Set(pub i64);

/// What it may be, and how far one press goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub least: i64,
    pub most: i64,
    pub step: i64,
}

impl Bounds {
    /// The number one press from `now`, kept inside.
    pub fn stepped(self, now: i64, half: Half) -> i64 {
        let to = match half {
            Half::More => now.saturating_add(self.step),
            Half::Less => now.saturating_sub(self.step),
        };
        self.kept(to)
    }

    pub fn kept(self, value: i64) -> i64 {
        value.min(self.most).max(self.least)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    name: String,
    now: i64,
    bounds: Bounds,
    words: Words,
    touch: Touch,
    /// The half the pointer was on last, whose pill comes and goes.
    half: Half,
    pill: Glide<f32>,
    /// The line inside the edge while the keyboard is in it.
    line: Glide<f32>,
}

/// Its two buttons, `line` being how tall a line of its number is.
fn buttons(rect: Rect, flow: Flow, line: f32, scale: f32) -> Rect {
    let wide = BUTTONS / scale;
    let tall = (line * scale).ceil() / scale + TALLER / scale;
    let place = Rect::new(rect.w - exact(AFTER, scale) - wide, 0.0, wide, tall);
    flow.place(place, rect.w)
        .moved(rect.x, rect.y + middle(rect.h, tall, scale))
}

impl Number {
    pub fn new(name: impl Into<String>, now: i64, bounds: Bounds) -> Number {
        let now = bounds.kept(now);
        Number {
            name: name.into(),
            now,
            bounds,
            words: Words::new(now.to_string(), Role::Body, Align::Start, Margin::None),
            touch: Touch::new(Keys::None),
            half: Half::More,
            pill: Glide::at(0.0),
            line: Glide::at(0.0),
        }
    }

    pub fn now(&self) -> i64 {
        self.now
    }

    /// Shows `now`, kept inside its bounds.
    pub fn set(&mut self, now: i64) -> Option<Change> {
        let now = self.bounds.kept(now);
        if now == self.now {
            return None;
        }
        self.now = now;
        self.words.set(&now.to_string());
        Some(Change::Look)
    }

    /// Other bounds: a ceiling an organisation sets. The number is kept inside them.
    pub fn set_bounds(&mut self, bounds: Bounds) -> Option<Change> {
        self.bounds = bounds;
        self.set(self.now)
    }

    /// Where the number is written.
    pub fn room(rect: Rect, flow: Flow, scale: f32) -> Rect {
        let before = exact(BEFORE, scale) + exact(INDENT, scale) + 1.0 / scale;
        let after = exact(AFTER, scale) + BUTTONS / scale;
        flow.place(
            Rect::new(before, 0.0, (rect.w - before - after).max(0.0), rect.h),
            rect.w,
        )
        .moved(rect.x, rect.y)
    }

    /// Which half `at` is on. The buttons are as tall as the well here for the pointer: what is above the upper wedge is
    /// still its half.
    fn half_at(at: &Where<'_>, point: Point) -> Option<Half> {
        let strip = buttons(at.rect, at.flow, 0.0, at.scale);
        let strip = Rect::new(strip.x, at.rect.y, strip.w, at.rect.h);
        strip.contains(point).then(|| {
            if point.y < strip.y + strip.h / 2.0 {
                Half::More
            } else {
                Half::Less
            }
        })
    }

    fn step(&self, half: Half) -> Option<Set> {
        let to = self.bounds.stepped(self.now, half);
        (to != self.now).then_some(Set(to))
    }
}

impl Widget for Number {
    fn name(&self) -> &str {
        &self.name
    }

    fn widths(&self, with: &Measuring<'_>) -> Widths {
        let width = exact(LAYOUT.at("number_width").f() as f32, with.scale);
        Widths {
            least: width,
            ideal: width,
        }
    }

    fn height(&self, with: &Measuring<'_>, _width: f32) -> f32 {
        let line = self.words.extent(with, f32::INFINITY).height;
        let line = (line * with.scale).ceil() / with.scale;
        let field = exact(LAYOUT.at("field_height").f() as f32, with.scale);
        field.max(line + TALLER / with.scale + exact(ROUND, with.scale))
    }

    fn paint(&self, with: &Paint<'_, '_>, rect: Rect) {
        let (painter, skin, clock) = (with.painter, with.skin, with.clock);
        let scale = painter.scale();
        let looks = self.touch.looks(clock);
        let corner = Corner::Control;
        skin.body(
            painter,
            rect,
            Body {
                corner,
                fill: skin.colour(Token::Inset),
                edge: skin.colour(Token::Line),
                depth: Some(Recipe::Inset),
            },
        );
        let line = f64::from(self.line.value(clock));
        let focus = skin.colour(Token::Focus).at(line);
        skin.edge(painter, rect, corner, focus, RING_WIDTH);

        let muted = skin.colour(Token::Muted);
        let ink = mix(muted, skin.colour(Token::Ink), looks.live);
        self.words
            .draw(with, Number::room(rect, with.flow, scale), ink);

        let one = self.words.setting(with.text, f32::INFINITY);
        let tall = with
            .setter
            .paragraph(self.words.text(), &one)
            .map_or(0.0, |line| line.extent().height);
        let strip = buttons(rect, with.flow, tall, scale);
        let upper = (strip.h * scale / 2.0).floor() / scale;
        let shown = f64::from(self.pill.value(clock));
        if shown > 0.0 && !skin.theme().is_contrast() {
            let (top, tall) = match self.half {
                Half::More => (0.0, upper),
                Half::Less => (upper, strip.h - upper),
            };
            let held = self.touch.press().hold() == Hold::Pointer;
            let fill = skin.colour(if held { Token::Raised } else { Token::Surface });
            let pill = Rect::new(strip.x, strip.y + top, strip.w, tall);
            // Half as round as a small corner.
            let round = skin.theme().radius(Corner::Small, tall) / 2.0;
            let outline = crate::paint::shape::outline(pill, round, skin.theme().smoothing());
            if let Ok(shape) = skin.drawing().geometry(&outline) {
                painter.fill_shape(&shape, fill.at(shown));
            }
        }
        let colour = mix(muted, skin.colour(Token::Inset), 0.5 * (1.0 - looks.live));
        let wide = WEDGE.min(strip.w - BESIDE).max(2.0 / scale);
        let across = strip.x + strip.w / 2.0;
        let half = strip.h / 2.0;
        for (middle, up) in [
            (strip.y + half / 2.0 + 1.0, true),
            (strip.y + half * 1.5 - 1.0, false),
        ] {
            let tip = if up { -wide / 4.0 } else { wide / 4.0 };
            let outline = Outline {
                start: Point::new(across - wide / 2.0, middle - tip),
                pieces: vec![
                    Piece::Line(Point::new(across + wide / 2.0, middle - tip)),
                    Piece::Line(Point::new(across, middle + tip)),
                ],
                closed: true,
            };
            if let Ok(wedge) = skin.drawing().geometry(&outline) {
                painter.fill_shape(&wedge, colour);
            }
        }
    }
}

impl Control for Number {
    type Event = Set;

    fn handle(&mut self, at: Where<'_>, input: Input) -> Reply<Set> {
        let ready = self.touch.is_ready();
        let held = self.touch.press().hold() == Hold::Pointer;
        let point = match input {
            Input::Move(point) | Input::Down(point) | Input::Up(point) => Some(point),
            _ => None,
        };
        let half = point.and_then(|point| Number::half_at(&at, point));
        // A press in the words is the editor's, which the pointer brings the keyboard to.
        let mut change = None;
        let mut taken = false;
        if half.is_some() || held || !matches!(input, Input::Down(_)) {
            let (felt, look) = self.touch.feel(at, input);
            (taken, change) = (felt.taken, look);
        }
        let mut event = None;
        match input {
            Input::Down(_) if ready => event = half.and_then(|half| self.step(half)),
            Input::Held if ready && held && self.pill.target() > 0.0 => {
                event = self.step(self.half)
            }
            Input::KeyDown(Key::Up) if ready => {
                (taken, event) = (true, self.step(Half::More));
            }
            Input::KeyDown(Key::Down) if ready => {
                (taken, event) = (true, self.step(Half::Less));
            }
            _ => {}
        }
        let before = (self.half, self.pill.target(), self.line.target());
        if point.is_some() || matches!(input, Input::Leave) {
            let over = half.filter(|_| ready);
            if let Some(half) = over {
                self.half = half;
            }
            let pill = if over.is_some() { 1.0 } else { 0.0 };
            self.pill.go(at.clock, pill, PRESS);
        }
        let line = if self.touch.press().focus() == Focus::Away {
            0.0
        } else {
            1.0
        };
        self.line.go(at.clock, line, TRANSITION);
        if before != (self.half, self.pill.target(), self.line.target()) {
            change = Some(Change::Look);
        }
        Reply {
            taken,
            event,
            change,
        }
    }

    fn access(&self) -> Access<'_> {
        Access {
            value: Value::Number {
                now: self.now,
                least: self.bounds.least,
                most: self.bounds.most,
            },
            ..Access::pressed(Kind::Spinner, &self.name, Action::Set, &self.touch)
        }
    }

    fn touch(&self) -> &Touch {
        &self.touch
    }

    fn hand(&self) -> bool {
        false
    }

    fn set_ability(&mut self, clock: &Clock, ability: Ability) -> Option<Change> {
        self.touch.set_ability(clock, ability)
    }
}
