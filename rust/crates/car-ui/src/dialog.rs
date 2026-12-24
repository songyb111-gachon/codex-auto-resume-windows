//! SoftDialog. One tree per question, one pump for the owner and every dialog.
//! The caller supplies all words, including window-menu names.
use std::{cell::RefCell, collections::VecDeque, rc::Rc, time::Duration};

use crate::{
    access::{self, Role as Aria, Said},
    chrome::{self, CaptionButton, Spoken},
    clock::{Clock, Motion, TRANSITION},
    controls::{
        self, By, Input,
        button::{Button, Weight},
        progress::Progress,
        words::{Margin, Words},
    },
    edit::{Editor, Field, Kind as EditKind, TextField},
    layout::{Edges, Flow, Kind, Measuring, Place, Style},
    paint::Skin,
    theme::{Appearance, Role, Theme, Token},
    tree::{Change, Label, NodeId, Paint, Room, Tree, Widget},
};
use car_platform::ui::{
    Colour, Drawn, Pixels, Rect,
    edge::rim::Corners,
    frame::{Button as Command, Caption, Corner, Placed, Sizes, Stance, buttons},
    text::{Align, Fit, Setting, Typesetter},
    window::{
        Key, Kind as WindowKind, Plan, Receiver, Window,
        modal::{Modal, Veil},
    },
};

/// FadeStep counts at most two 15 ms timer intervals per paint, with
/// the first complete frame at zero. A job can sample alpha directly.
#[derive(Default)]
pub struct Fade {
    last: Option<Duration>,
    elapsed: Duration,
}
impl Fade {
    pub fn step(&mut self, clock: &Clock) -> u8 {
        let now = clock.now();
        if clock.motion() == Motion::Nothing {
            self.elapsed = TRANSITION;
        }
        if let Some(last) = self.last.replace(now) {
            self.elapsed += now.saturating_sub(last).min(Duration::from_millis(30));
        }
        Self::alpha(self.elapsed)
    }
    pub fn alpha(elapsed: Duration) -> u8 {
        if elapsed >= TRANSITION {
            return 255;
        }
        (255. * car_brand::motion::ease(elapsed.as_secs_f64() / TRANSITION.as_secs_f64()))
            .round_ties_even() as u8
    }
    pub fn moving(&self) -> bool {
        self.elapsed < TRANSITION
    }
}
/// ARGB for Stage::veil. High Contrast never dims the owner.
pub fn veil(theme: &Theme, alpha: u8) -> Option<[u8; 4]> {
    let (strength, ink) = match theme.appearance() {
        Appearance::Contrast(_) => return None,
        Appearance::Dark => (0.32_f64, Token::ShadowDark),
        Appearance::Light => (0.20, Token::Ink),
    };
    let full = (strength * 255.).round_ties_even();
    let c = theme.colour(ink);
    Some([
        (full * f64::from(alpha) / 255.).round_ties_even() as u8,
        c.r,
        c.g,
        c.b,
    ])
}
pub fn cover<R: Receiver + 'static>(
    owner: &Window,
    receiver: &Rc<RefCell<R>>,
    theme: &Theme,
) -> Drawn<Option<Veil>> {
    let Some(ink) = veil(theme, 255) else {
        return Ok(None);
    };
    if owner.stance() == Stance::Minimised {
        return Ok(None);
    }
    let at = owner.visible_frame();
    let corner = if owner.stance() == Stance::Maximised {
        Corner::Square
    } else {
        owner.corner()
    };
    Veil::new(owner, receiver, at, |bytes| {
        shade(bytes, (at.w, at.h), owner.dpi().scale(), theme, corner, ink)
    })
    .map(Some)
}
pub(crate) fn shade(
    bytes: &mut [u8],
    (w, h): (i32, i32),
    scale: f32,
    theme: &Theme,
    corner: Corner,
    [a, r, g, b]: [u8; 4],
) {
    let rim = (corner == Corner::Squircle)
        .then(|| Corners::default().rim(&chrome::framed(theme).look, (w, h), scale));
    let circle = (corner == Corner::Round)
        .then(|| crate::paint::shape::Mask::new(w as usize, h as usize, 8. * f64::from(scale), 0.));
    let pixel = |alpha: u8| {
        let at = |part: u8| (u16::from(part) * u16::from(alpha) / 255) as u8;
        [at(b), at(g), at(r), alpha]
    };
    bytes.as_chunks_mut::<4>().0.fill(pixel(a));
    let span = rim.as_ref().map_or_else(
        || {
            if circle.is_some() {
                (8. * scale).ceil() as i32
            } else {
                0
            }
        },
        |r| r.span(),
    );
    for y in 0..span.min(h) {
        for x in 0..span.min(w) {
            let coverage = if let Some(edge) = &rim {
                edge.outer(x, y)
            } else if let Some(mask) = &circle {
                mask.coverage(x as isize, y as isize)
            } else {
                1.
            };
            let level = (255. * coverage).round_ties_even();
            let p = pixel((level * f64::from(a) / 255.).round_ties_even() as u8);
            for row in [y, h - 1 - y] {
                for col in [x, w - 1 - x] {
                    let start = (row * w + col) as usize * 4;
                    bytes[start..start + 4].copy_from_slice(&p);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);
/// A request while busy waits its turn. A completion always names its own
/// ticket, even after its window went away. T may own a Modal and its tree.
pub struct Queue<T> {
    next: u64,
    items: VecDeque<(Ticket, T)>,
    back: Option<NodeId>,
    minimised: bool,
    closed: bool,
}
impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            next: 0,
            items: VecDeque::new(),
            back: None,
            minimised: false,
            closed: false,
        }
    }
}
impl<T> Queue<T> {
    pub fn ask(&mut self, request: T, focus: Option<NodeId>) -> Option<Ticket> {
        if self.closed {
            return None;
        }
        if self.items.is_empty() && self.back.is_none() {
            self.back = focus;
        }
        self.next = self.next.checked_add(1)?;
        let id = Ticket(self.next);
        self.items.push_back((id, request));
        Some(id)
    }
    pub fn front(&mut self) -> Option<(Ticket, &mut T)> {
        let (ticket, item) = self.items.front_mut()?;
        Some((*ticket, item))
    }
    pub fn minimise(&mut self, yes: bool) {
        self.minimised = yes;
    }
    pub fn visible(&self) -> bool {
        !self.minimised && !self.items.is_empty()
    }
    pub fn finish(&mut self, id: Ticket) -> bool {
        let Some(i) = self.items.iter().position(|(t, _)| *t == id) else {
            return false;
        };
        self.items.remove(i);
        true
    }
    pub fn restore(&mut self, owner: &Tree) -> Option<NodeId> {
        if self.minimised || !self.items.is_empty() {
            return None;
        }
        self.back.take().filter(|id| owner.holds(*id))
    }
    pub fn owner_closed(&mut self) {
        self.closed = true;
        self.items.clear();
        self.back = None;
    }
}

#[derive(Clone, Copy)]
pub enum Answer<'a> {
    Notice,
    /// A page builds its own rows in body. Size excludes the title (SoftDialog.BuildTitle).
    Page {
        width: f32,
        height: f32,
        maximise: Option<&'a str>,
    },
    Question {
        accept: &'a str,
        cancel: &'a str,
        /// DashboardActions.cs 182-207. Plain gives the accent to dismissal.
        weight: Weight,
        start_on_cancel: bool,
    },
    Wait,
}
pub struct Prompt<'a> {
    pub title: &'a str,
    pub close: &'a str,
    pub body: &'a str,
    pub answer: Answer<'a>,
}
struct Root(String);
impl Widget for Root {
    fn name(&self) -> &str {
        &self.0
    }
    fn said(&self) -> Said<'_> {
        Said::new(Aria::Dialog, &self.0)
    }
    fn ground(&self, skin: &Skin) -> Option<Colour> {
        Some(skin.colour(Token::Canvas))
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        p.painter.fill(r, p.skin.colour(Token::Canvas));
    }
}
struct Card;
impl Widget for Card {
    fn ground(&self, s: &Skin) -> Option<Colour> {
        Some(s.colour(Token::Card))
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        p.skin.card(p.painter, r);
    }
}
struct Title(Words);
impl Widget for Title {
    fn name(&self) -> &str {
        self.0.text()
    }
    fn ink(&self, s: &Skin) -> Option<Colour> {
        Some(s.colour(Token::Ink))
    }
    fn height(&self, m: &Measuring<'_>, _: f32) -> f32 {
        self.0.line(m, Role::Heading).height
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        self.0
            .draw_line(p, r, Role::Heading, p.skin.colour(Token::Ink));
    }
}
fn column() -> Style {
    Style::of(Kind::Column {
        gap: 0.,
        place: Place::Fill,
    })
}
fn row() -> Style {
    Style::of(Kind::Row {
        gap: 0.,
        place: Place::Centre,
    })
}
fn add(tree: &mut Tree, parent: NodeId, style: Style, widget: impl Widget) -> NodeId {
    tree.add(parent, style, Some(Box::new(widget)))
        .expect("live dialog parent")
}

pub struct Dialog {
    pub tree: Tree,
    pub strip: NodeId,
    pub title: NodeId,
    pub close: NodeId,
    pub maximise: Option<NodeId>,
    pub card: NodeId,
    pub body: NodeId,
    pub accept: Option<NodeId>,
    pub cancel: Option<NodeId>,
    pub default: Option<NodeId>,
    pub focus: Option<NodeId>,
    pub progress: Option<NodeId>,
    pub room: Room,
    keys: Vec<(char, NodeId)>,
}

impl Dialog {
    /// DirectWrite's first ink, in place of the GDI bitmap scan. Use the
    /// same reading direction and scale as the layout pass.
    pub fn build(
        prompt: Prompt<'_>,
        setter: &Typesetter,
        m: Measuring<'_>,
        flow: Flow,
        theme: &Theme,
    ) -> Drawn<Self> {
        let scale = m.scale;
        setter.set_scale(scale);
        m.measure.set_scale(scale);
        let exact = |v| controls::exact(v, scale);
        let px = |v: f32| (v * scale).round_ties_even() as i32;
        let dips = |n: i32| n as f32 / scale;
        let label = Label::new(prompt.body, Role::Body, Token::Ink);
        let inner = label.widths(&m).ideal.clamp(300., 420.);
        let (width, extra, max_word) = match prompt.answer {
            Answer::Page {
                width,
                height,
                maximise,
            } => (px(width), px(height), maximise),
            _ => (
                (inner * scale - 0.0001).ceil() as i32 + 2 * px(16.) + px(24.),
                0,
                None,
            ),
        };
        let tall = label.height(&m, dips(width - 2 * px(16.) - 2 * px(12.)));
        let mut tree = Tree::new(column(), Some(Box::new(Root(prompt.title.into()))));
        let root = tree.root();
        let heading = Role::Heading.style(m.text);
        let line = m
            .measure
            .font_height(heading)
            .max(m.measure.extent("Ag", &Setting::line(heading)).height);
        let strip = tree
            .add(root, column().pad(Edges::of(exact(8.), 0.)), None)
            .unwrap();
        let words = Words::new(prompt.title, Role::Heading, Align::Start, Margin::Kept);
        let (before, after) = words.margins(words.line(&m, Role::Heading).height, scale);
        let from = px(16.) + px(6.);
        let end = px(16.) + px(buttons::INSET.1) + px(buttons::WIDTH) + px(8.);
        let gap = px(buttons::GAP);
        let more = if max_word.is_some() {
            px(buttons::WIDTH) + gap
        } else {
            0
        };
        let room = (dips(width - from - end - more) - before - after).max(0.);
        let ink = setter
            .paragraph(
                prompt.title,
                &Setting {
                    style: heading,
                    room,
                    fit: Fit::Ellipsis,
                    align: Align::Start,
                },
            )?
            .ink()?;
        let bearing = if flow == Flow::RightToLeft {
            room - ink.end_x() + after
        } else {
            ink.x + before
        };
        // SoftChrome.cs 1737, CrossInk. Round the origin before adding the round cap.
        let unit = car_brand::scale::LAYOUT.at("caption_glyph").f() as f32 * scale;
        let stroke = (car_brand::scale::CAPTION_STROKE.f() as f32 * scale).max(1.);
        let bw = px(buttons::WIDTH);
        let cross = ((bw as f32 - unit) / 2.).round_ties_even() + 9. * scale + stroke / 2.;
        let inset = (from + px(bearing) - bw + cross.ceil() as i32).clamp(0, end - bw - px(8.));
        let band = row()
            .pad(Edges {
                start: dips(from),
                end: dips(inset),
                ..Edges::default()
            })
            .least(0., line.max(exact(buttons::HEIGHT)));
        let band = tree.add(strip, band, None).unwrap();
        let title = add(
            &mut tree,
            band,
            Style::default().grow(1).place(Place::Fill),
            Title(words),
        );
        tree.add(
            band,
            Style::default().least(dips(end - bw - inset), 0.),
            None,
        );
        let button = |cmd, name| CaptionButton::new(cmd, name, theme);
        let leaf = Style::default();
        let maximise = max_word.map(|word| {
            let id = add(&mut tree, band, leaf, button(Command::Maximise, word));
            tree.add(band, leaf.least(dips(gap), 0.), None);
            id
        });
        let close = add(&mut tree, band, leaf, button(Command::Close, prompt.close));
        let pad = Edges {
            bottom: exact(17.),
            ..Edges::all(exact(16.))
        };
        let ground = tree
            .add(root, column().pad(pad).least(0., dips(extra)).grow(1), None)
            .unwrap();
        let card = add(
            &mut tree,
            ground,
            column().pad(Edges::all(exact(12.))).grow(1),
            Card,
        );
        let body = if matches!(prompt.answer, Answer::Page { .. }) {
            tree.add(card, column().grow(1), None).unwrap()
        } else if tall > exact(240.) {
            let mut field = Field::new(EditKind::Log, prompt.title);
            field.limit = prompt.body.len().max(field.limit);
            let mut editor = Editor::new(field);
            editor.load(prompt.body);
            add(
                &mut tree,
                card,
                Style::default().least(0., exact(240.)).grow(1),
                editor,
            )
        } else {
            add(&mut tree, card, Style::default().grow(1), label)
        };
        let (mut accept, mut cancel, mut default, mut progress) = (None, None, None, None);
        let mut keys = vec![];
        let above = |gap| Edges {
            top: exact(gap),
            ..Edges::default()
        };
        match prompt.answer {
            Answer::Question {
                accept: yes,
                cancel: no,
                weight,
                start_on_cancel,
            } => {
                let (no, no_key) = car_platform::ui::window::modal::button_word(no);
                let (yes, yes_key) = car_platform::ui::window::modal::button_word(yes);
                let careful = weight != Weight::Primary;
                let safe = if careful {
                    Weight::Primary
                } else {
                    Weight::Plain
                };
                let dismiss = Button::new(no, safe);
                let affirm = Button::new(yes, weight);
                let wrap =
                    dismiss.widths(&m).ideal + affirm.widths(&m).ideal + 2. * exact(9.) > inner;
                let kind = if wrap {
                    Kind::Column {
                        gap: 0.,
                        place: Place::End,
                    }
                } else {
                    Kind::Row {
                        gap: exact(9.),
                        place: Place::Centre,
                    }
                };
                let style = Style::of(kind).pad(above(12.));
                let foot = tree.add(card, style, None).unwrap();
                if !wrap {
                    tree.add(foot, Style::default().grow(1), None);
                }
                cancel = Some(add(&mut tree, foot, Style::default(), Spoken(dismiss)));
                accept = Some(add(&mut tree, foot, Style::default(), Spoken(affirm)));
                keys.extend(no_key.zip(cancel));
                keys.extend(yes_key.zip(accept));
                default = if careful || start_on_cancel {
                    cancel
                } else {
                    accept
                };
            }
            Answer::Wait => {
                let style = column().pad(above(8.));
                let holder = tree.add(card, style, None).unwrap();
                progress = Some(add(
                    &mut tree,
                    holder,
                    Style::default().least(0., exact(10.)),
                    Spoken(Progress::new(prompt.title)),
                ));
            }
            Answer::Notice | Answer::Page { .. } => {}
        }
        let room = Room {
            width,
            height: tree.tall(width, m),
            scale,
            flow,
        };
        tree.arrange(room, m);
        let mut dialog = Self {
            tree,
            strip,
            title,
            close,
            maximise,
            card,
            body,
            accept,
            cancel,
            default,
            keys,
            focus: default,
            progress,
            room,
        };
        if dialog.focus.is_none() {
            dialog.focus = dialog.stops().first().copied();
        }
        Ok(dialog)
    }
    pub fn caption(&self) -> Caption {
        Caption {
            mirrored: self.room.flow == Flow::RightToLeft,
            maximise: self.maximise.map(|id| Placed {
                at: self.tree.pixels(id),
                on: true,
            }),
            close: Some(Placed {
                at: self.tree.pixels(self.close),
                on: true,
            }),
            solid: vec![self.tree.pixels(self.card)],
            ..Caption::default()
        }
    }
    /// Returns a hidden pair. Keep it while minimised, drop on owner close.
    pub fn windows<R: Receiver + 'static>(
        &mut self,
        owner: &Window,
        receiver: &Rc<RefCell<R>>,
        work: Pixels,
        theme: &Theme,
    ) -> Drawn<Modal> {
        let veil = cover(owner, receiver, theme)?;
        let Room {
            width,
            height,
            scale,
            ..
        } = self.room;
        let size = (width as f32 / scale, height as f32 / scale);
        let plan = Plan {
            kind: WindowKind::Dialog {
                owner,
                sizable: self.maximise.is_some(),
                holds: true,
            },
            title: self.tree.get::<Root>(self.tree.root()).unwrap().name(),
            at: car_platform::ui::window::modal::centred(
                owner.visible_frame(),
                work,
                (width, height),
            ),
            sizes: Sizes::new(size, size),
            framed: Some(chrome::framed(theme)),
        };
        let modal = Modal::new(plan, receiver, work, veil)?;
        for id in [Some(self.close), self.maximise].into_iter().flatten() {
            self.tree.change::<CaptionButton>(id, |b| {
                b.refresh(&modal.dialog);
                Some(Change::Look)
            });
        }
        modal.dialog.set_caption(self.caption());
        Ok(modal)
    }
    pub fn stops(&self) -> Vec<NodeId> {
        let mut ids = vec![];
        self.tree.walk(|seen| {
            if let Some(w) = seen.widget {
                let said = w.said();
                if said.focus == access::Focus::Can && said.ready == access::Ready::Yes {
                    ids.push(seen.id);
                }
            }
        });
        ids
    }
    pub fn focus(&mut self, clock: &Clock, id: NodeId, by: By) {
        if !self.stops().contains(&id) {
            return;
        }
        for (node, input) in [(self.focus, Input::Blur), (Some(id), Input::Focus(by))] {
            if let Some(node) = node {
                controls::tell::<Spoken<Button>>(
                    &mut self.tree,
                    node,
                    clock,
                    self.room.flow,
                    input,
                );
                self.tree.change::<Editor>(node, |e| {
                    e.focus(clock, input != Input::Blur);
                    Some(Change::Look)
                });
            }
        }
        self.focus = Some(id);
        access::show(&mut self.tree, clock, id);
    }
    /// The character from the current keyboard layout, after IME handling.
    pub fn mnemonic(&self, key: char) -> Option<Outcome> {
        self.keys
            .iter()
            .filter(|(c, _)| c.to_uppercase().eq(key.to_uppercase()))
            .find_map(|(_, id)| self.press(*id))
    }
    pub fn press(&self, id: NodeId) -> Option<Outcome> {
        if id == self.close {
            return Some(Outcome::Cancel);
        }
        if !self.stops().contains(&id) {
            return None;
        }
        if Some(id) == self.accept {
            Some(Outcome::Accept)
        } else if Some(id) == self.cancel {
            Some(Outcome::Cancel)
        } else {
            None
        }
    }
    /// Give an editor its input first. A returned outcome belongs to this
    /// ticket only. A repeating Enter must never answer the following one.
    pub fn key(&mut self, clock: &Clock, key: Key) -> Option<Outcome> {
        if key.code == 32 && !key.held.alt && !key.held.control {
            let id = self.focus?;
            let space = controls::Key::Space;
            let input = if key.down {
                Input::KeyDown(space)
            } else {
                Input::KeyUp(space)
            };
            controls::tell::<Spoken<Button>>(&mut self.tree, id, clock, self.room.flow, input)
                .event?;
            return self.press(id);
        }
        if !key.down || key.held.alt || key.held.control {
            return None;
        }
        let stops = self.stops();
        match key.code {
            9 if !stops.is_empty() => {
                let at = stops.iter().position(|id| Some(*id) == self.focus);
                let n = stops.len();
                let i = if key.held.shift {
                    (at.unwrap_or(0) + n - 1) % n
                } else {
                    at.map_or(0, |i| (i + 1) % n)
                };
                self.focus(clock, stops[i], By::Keyboard);
                None
            }
            13 if !key.again => self
                .focus
                .and_then(|id| self.press(id))
                .or_else(|| self.default.and_then(|id| self.press(id))),
            27 if !key.again => self.press(self.cancel.unwrap_or(self.close)),
            _ => None,
        }
    }
    pub fn advance(&mut self, clock: &Clock, fraction: f64) -> Option<Outcome> {
        let progress = self.progress?;
        self.tree.change::<Spoken<Progress>>(progress, |p| {
            if fraction >= 1. {
                p.0.finish(clock)
            } else {
                p.0.set(clock, fraction)
            }
        });
        (fraction >= 1.).then_some(Outcome::Done)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Accept,
    Cancel,
    Done,
}
