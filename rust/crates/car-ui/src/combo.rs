//! SoftCombo and SoftDropList. Keep focus on the field. The window of the
//! choices is layered and never activates. Its coordinates below are card-local.
use crate::{
    access::{self, Said},
    clock::{Clock, Glide, PRESS, TRANSITION},
    controls::{
        Ability, Access, Action, Control, Input, Key, Keys, Kind, Reply, Touch, Where, curve,
        exact,
        words::{Margin, Words},
    },
    layout::{Flow, Measuring, Widths},
    paint::Body,
    scroll::{Extents, GUTTER, Scroller, TRACK_MARGIN, TRACK_WIDTH, Wheel},
    theme::{Corner, Recipe, Role, Token, mix},
    tree::{Change, Paint, Widget},
};
use car_brand::checkbox::LAYOUT;
use car_platform::ui::{Outline, Piece, Pixels, Point, Rect, screen::Screens, text::Align};
use std::{cell::RefCell, time::Duration};

// Brand.cs:63-64.
pub(crate) const GAP: f32 = 4.;
pub(crate) const PAD: f32 = 8.;
fn size(key: &str) -> f32 {
    LAYOUT.at(key).f() as f32
}
fn pad(i: usize) -> f32 {
    LAYOUT.at("select_pad").list()[i].f() as f32
}

pub use crate::list::layer::{Layer, layer};
#[derive(Clone, Copy, Debug)]
pub struct DropList {
    pub card: Pixels,
    pub scale: f32,
    pub above: bool,
    pub rows: usize,
    pub pitch: i32,
    pub pill: i32,
    pub column: Rect,
    pub track: Rect,
}
impl DropList {
    /// Measured line height and widest entry include GDI text margins, in DIPs.
    pub fn place(
        screens: &Screens,
        field: Pixels,
        flow: Flow,
        count: usize,
        limit: usize,
        line: f32,
        widest: f32,
    ) -> Option<Self> {
        let monitor = screens.of(field)?;
        let area = monitor.work;
        let s = monitor.dpi.scale();
        let px = |d: f32| monitor.dpi.pixels(d);
        let (p, g) = (px(PAD), px(GAP));
        let pill = px(line) + 2 * p;
        let pitch = (pill + g).max(1);
        let below = area.y + area.h - field.y - field.h - g;
        let over = field.y - g - area.y;
        let mut rows = count.min(limit).max(1) as i32;
        let above = rows * pitch - g + 2 * p > below && over > below;
        let room = if above { over } else { below };
        rows = rows.min(((room - 2 * p + g) / pitch).max(1));
        let h = (2 * p + rows * pitch - g).min(area.h);
        let scroll = (rows as usize) < count;
        let words = px(widest) + 2 * px(pad(3)) + if scroll { px(GUTTER) } else { 0 };
        let w = (field.w.max(words) + 2 * p).min(area.w);
        let x = if flow == Flow::LeftToRight {
            field.x - p
        } else {
            field.x + field.w + p - w
        };
        let y = if above {
            field.y - g - h
        } else {
            field.y + field.h + g
        };
        let card = Pixels::new(
            x.clamp(area.x, area.x + area.w - w),
            y.clamp(area.y, area.y + area.h - h),
            w,
            h,
        );
        let at = |x, width: i32| {
            flow.place(
                Rect::new(
                    x as f32 / s,
                    p as f32 / s,
                    width.max(0) as f32 / s,
                    (h - 2 * p).max(0) as f32 / s,
                ),
                w as f32 / s,
            )
        };
        let track_x = w - s.floor() as i32 - px(TRACK_MARGIN) - px(TRACK_WIDTH);
        let column = at(p, if scroll { track_x - g - p } else { w - 2 * p });
        let track = if scroll {
            at(track_x, px(TRACK_WIDTH))
        } else {
            Rect::default()
        };
        Some(Self {
            card,
            scale: s,
            above,
            rows: rows as usize,
            pitch,
            pill,
            column,
            track,
        })
    }
    pub fn item(self, i: usize, offset: i32) -> Rect {
        Rect {
            y: self.column.y + (i as i32 * self.pitch - offset) as f32 / self.scale,
            h: self.pill as f32 / self.scale,
            ..self.column
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Opened,
    Closed,
    Changed(usize),
}
#[derive(Clone, Copy, Debug)]
pub enum Command {
    F4,
    AltArrow,
    Page(bool),
    Tab,
    Letter(char),
    Outside,
}
pub struct Combo {
    name: String,
    items: Vec<String>,
    selected: Option<usize>,
    highlight: usize,
    keyboard: bool,
    hover: Option<usize>,
    open: bool,
    touch: Touch,
    alpha: Glide<f32>,
    turn: Glide<f32>,
    typed: String,
    last: Duration,
    drop: Option<DropList>,
    bar: RefCell<Scroller>,
    pointer: Option<Point>,
}
impl Combo {
    pub fn new(name: impl Into<String>, items: Vec<String>, selected: Option<usize>) -> Self {
        Self {
            name: name.into(),
            selected: selected.filter(|&i| i < items.len()),
            items,
            highlight: 0,
            keyboard: false,
            hover: None,
            open: false,
            touch: Touch::new(Keys::None),
            alpha: Glide::at(0.),
            turn: Glide::at(0.),
            typed: String::new(),
            last: Duration::ZERO,
            drop: None,
            bar: RefCell::default(),
            pointer: None,
        }
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn items(&self) -> &[String] {
        &self.items
    }
    pub fn value(&self) -> &str {
        self.selected.map_or("", |i| &self.items[i])
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn highlight(&self) -> usize {
        self.highlight
    }
    pub fn perform(
        &mut self,
        clock: &Clock,
        act: access::Act,
        item: Option<usize>,
    ) -> Option<Event> {
        use access::Act;
        match (act, item) {
            (Act::Open, None) => self.expand(clock, true),
            (Act::Close, None) => self.close(clock, false),
            (Act::ScrollTo(f), None) if self.open => {
                let b = self.bar.get_mut();
                b.jump((f.clamp(0., 1.) * f64::from(b.extents().range())).round() as i32);
                None
            }
            (Act::ScrollBy(step), None) if self.open => {
                use access::Step::*;
                let wheel = if matches!(step, LineOn | LineBack) {
                    Wheel::Lines(1)
                } else {
                    Wheel::Page
                };
                self.wheel(
                    if matches!(step, LineOn | PageOn) {
                        -120
                    } else {
                        120
                    },
                    wheel,
                );
                None
            }
            (Act::Choose | Act::Press, Some(i)) if self.open && i < self.items.len() => {
                self.go(i);
                self.close(clock, true)
            }
            (Act::Focus, Some(i)) if self.open && i < self.items.len() => self.go(i),
            (Act::Show, Some(i)) if self.open && i < self.items.len() => {
                self.reveal_item(i);
                None
            }
            _ => None,
        }
    }
    pub fn offset(&self, clock: &Clock) -> i32 {
        self.bar.borrow().offset(clock)
    }
    pub fn position(&self) -> Option<DropList> {
        self.drop
    }
    /// Call on open and on each new monitor, scale, font or work area.
    pub fn arrange(&mut self, d: DropList) {
        self.drop = Some(d);
        self.bar.get_mut().set_extents(
            Extents {
                viewport: (d.column.h * d.scale).round() as i32,
                extent: (self.items.len() as i32 * d.pitch - (d.pitch - d.pill)).max(0),
            },
            d.scale,
        );
        self.reveal()
    }
    fn reveal(&mut self) {
        self.reveal_item(self.highlight)
    }
    fn reveal_item(&mut self, index: usize) {
        if let Some(d) = self.drop {
            let b = self.bar.get_mut();
            let y = index as i32 * d.pitch;
            b.jump(b.extents().reveal(b.target(), y, y + d.pill, 0))
        }
    }
    pub fn expand(&mut self, clock: &Clock, keyboard: bool) -> Option<Event> {
        if self.open || !self.touch.is_ready() || self.items.is_empty() {
            return None;
        }
        self.open = true;
        self.hover = None;
        self.keyboard = keyboard;
        self.typed.clear();
        self.highlight = self.selected.unwrap_or(0);
        self.bar = RefCell::default();
        self.drop = None;
        self.turn.go(clock, 1., TRANSITION);
        self.alpha.jump(0.);
        self.alpha.go(clock, 1., TRANSITION);
        Some(Event::Opened)
    }
    pub fn close(&mut self, clock: &Clock, pick: bool) -> Option<Event> {
        if !self.open {
            return None;
        }
        self.open = false;
        self.turn.go(clock, 0., TRANSITION);
        self.alpha.go(clock, 0., PRESS);
        self.bar.get_mut().release(false);
        if pick && self.selected != Some(self.highlight) {
            self.selected = Some(self.highlight);
            return Some(Event::Changed(self.highlight));
        }
        Some(Event::Closed)
    }
    /// Strength and downward displacement in device pixels for Window::lay.
    pub fn frame(&self, clock: &Clock) -> (u8, i32) {
        let a = self.alpha.value(clock);
        let s = self.drop.map_or(1., |d| d.scale);
        (
            (255. * a).round_ties_even() as u8,
            if self.open {
                ((GAP * s).round_ties_even() * (1. - a)).round_ties_even() as i32
            } else {
                0
            },
        )
    }
    fn go(&mut self, i: usize) -> Option<Event> {
        if !self.touch.is_ready() || self.items.is_empty() {
            return None;
        }
        let i = i.min(self.items.len() - 1);
        if !self.open {
            if Some(i) == self.selected {
                return None;
            }
            self.selected = Some(i);
            return Some(Event::Changed(i));
        }
        self.keyboard = true;
        self.highlight = i;
        self.reveal();
        None
    }
    fn typing(&self, clock: &Clock) -> bool {
        !self.typed.is_empty() && clock.now().saturating_sub(self.last) < Duration::from_secs(1)
    }
    pub fn command(&mut self, clock: &Clock, command: Command) -> Option<Event> {
        match command {
            Command::F4 | Command::AltArrow if !self.open => self.expand(clock, true),
            Command::Outside => self.close(clock, false),
            Command::Page(forward) => {
                let n = self.drop.map_or(1, |d| d.rows.saturating_sub(1).max(1));
                let i = if self.open {
                    self.highlight
                } else {
                    self.selected.unwrap_or(0)
                };
                self.go(if forward { i + n } else { i.saturating_sub(n) })
            }
            Command::Letter(c) => {
                if c.is_control() || self.items.is_empty() {
                    return None;
                }
                if !self.typing(clock) {
                    self.typed.clear()
                }
                self.last = clock.now();
                self.typed.extend(c.to_lowercase());
                let start = if self.open {
                    Some(self.highlight)
                } else {
                    self.selected
                };
                let first = self.typed.chars().next()?;
                let i = if self.typed.chars().all(|c| c == first) {
                    crate::list::first_letter(self.items.iter().map(String::as_str), start, first)?
                } else {
                    (0..self.items.len())
                        .map(|i| (i + start.unwrap_or(0)) % self.items.len())
                        .find(|&i| self.items[i].to_lowercase().starts_with(&self.typed))?
                };
                self.go(i)
            }
            _ => self.close(clock, true),
        }
    }
    /// Closed fields pass the wheel to the page. An open list keeps it even at the end.
    pub fn wheel(&mut self, delta: i32, wheel: Wheel) -> bool {
        if !self.open {
            return false;
        }
        if let Some(d) = self.drop {
            let b = self.bar.get_mut();
            b.jump(b.target() + b.extents().wheel(delta, wheel, d.pitch))
        }
        true
    }
    pub fn pointer(&mut self, clock: &Clock, flow: Flow, input: Input) -> Option<Event> {
        if !self.open {
            return None;
        }
        let d = self.drop?;
        if let Input::Down(p) | Input::Move(p) | Input::Up(p) = input {
            self.pointer = Some(p)
        }
        let bar = self.bar.get_mut();
        let before = bar.target();
        if bar.input(clock, d.track, false, flow, self.pointer, input) {
            // SoftCombo.cs:1659-1661,1840-1857. Its groove pages once,
            // by the pitch of the entries, and only dragging lights the edge.
            use crate::scroll::Hold;
            self.hover = None;
            match bar.hold() {
                Hold::Groove { back } => {
                    let step = bar.extents().page(d.pitch);
                    bar.jump(before + if back { -step } else { step });
                    bar.release(false);
                }
                Hold::Over => bar.release(false),
                _ => {}
            }
            return None;
        }
        if matches!(input, Input::Leave) {
            self.hover = None
        }
        if let Input::Move(p) | Input::Up(p) = input {
            let i = d
                .column
                .contains(p)
                .then(|| {
                    (((p.y - d.column.y) * d.scale).floor() as i32 + self.offset(clock)) / d.pitch
                })
                .map(|i| i as usize)
                .filter(|&i| i < self.items.len());
            self.keyboard = false;
            self.hover = i;
            self.highlight = i?;
            if matches!(input, Input::Up(_)) {
                return self.close(clock, true);
            }
        }
        None
    }
    /// Paint the card in card-local DIPs, leaving space round it for Skin's shadow.
    pub fn paint_list(&self, w: &Paint<'_, '_>) {
        let Some(d) = self.drop else { return };
        let s = d.scale;
        let r = Rect::new(0., 0., d.card.w as f32 / s, d.card.h as f32 / s);
        w.skin.card(w.painter, r);
        let hc = w.skin.theme().is_contrast();
        let offset = self.offset(w.clock);
        let first = (offset / d.pitch) as usize;
        w.painter
            .clipped(Rect::new(0., d.column.y, r.w, d.column.h), |p| {
                for i in first..(first + d.rows + 1).min(self.items.len()) {
                    let item = d.item(i, offset);
                    let mut ink = Token::Ink;
                    let body = |fill, edge, depth| {
                        w.skin.body(
                            p,
                            item,
                            Body {
                                corner: Corner::Small,
                                fill: w.skin.colour(fill),
                                edge: w.skin.colour(edge),
                                depth,
                            },
                        )
                    };
                    if self.selected == Some(i) {
                        if hc {
                            body(Token::Accent, Token::Accent, None);
                            ink = Token::OnAccent
                        } else {
                            body(Token::Inset, Token::Line, Some(Recipe::Inset));
                            ink = Token::Accent
                        }
                    } else if self.hover == Some(i) && !self.keyboard {
                        if hc {
                            w.skin.edge(
                                p,
                                item,
                                Corner::Small,
                                w.skin.colour(Token::Accent),
                                s.floor() / s,
                            )
                        } else {
                            body(Token::Raised, Token::Line, Some(Recipe::Control))
                        }
                    }
                    let x = exact(pad(3), s);
                    line(
                        w,
                        &self.items[i],
                        Rect::new(item.x + x, item.y, (item.w - 2. * x).max(0.), item.h),
                        ink,
                    );
                }
            });
        if self.keyboard {
            w.skin
                .ring(w.painter, d.item(self.highlight, offset), Corner::Small)
        }
        self.bar.borrow_mut().draw(
            w,
            w.painter.pixels(d.track),
            w.skin.colour(Token::Card),
            false,
        )
    }
}
fn line(w: &Paint<'_, '_>, text: &str, r: Rect, ink: Token) {
    Words::new(text, Role::Body, Align::Start, Margin::Kept).draw_line(
        w,
        r,
        Role::Body,
        w.skin.colour(ink),
    )
}
impl Widget for Combo {
    fn name(&self) -> &str {
        &self.name
    }
    fn said(&self) -> Said<'_> {
        let mut a = Said::new(access::Role::Combo, &self.name);
        a.focus = access::Focus::Can;
        if !self.touch.is_ready() {
            a.ready = access::Ready::No
        }
        a.opened = Some(if self.open {
            access::Opened::Open
        } else {
            access::Opened::Closed
        });
        a.value = access::Value::Text(self.value().into(), access::Edit::ReadOnly);
        a
    }
    fn height(&self, m: &Measuring<'_>, _: f32) -> f32 {
        exact(size("field_height"), m.scale)
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        let least = exact(pad(3), m.scale) + exact(pad(1), m.scale);
        let ideal = self
            .items
            .iter()
            .map(|t| {
                Words::new(t, Role::Body, Align::Start, Margin::Kept)
                    .widths(m)
                    .ideal
                    + least
            })
            .fold(least, f32::max);
        Widths { least, ideal }
    }
    fn paint(&self, w: &Paint<'_, '_>, r: Rect) {
        let s = w.painter.scale();
        let t = w.skin.theme();
        let c = |token| t.colour(token);
        let looks = self.touch.looks(w.clock);
        let turn = self.turn.value(w.clock);
        let edge = if t.is_contrast() {
            c(Token::Line)
        } else {
            mix(
                c(Token::Line),
                c(Token::Muted),
                (0.35 * looks.hot + (0.6 - 0.35 * looks.hot) * f64::from(turn)) * looks.live,
            )
        };
        w.skin.body(
            w.painter,
            r,
            Body {
                corner: Corner::Control,
                fill: c(Token::Inset),
                edge,
                depth: Some(Recipe::Inset),
            },
        );
        if self.touch.ringed() {
            w.skin.edge(
                w.painter,
                r,
                Corner::Control,
                c(Token::Focus),
                size("focus_width"),
            )
        }
        let a = exact(pad(3), s);
        let text = w
            .flow
            .place(
                Rect::new(a, 0., (r.w - a - exact(pad(1), s)).max(0.), r.h),
                r.w,
            )
            .moved(r.x, r.y);
        line(
            w,
            self.value(),
            text,
            if self.touch.looks_ready(w.clock) {
                Token::Ink
            } else {
                Token::Muted
            },
        );
        let half = size("chevron_width") / 2.;
        let h = size("chevron_height") / 2.;
        let end = s.floor() / s + size("chevron_right") + half;
        let cx = r.x
            + if w.flow == Flow::LeftToRight {
                r.w - end
            } else {
                end
            };
        let (sin, cos) = (std::f32::consts::PI * turn).sin_cos();
        let point = |x, y| Point::new(cx + x * cos - y * sin, r.y + r.h * 0.55 + x * sin + y * cos);
        let tri = Outline {
            start: point(-half, -h),
            pieces: vec![Piece::Line(point(half, -h)), Piece::Line(point(0., h))],
            closed: true,
        };
        if let Some(shape) = curve(w, &tri) {
            w.painter.fill_shape(
                &shape,
                if t.is_contrast() {
                    c(Token::Muted)
                } else {
                    mix(c(Token::Muted), c(Token::Inset), 0.5 * (1. - looks.live))
                },
            )
        }
    }
}
impl Control for Combo {
    type Event = Event;
    fn access(&self) -> Access<'_> {
        Access {
            value: crate::controls::Value::Text(self.value()),
            ..Access::pressed(Kind::Text, &self.name, Action::Choose, &self.touch)
        }
    }
    fn touch(&self) -> &Touch {
        &self.touch
    }
    fn set_ability(&mut self, clock: &Clock, a: Ability) -> Option<Change> {
        if a != Ability::Ready {
            self.close(clock, false);
        }
        self.touch.set_ability(clock, a)
    }
    fn handle(&mut self, at: Where<'_>, input: Input) -> Reply<Event> {
        let (felt, change) = self.touch.feel(at, input);
        let clock = at.clock;
        let i = if self.open {
            Some(self.highlight)
        } else {
            self.selected
        };
        let event = match input {
            Input::Down(_) if felt.taken => {
                if self.open {
                    self.close(clock, false)
                } else {
                    self.expand(clock, false)
                }
            }
            Input::Blur | Input::KeyDown(Key::Escape) if self.open => self.close(clock, false),
            Input::KeyDown(Key::Enter) if self.open => self.close(clock, true),
            Input::KeyDown(Key::Space) if self.open && self.typing(clock) => {
                self.command(clock, Command::Letter(' '))
            }
            Input::KeyDown(Key::Space) => self.command(clock, Command::F4),
            Input::KeyDown(Key::Home) => self.go(0),
            Input::KeyDown(Key::End) => self.go(self.items.len().saturating_sub(1)),
            Input::KeyDown(Key::Down) => self.go(i.map_or(0, |i| i + 1)),
            Input::KeyDown(Key::Up) => self.go(i.unwrap_or(0).saturating_sub(1)),
            Input::KeyDown(k @ (Key::Left | Key::Right)) => {
                if self.open {
                    None
                } else if (k == Key::Right) == (at.flow == Flow::LeftToRight) {
                    self.go(i.map_or(0, |i| i + 1))
                } else {
                    self.go(i.unwrap_or(0).saturating_sub(1))
                }
            }
            _ => {
                return Reply {
                    taken: felt.taken,
                    event: None,
                    change,
                };
            }
        };
        Reply {
            taken: true,
            event,
            change: Some(Change::Look),
        }
    }
}
