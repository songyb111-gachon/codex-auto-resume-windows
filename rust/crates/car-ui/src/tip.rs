//! Dashboard.SoftTip and SoftMenu.SoftTipWindow. The host schedules the
//! supplied deadline and puts the card in a click-through combo::layer.
use crate::{
    access::{Role, Said},
    clock::{Clock, Glide, PRESS, TRANSITION},
    controls::{
        exact,
        words::{Margin, Words},
    },
    layout::{Flow, Measuring, Widths},
    theme::{Corner, Role as Face, Token},
    tree::{Paint, Widget},
};
use car_platform::ui::{Pixels, Rect, text::Align};
use std::time::Duration;

pub const DELAY: Duration = Duration::from_millis(500);
const WIDEST: f32 = 420.;
const INSET: f32 = 8.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Opened,
    Closed,
}

pub struct Tip {
    words: Words,
    deadline: Option<Duration>,
    auto_pop: Duration,
    open: bool,
    fade: Glide<f32>,
}
impl Tip {
    pub fn new(text: impl Into<String>, auto_pop: Duration) -> Self {
        Self {
            words: Words::new(text, Face::Body, Align::Start, Margin::Kept),
            deadline: None,
            auto_pop: auto_pop.max(Duration::from_secs(1)),
            open: false,
            fade: Glide::at(0.),
        }
    }
    /// Once on entry. A new owner has a new Tip. A move inside one does
    /// not extend its lifetime or reopen a tip that has timed out.
    pub fn enter(&mut self, clock: &Clock, delay: Duration) {
        if !self.words.is_empty() && self.deadline.is_none() {
            self.deadline = Some(clock.now() + delay)
        }
    }
    pub fn deadline(&self) -> Option<Duration> {
        self.deadline
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn tick(&mut self, clock: &Clock) -> Option<Event> {
        if clock.now() < self.deadline? {
            return None;
        }
        if self.open {
            return self.leave(clock);
        }
        self.fade.go(clock, 1., TRANSITION);
        self.open = true;
        self.deadline = Some(clock.now() + self.auto_pop);
        Some(Event::Opened)
    }
    /// Leave, button down, owner hidden or disposed.
    pub fn leave(&mut self, clock: &Clock) -> Option<Event> {
        self.deadline = None;
        if !self.open {
            return None;
        }
        self.open = false;
        self.fade.go(clock, 0., PRESS);
        Some(Event::Closed)
    }
    pub fn alpha(&self, clock: &Clock) -> u8 {
        (self.fade.value(clock) * 255.).round_ties_even() as u8
    }
    pub fn place(
        &self,
        m: &Measuring<'_>,
        work: Pixels,
        pointer: (i32, i32),
        flow: Flow,
    ) -> Pixels {
        let px = |v: f32| (v * m.scale).round_ties_even() as i32;
        let width = ((self.widths(m).ideal * m.scale).ceil() as i32).min(work.w);
        let height = ((self.height(m, width as f32 / m.scale) * m.scale).ceil() as i32).min(work.h);
        let x = pointer.0 - if flow == Flow::RightToLeft { width } else { 0 };
        let y = pointer.1 + px(20.);
        Pixels::new(
            x.clamp(work.x, work.x + work.w - width),
            y.clamp(work.y, work.y + work.h - height),
            width,
            height,
        )
    }
}
impl Widget for Tip {
    fn name(&self) -> &str {
        self.words.text()
    }
    fn said(&self) -> Said<'_> {
        Said::new(Role::Tip, self.name())
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        let pad = 2. * exact(INSET, m.scale);
        let widths = self.words.widths(m);
        let ideal = widths.ideal.min(exact(WIDEST, m.scale)) + pad;
        Widths {
            least: (widths.least + pad).min(ideal),
            ideal,
        }
    }
    fn height(&self, m: &Measuring<'_>, width: f32) -> f32 {
        let pad = 2. * exact(INSET, m.scale);
        self.words.extent(m, (width - pad).max(1. / m.scale)).height + pad
    }
    fn paint(&self, w: &Paint<'_, '_>, rect: Rect) {
        let s = w.painter.scale();
        if w.skin.theme().is_contrast() {
            w.skin.fill(
                w.painter,
                rect,
                Corner::Square,
                w.skin.colour(Token::Raised),
            );
            w.skin.edge(
                w.painter,
                rect,
                Corner::Square,
                w.skin.colour(Token::Line),
                1. / s,
            );
        } else {
            w.skin.card(w.painter, rect)
        }
        self.words
            .draw_down(w, rect.grown(-exact(INSET, s)), w.skin.colour(Token::Ink));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Motion;
    #[test]
    fn leaving_cancels_the_deadline_and_expiry_happens_once() {
        // SoftChrome.cs:428, Dashboard.cs:1279-1281,1314. SoftMenu.cs:1030,1120.
        let clock = Clock::new(Motion::All);
        let mut t = Tip::new("Words", Duration::ZERO);
        t.enter(&clock, DELAY);
        clock.tick(Duration::from_millis(499));
        assert_eq!(t.tick(&clock), None);
        t.leave(&clock);
        clock.tick(DELAY);
        assert_eq!(t.tick(&clock), None);
        t.enter(&clock, DELAY);
        clock.tick(DELAY * 2);
        assert_eq!(t.tick(&clock), Some(Event::Opened));
        assert_eq!(t.deadline(), Some(Duration::from_secs(2)));
        clock.tick(DELAY * 4);
        assert_eq!(t.alpha(&clock), 255);
        assert_eq!(t.tick(&clock), Some(Event::Closed));
        assert_eq!(t.leave(&clock), None);
        clock.tick(DELAY * 4 + PRESS);
        assert_eq!(t.alpha(&clock), 0);
    }
}
