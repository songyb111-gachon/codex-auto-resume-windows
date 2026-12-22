//! Where everything goes (SoftLayout.cs, SoftMirror.cs; WINDOW-DESIGN.md 3.5): rows, columns, wraps, grids, rows of
//! cards that share a page's height, and pages that scroll.
//!
//! No width is written down anywhere: a thing says how narrow it can be, how wide it would like to be and how tall it
//! is at a width, and what holds it decides. Sides are [`Side::Start`] and [`Side::End`] and nothing else. The whole
//! page is laid out from its start, in whole device pixels, and a language read from the right gets that page's mirror
//! image, taken once at the end: `x` becomes `room - x - width`. So the two are exact mirrors, and no control has to
//! know. What does not turn is what is not a place: a check mark, the light, which falls from the top left.

use std::collections::HashMap;

use car_platform::ui::{Pixels, Rect, to_dips, to_pixels};

use crate::measure::Measure;
use crate::scroll::{Extents, GUTTER, TRACK_MARGIN, TRACK_WIDTH};
use crate::theme::TextSize;
use crate::tree::{NodeId, Tree};

/// Which way a page is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Flow {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// The two ends of a line, whichever way it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Start,
    End,
}

impl Flow {
    /// The way `language` (a catalog's name) is read.
    pub fn of(language: &str) -> Flow {
        if car_words::l10n::right_to_left(language) {
            Flow::RightToLeft
        } else {
            Flow::LeftToRight
        }
    }

    /// `rect`, placed from the start of a room `room` wide, where it stands.
    pub fn place(self, rect: Rect, room: f32) -> Rect {
        match self {
            Flow::LeftToRight => rect,
            Flow::RightToLeft => Rect {
                x: room - rect.x - rect.w,
                ..rect
            },
        }
    }

    fn place_pixels(self, at: Pixels, room: i32) -> Pixels {
        match self {
            Flow::LeftToRight => at,
            Flow::RightToLeft => Pixels {
                x: room - at.x - at.w,
                ..at
            },
        }
    }

    /// Where the left arrow key goes: to the start, or, read from the right, to the end.
    pub fn left_arrow(self) -> Side {
        match self {
            Flow::LeftToRight => Side::Start,
            Flow::RightToLeft => Side::End,
        }
    }

    /// Where the right arrow key goes.
    pub fn right_arrow(self) -> Side {
        match self {
            Flow::LeftToRight => Side::End,
            Flow::RightToLeft => Side::Start,
        }
    }
}

/// The room kept free inside a box, in DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub start: f32,
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
}

impl Edges {
    pub const fn all(each: f32) -> Edges {
        Edges::of(each, each)
    }

    /// `down` at the top and the bottom, `across` at the start and the end: the brand's order.
    pub const fn of(down: f32, across: f32) -> Edges {
        Edges {
            start: across,
            top: down,
            end: across,
            bottom: down,
        }
    }
}

/// Where a thing stands across the way its box runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// As large as the room.
    #[default]
    Fill,
    Start,
    Centre,
    End,
}

/// How a box lays out what it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    /// It holds nothing: its widget says how large it is.
    #[default]
    Leaf,
    /// Side by side, from the start. What is too much is taken from those that can be narrower.
    Row { gap: f32, place: Place },
    /// One under the other.
    Column { gap: f32, place: Place },
    /// Side by side for as long as there is room, then on the next line.
    Wrap { gap: f32, line_gap: f32 },
    /// As many equal columns as go in with each at least `least` wide; what stands in one line is as tall as the
    /// tallest there.
    Grid { least: f32, gap: f32, line_gap: f32 },
    /// One under the other, sharing the whole height as evenly as what they hold allows ([`shares`]).
    Shares { gap: f32 },
    /// One thing, which scrolls when it is taller than the room.
    Page,
}

/// How a box takes its place in the box that holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub kind: Kind,
    pub pad: Edges,
    /// Its part of what is left over, along the way its holder runs; 0 for none.
    pub grow: u16,
    /// Never smaller, in DIPs.
    pub least: (f32, f32),
    /// Never wider, unless a word of it is.
    pub widest: f32,
    /// Where it stands in its holder, if not where the holder puts everything.
    pub place: Option<Place>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            kind: Kind::Leaf,
            pad: Edges::default(),
            grow: 0,
            least: (0.0, 0.0),
            widest: f32::INFINITY,
            place: None,
        }
    }
}

impl Style {
    pub fn of(kind: Kind) -> Style {
        Style {
            kind,
            ..Style::default()
        }
    }

    pub fn pad(self, pad: Edges) -> Style {
        Style { pad, ..self }
    }

    pub fn grow(self, grow: u16) -> Style {
        Style { grow, ..self }
    }

    pub fn least(self, width: f32, height: f32) -> Style {
        Style {
            least: (width, height),
            ..self
        }
    }

    pub fn widest(self, widest: f32) -> Style {
        Style { widest, ..self }
    }

    pub fn place(self, place: Place) -> Style {
        Style {
            place: Some(place),
            ..self
        }
    }
}

/// How wide a thing can be and would like to be, in DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    /// Narrower than this, a word of it is broken or cut.
    pub least: f32,
    /// Wider than this, it has nothing to fill.
    pub ideal: f32,
}

/// What a widget is measured with.
#[derive(Clone, Copy)]
pub struct Measuring<'a> {
    pub measure: &'a dyn Measure,
    pub text: TextSize,
    pub scale: f32,
}

/// `amount` whole pixels in parts of `weights`, adding up to all of it; nothing where nobody weighs anything.
fn portions(amount: i32, weights: &[i64]) -> Vec<i32> {
    let whole: i64 = weights.iter().sum();
    let (mut seen, mut given) = (0, 0);
    weights
        .iter()
        .map(|weight| {
            if whole == 0 {
                return 0;
            }
            seen += weight;
            let upto = (i64::from(amount) * seen / whole) as i32;
            let part = upto - given;
            given = upto;
            part
        })
        .collect()
}

/// The heights of rows that need `needs` in `room` (SoftLayout.cs `Shares`): all alike where each can be as tall as
/// the tallest needs; what each needs where there is no more than that; between the two, those that need more than an
/// even share keep what they need and the others share the rest alike.
pub fn shares(needs: &[i32], room: i32) -> Vec<i32> {
    let whole: i64 = needs.iter().map(|need| i64::from(*need)).sum();
    if i64::from(room) <= whole {
        return needs.to_vec();
    }
    let mut keeps = vec![false; needs.len()];
    let (mut left, mut sharing) = (i64::from(room), needs.len() as i64);
    loop {
        let tallest = (0..needs.len())
            .filter(|&at| !keeps[at])
            .max_by_key(|&at| (needs[at], std::cmp::Reverse(at)));
        let Some(tallest) = tallest else {
            return needs.to_vec();
        };
        let need = i64::from(needs[tallest]);
        if need * sharing <= left {
            break;
        }
        keeps[tallest] = true;
        left -= need;
        sharing -= 1;
    }
    let alike: Vec<i64> = keeps.iter().map(|keeps| i64::from(!keeps)).collect();
    portions(left as i32, &alike)
        .into_iter()
        .zip(needs.iter().zip(&keeps))
        .map(|(share, (need, keeps))| if *keeps { *need } else { share })
        .collect()
}

/// The widths of things side by side in `room`: (least, ideal, grow) of each.
fn along(room: i32, wants: &[(i32, i32, u16)]) -> Vec<i32> {
    let ideal: i32 = wants.iter().map(|want| want.1).sum();
    let least: i32 = wants.iter().map(|want| want.0).sum();
    if ideal <= room {
        let grow: Vec<i64> = wants.iter().map(|want| i64::from(want.2)).collect();
        return portions(room - ideal, &grow)
            .iter()
            .zip(wants)
            .map(|(more, want)| want.1 + more)
            .collect();
    }
    if least <= room {
        let slack: Vec<i64> = wants
            .iter()
            .map(|want| i64::from(want.1 - want.0))
            .collect();
        return portions(ideal - room, &slack)
            .iter()
            .zip(wants)
            .map(|(less, want)| want.1 - less)
            .collect();
    }
    // Not even the narrowest go in: all in proportion, so that none is pushed out. A box that can come to this is
    // meant to be a Wrap.
    let weights: Vec<i64> = wants.iter().map(|want| i64::from(want.0)).collect();
    portions(room.max(0), &weights)
}

/// Pads in pixels: start, top, end, bottom.
type PixelPads = [i32; 4];

/// Where one node ended up, from the start of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    pub at: Pixels,
    /// For a page: what shows of how much.
    pub page: Option<Extents>,
}

/// One pass over a tree: what was measured on the way is asked for once.
pub(crate) struct Pass<'a> {
    tree: &'a Tree,
    measuring: Measuring<'a>,
    widths: HashMap<NodeId, (i32, i32)>,
    heights: HashMap<(NodeId, i32), i32>,
    pub placed: Vec<(NodeId, Placed)>,
}

impl<'a> Pass<'a> {
    pub fn new(tree: &'a Tree, measuring: Measuring<'a>) -> Pass<'a> {
        Pass {
            tree,
            measuring,
            widths: HashMap::new(),
            heights: HashMap::new(),
            placed: Vec::new(),
        }
    }

    /// A length that is ours to choose: the nearest whole pixels.
    fn near(&self, dips: f32) -> i32 {
        to_pixels(dips, self.measuring.scale)
    }

    /// What a content needs: never less than it asked for.
    fn up(&self, dips: f32) -> i32 {
        (f64::from(dips) * f64::from(self.measuring.scale) - 1e-4).ceil() as i32
    }

    fn pads(&self, style: &Style) -> PixelPads {
        let pad = style.pad;
        [pad.start, pad.top, pad.end, pad.bottom].map(|each| self.near(each))
    }

    /// The narrowest and the ideal width of a node, pads and all, in pixels.
    fn widths(&mut self, id: NodeId) -> (i32, i32) {
        if let Some(known) = self.widths.get(&id) {
            return *known;
        }
        let style = *self.tree.style(id);
        let children = self.tree.shown_children(id);
        let count = children.len() as i32;
        let of: Vec<(i32, i32)> = children.iter().map(|child| self.widths(*child)).collect();
        let widest = |pick: fn(&(i32, i32)) -> i32| of.iter().map(pick).max().unwrap_or(0);
        let whole = |pick: fn(&(i32, i32)) -> i32| of.iter().map(pick).sum::<i32>();
        let gaps = |gap: f32| self.near(gap) * (count - 1).max(0);
        let (least, ideal) = match style.kind {
            Kind::Leaf => {
                let widths = self
                    .tree
                    .widget(id)
                    .map(|widget| widget.widths(&self.measuring))
                    .unwrap_or_default();
                let least = self.up(widths.least);
                (least, self.up(widths.ideal).max(least))
            }
            Kind::Row { gap, .. } => (
                whole(|each| each.0) + gaps(gap),
                whole(|each| each.1) + gaps(gap),
            ),
            Kind::Column { .. } | Kind::Shares { .. } => {
                (widest(|each| each.0), widest(|each| each.1))
            }
            Kind::Wrap { gap, .. } => (widest(|each| each.0), whole(|each| each.1) + gaps(gap)),
            Kind::Grid { least, gap, .. } => {
                let least = self.near(least).max(widest(|each| each.0));
                (least, least.max(widest(|each| each.1)) * count + gaps(gap))
            }
            Kind::Page => {
                let gutter = self.near(GUTTER);
                (
                    widest(|each| each.0) + gutter,
                    widest(|each| each.1) + gutter,
                )
            }
        };
        let [start, _, end, _] = self.pads(&style);
        let floor = self.near(style.least.0);
        let least = (least + start + end).max(floor);
        let ideal = (ideal + start + end).min(self.ceiling(&style)).max(least);
        let answer = (least, ideal);
        self.widths.insert(id, answer);
        answer
    }

    fn ceiling(&self, style: &Style) -> i32 {
        if style.widest.is_finite() {
            self.near(style.widest)
        } else {
            i32::MAX
        }
    }

    /// How wide a child stands in a column `room` wide.
    fn across(&mut self, child: NodeId, room: i32, place: Place) -> i32 {
        let (least, ideal) = self.widths(child);
        let style = self.tree.style(child);
        match style.place.unwrap_or(place) {
            Place::Fill => self.ceiling(style).max(least).min(room),
            _ => ideal.min(room),
        }
    }

    /// The widths of a row's children in `room`.
    fn row(&mut self, children: &[NodeId], gap: f32, room: i32) -> Vec<i32> {
        let wants: Vec<_> = children
            .iter()
            .map(|child| {
                let (least, ideal) = self.widths(*child);
                (least, ideal, self.tree.style(*child).grow)
            })
            .collect();
        along(room - self.near(gap) * (children.len() as i32 - 1), &wants)
    }

    /// The lines of a wrap: the children of each and how wide they stand.
    fn lines(&mut self, children: &[NodeId], gap: f32, room: i32) -> Vec<Vec<(NodeId, i32)>> {
        let gap = self.near(gap);
        let mut lines: Vec<Vec<(NodeId, i32)>> = Vec::new();
        let mut used = 0;
        for child in children {
            let width = self.widths(*child).1.min(room);
            match lines.last_mut() {
                Some(line) if used + gap + width <= room => {
                    line.push((*child, width));
                    used += gap + width;
                }
                _ => {
                    lines.push(vec![(*child, width)]);
                    used = width;
                }
            }
        }
        lines
    }

    /// The columns of a grid in `room`: each one's start and width.
    fn columns(&mut self, children: &[NodeId], least: f32, gap: f32, room: i32) -> Vec<(i32, i32)> {
        let gap = self.near(gap);
        let narrowest = children
            .iter()
            .map(|child| self.widths(*child).0)
            .max()
            .unwrap_or(0)
            .max(self.near(least))
            .max(1);
        let most = ((room + gap) / (narrowest + gap)).max(1);
        let count = most.min(children.len().max(1) as i32);
        let mut start = 0;
        portions(room - gap * (count - 1), &vec![1; count as usize])
            .into_iter()
            .map(|width| {
                let column = (start, width);
                start += width + gap;
                column
            })
            .collect()
    }

    /// How tall a node is `width` wide, pads and all.
    fn height(&mut self, id: NodeId, width: i32) -> i32 {
        if let Some(known) = self.heights.get(&(id, width)) {
            return *known;
        }
        let style = *self.tree.style(id);
        let [start, top, end, bottom] = self.pads(&style);
        let room = (width - start - end).max(0);
        let children = self.tree.shown_children(id);
        let content = match style.kind {
            Kind::Leaf => {
                let dips = to_dips(room, self.measuring.scale);
                let tall = self
                    .tree
                    .widget(id)
                    .map_or(0.0, |widget| widget.height(&self.measuring, dips));
                self.up(tall)
            }
            Kind::Row { gap, .. } => {
                let widths = self.row(&children, gap, room);
                self.tallest(children.iter().copied().zip(widths))
            }
            Kind::Column { gap, place } => {
                let needs = self.needs(&children, room, place);
                needs.iter().sum::<i32>() + self.between(gap, needs.len())
            }
            Kind::Shares { gap } => {
                let needs = self.needs(&children, room, Place::Fill);
                needs.iter().sum::<i32>() + self.between(gap, needs.len())
            }
            Kind::Wrap { gap, line_gap } => {
                let lines = self.lines(&children, gap, room);
                let gaps = self.between(line_gap, lines.len());
                let tall: i32 = lines
                    .into_iter()
                    .map(|line| self.tallest(line.into_iter()))
                    .sum();
                tall + gaps
            }
            Kind::Grid {
                least,
                gap,
                line_gap,
            } => {
                let columns = self.columns(&children, least, gap, room);
                let lines: Vec<&[NodeId]> = children.chunks(columns.len()).collect();
                let gaps = self.between(line_gap, lines.len());
                let tall: i32 = lines
                    .into_iter()
                    .map(|line| self.tallest(line.iter().zip(&columns).map(|(id, at)| (*id, at.1))))
                    .sum();
                tall + gaps
            }
            Kind::Page => self.tallest(children.iter().map(|child| (*child, room))),
        };
        let answer = (content + top + bottom).max(self.near(style.least.1));
        self.heights.insert((id, width), answer);
        answer
    }

    fn tallest(&mut self, each: impl Iterator<Item = (NodeId, i32)>) -> i32 {
        each.map(|(id, width)| self.height(id, width))
            .max()
            .unwrap_or(0)
    }

    fn between(&self, gap: f32, count: usize) -> i32 {
        self.near(gap) * (count as i32 - 1).max(0)
    }

    fn needs(&mut self, children: &[NodeId], room: i32, place: Place) -> Vec<i32> {
        children
            .iter()
            .map(|child| {
                let width = self.across(*child, room, place);
                self.height(*child, width)
            })
            .collect()
    }

    /// Places a node and all it holds at `at`, from the page's start.
    pub fn place(&mut self, id: NodeId, at: Pixels) {
        let slot = self.placed.len();
        self.placed.push((id, Placed { at, page: None }));
        let style = *self.tree.style(id);
        let [start, top, end, bottom] = self.pads(&style);
        let inner = Pixels::new(
            at.x + start,
            at.y + top,
            (at.w - start - end).max(0),
            (at.h - top - bottom).max(0),
        );
        let children = self.tree.shown_children(id);
        match style.kind {
            Kind::Leaf => {}
            Kind::Row { gap, place } => {
                let widths = self.row(&children, gap, inner.w);
                let line = children.into_iter().zip(widths).collect();
                self.place_line(line, gap, place, inner);
            }
            Kind::Column { gap, place } => {
                let mut heights = self.needs(&children, inner.w, place);
                let gaps = self.between(gap, children.len());
                let more = inner.h - gaps - heights.iter().sum::<i32>();
                let weigh = |child: &NodeId, need: &i32| match self.tree.style(*child) {
                    style if more > 0 => i64::from(style.grow),
                    // Only what scrolls can do with less.
                    style if style.kind == Kind::Page => i64::from(*need),
                    _ => 0,
                };
                let weights: Vec<i64> = children
                    .iter()
                    .zip(&heights)
                    .map(|(c, h)| weigh(c, h))
                    .collect();
                for (height, part) in heights.iter_mut().zip(portions(more, &weights)) {
                    *height = (*height + part).max(0);
                }
                self.place_column(&children, &heights, gap, place, inner);
            }
            Kind::Shares { gap } => {
                let needs = self.needs(&children, inner.w, Place::Fill);
                let heights = shares(&needs, inner.h - self.between(gap, children.len()));
                self.place_column(&children, &heights, gap, Place::Fill, inner);
            }
            Kind::Wrap { gap, line_gap } => {
                let mut y = inner.y;
                for line in self.lines(&children, gap, inner.w) {
                    let tall = self.tallest(line.iter().copied());
                    let room = Pixels {
                        y,
                        h: tall,
                        ..inner
                    };
                    self.place_line(line, gap, Place::Centre, room);
                    y += tall + self.near(line_gap);
                }
            }
            Kind::Grid {
                least,
                gap,
                line_gap,
            } => {
                let columns = self.columns(&children, least, gap, inner.w);
                let mut y = inner.y;
                for line in children.chunks(columns.len()) {
                    let tall = self.tallest(line.iter().zip(&columns).map(|(id, at)| (*id, at.1)));
                    for (child, (x, width)) in line.iter().zip(&columns) {
                        self.place(*child, Pixels::new(inner.x + x, y, *width, tall));
                    }
                    y += tall + self.near(line_gap);
                }
            }
            Kind::Page => {
                let whole = self.height_of_all(&children, inner.w);
                // Laid out without a bar first: only what does not fit gives up room for one.
                let width = if whole > inner.h {
                    (inner.w - self.near(GUTTER)).max(0)
                } else {
                    inner.w
                };
                let extents = Extents {
                    viewport: inner.h,
                    extent: self.height_of_all(&children, width).max(inner.h),
                };
                self.placed[slot].1.page = Some(extents);
                let offset = self.tree.page_offset(id, extents, self.measuring.scale);
                for child in children {
                    let y = inner.y - offset;
                    self.place(child, Pixels::new(inner.x, y, width, extents.extent));
                }
            }
        }
    }

    fn height_of_all(&mut self, children: &[NodeId], width: i32) -> i32 {
        self.tallest(children.iter().map(|child| (*child, width)))
    }

    /// Things side by side in `room`, each as wide as it says.
    fn place_line(&mut self, line: Vec<(NodeId, i32)>, gap: f32, place: Place, room: Pixels) {
        let gap = self.near(gap);
        let mut x = room.x;
        for (child, width) in line {
            let tall = match self.tree.style(child).place.unwrap_or(place) {
                Place::Fill => room.h,
                _ => self.height(child, width).min(room.h),
            };
            let y = room.y
                + match self.tree.style(child).place.unwrap_or(place) {
                    Place::Fill | Place::Start => 0,
                    Place::Centre => (room.h - tall) / 2,
                    Place::End => room.h - tall,
                };
            self.place(child, Pixels::new(x, y, width, tall));
            x += width + gap;
        }
    }

    fn place_column(
        &mut self,
        children: &[NodeId],
        heights: &[i32],
        gap: f32,
        place: Place,
        room: Pixels,
    ) {
        let mut y = room.y;
        for (child, height) in children.iter().zip(heights) {
            let width = self.across(*child, room.w, place);
            let x = room.x
                + match self.tree.style(*child).place.unwrap_or(place) {
                    Place::Fill | Place::Start => 0,
                    Place::Centre => (room.w - width) / 2,
                    Place::End => room.w - width,
                };
            self.place(*child, Pixels::new(x, y, width, *height));
            y += height + self.near(gap);
        }
    }

    /// Everything where it stands: the page as laid out, or its mirror image in a room `room` wide.
    pub fn finish(self, flow: Flow, room: i32) -> Vec<(NodeId, Placed)> {
        let mut placed = self.placed;
        for (_, each) in &mut placed {
            each.at = flow.place_pixels(each.at, room);
        }
        placed
    }
}

/// The groove of the bar of a page that stands at `page`, in pixels.
pub(crate) fn track(page: Pixels, scale: f32, flow: Flow) -> Pixels {
    let near = |dips| to_pixels(dips, scale);
    let (wide, margin) = (near(TRACK_WIDTH), near(TRACK_MARGIN));
    let from_start = Pixels::new(page.w - margin - wide, 0, wide, 0);
    Pixels {
        x: page.x + flow.place_pixels(from_start, page.w).x,
        y: page.y + margin,
        w: wide,
        h: (page.h - 2 * margin).max(0),
    }
}
