//! SoftList and SoftListHost. The page supplies the pinned native header height in
//! DIPs (SoftList.cs:1276) and the measured column samples once per data change.
mod columns;
mod empty;
pub use empty::Empty;
#[cfg(test)]
mod gallery;
pub(crate) mod layer;
pub mod providers;
#[cfg(test)]
mod tests;
mod view;
use crate::access::{self, Said};
use crate::clock::{Clock, Glide, PRESS};
use crate::controls::{
    Ability, Access, Action, Control, Input, Key, Keys, Kind, Reply, Touch, Where, exact,
    switch::Switch,
};
use crate::layout::{Flow, Measuring, Widths};
use crate::scroll::{Extents, Scroller, Wheel};
use crate::theme::Token;
use crate::tree::{Change, Paint, Widget};
use car_platform::ui::{Point, Rect};
pub use columns::{Column, fit};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub cells: Vec<String>,
    /// Colour of the state in the second cell.
    pub chip: Option<Token>,
    pub switch: Option<bool>,
    pub quiet: bool,
}
impl Row {
    pub fn new(key: impl Into<String>, cells: Vec<String>) -> Self {
        Self {
            key: key.into(),
            cells,
            chip: None,
            switch: None,
            quiet: false,
        }
    }
    fn first(&self) -> &str {
        self.cells.first().map_or("", String::as_str)
    }
}
#[derive(Debug, PartialEq)]
pub enum Event {
    Selected(String),
    Open(String),
    Toggle(String),
    Heading(usize),
}

pub struct List {
    name: String,
    pub columns: Vec<Column>,
    pub header: f32,
    pub font_height: f32,
    pub wait: crate::skeleton::Wait,
    rows: Vec<Row>,
    switches: HashMap<String, Switch>,
    selected: Option<usize>,
    hot: Option<usize>,
    left: Option<usize>,
    glow: Glide<f32>,
    touch: Touch,
    pointer: Option<Point>,
    held: Option<usize>,
    bars: RefCell<[Scroller; 2]>,
}
pub(crate) fn first_letter<'a>(
    mut words: impl Iterator<Item = &'a str> + Clone,
    selected: Option<usize>,
    ch: char,
) -> Option<usize> {
    let start = selected.map_or(0, |i| i + 1);
    let wanted = ch.to_lowercase().to_string();
    let matches = |s: &str| {
        s.chars()
            .next()
            .is_some_and(|c| c.to_lowercase().eq(wanted.chars()))
    };
    words
        .clone()
        .skip(start)
        .position(matches)
        .map(|n| n + start)
        .or_else(|| words.position(matches))
}

impl List {
    pub fn new(
        name: impl Into<String>,
        columns: Vec<Column>,
        header: f32,
        font_height: f32,
    ) -> Self {
        Self {
            name: name.into(),
            columns,
            header,
            font_height,
            wait: Default::default(),
            rows: vec![],
            switches: HashMap::new(),
            selected: None,
            hot: None,
            left: None,
            glow: Glide::at(1.),
            touch: Touch::new(Keys::None),
            pointer: None,
            held: None,
            bars: RefCell::default(),
        }
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn selected(&self) -> Option<&Row> {
        self.selected.map(|i| &self.rows[i])
    }
    /// A refreshed answer moves the knob. A press only asks for the change.
    pub fn replace(&mut self, at: Where<'_>, rows: Vec<Row>) -> Change {
        self.hover(at, None, None);
        self.cancel(at);
        self.selected = self
            .selected()
            .and_then(|old| rows.iter().position(|r| r.key == old.key));
        self.switches = rows
            .iter()
            .filter_map(|r| {
                let on = r.switch?;
                let mut switch = self
                    .switches
                    .remove(&r.key)
                    .unwrap_or_else(|| Switch::new("", on));
                switch.set_on(at.clock, on);
                Some((r.key.clone(), switch))
            })
            .collect();
        self.rows = rows;
        self.hot = None;
        self.left = None;
        self.rehit(at);
        Change::Look
    }
    pub fn awaiting(&mut self, clock: &Clock, key: &str, busy: bool) -> Option<Change> {
        self.switches.get_mut(key)?.set_ability(
            clock,
            if busy {
                Ability::Busy
            } else {
                self.touch.ability()
            },
        )
    }
    fn cancel(&mut self, at: Where<'_>) {
        if let Some(i) = self.held.take() {
            self.send(i, at, Input::Lost);
            self.send(i, at, Input::Blur);
        }
    }
    fn send(&mut self, i: usize, at: Where<'_>, input: Input) -> Option<Event> {
        let key = &self.rows[i].key;
        self.switches
            .get_mut(key)?
            .handle(at, input)
            .event
            .map(|_| Event::Toggle(key.clone()))
    }
    fn hover(&mut self, at: Where<'_>, row: Option<usize>, over: Option<Rect>) {
        if let Some(i) = self.hot.filter(|&i| Some(i) != row || over.is_none()) {
            self.send(i, at, Input::Leave);
            if self.held == Some(i) {
                self.cancel(at)
            }
        }
        if self.hot != row {
            self.left = self.hot;
            self.hot = row;
            self.glow.jump(0.);
            self.glow.go(at.clock, 1., PRESS);
        }
        if let (Some(i), Some(rect), Some(p)) = (row, over, self.pointer) {
            self.send(i, Where { rect, ..at }, Input::Move(p));
        }
    }
    fn rehit(&mut self, at: Where<'_>) {
        let v = self.view(at);
        let (row, over) = self.pointer.map(|p| v.hit(self, p)).unwrap_or_default();
        self.hover(at, row, over);
    }
    pub fn show(&self, at: Where<'_>, i: usize) {
        if i >= self.rows.len() {
            return;
        }
        let v = self.view(at);
        let mut bars = self.bars.borrow_mut();
        let top = i as i32 * v.step;
        let e = bars[0].extents();
        let to = e.reveal(bars[0].target(), top, top + v.step, 0);
        bars[0].jump(to);
    }
    fn choose(&mut self, at: Where<'_>, i: usize) -> Option<Event> {
        if !self.touch.is_ready() || self.wait.waiting() || i >= self.rows.len() {
            return None;
        }
        self.show(at, i);
        if self.selected == Some(i) {
            return None;
        }
        self.cancel(at);
        self.selected = Some(i);
        self.rehit(at);
        Some(Event::Selected(self.rows[i].key.clone()))
    }
    pub fn letter(&mut self, at: Where<'_>, ch: char) -> Option<Event> {
        let i = first_letter(self.rows.iter().map(Row::first), self.selected, ch)?;
        self.choose(at, i)
    }
    pub fn page(&mut self, at: Where<'_>, forward: bool) -> Option<Event> {
        let v = self.view(at);
        let n = ((v.body.h * at.scale).round() as i32 / v.step).max(1) as usize;
        let i = self.selected.unwrap_or(0);
        self.choose(
            at,
            if forward {
                (i + n).min(self.rows.len().saturating_sub(1))
            } else {
                i.saturating_sub(n)
            },
        )
    }
    pub fn wheel(&mut self, at: Where<'_>, delta: i32, wheel: Wheel, across: bool) -> bool {
        if !self.touch.is_ready() {
            return false;
        }
        let v = self.view(at);
        let mut bars = self.bars.borrow_mut();
        let b = &mut bars[usize::from(across)];
        let old = b.target();
        let offset = b.extents().wheel(delta, wheel, v.step);
        b.go(at.clock, old.saturating_add(offset));
        old != b.target()
    }
    /// Re-hit a stationary pointer while a wheel glide moves the rows.
    pub fn beat(&mut self, at: Where<'_>) {
        self.rehit(at)
    }
}
impl Control for List {
    type Event = Event;
    fn access(&self) -> Access<'_> {
        Access::pressed(Kind::Text, &self.name, Action::Choose, &self.touch)
    }
    fn touch(&self) -> &Touch {
        &self.touch
    }
    fn hand(&self) -> bool {
        false
    }
    fn set_ability(&mut self, clock: &Clock, ability: Ability) -> Option<Change> {
        if ability != Ability::Ready {
            self.held = None;
            self.hot = None;
            self.left = None;
            self.pointer = None;
            for bar in self.bars.get_mut() {
                bar.release(false)
            }
        }
        for s in self.switches.values_mut() {
            s.set_ability(clock, ability);
        }
        self.touch.set_ability(clock, ability)
    }
    fn handle(&mut self, at: Where<'_>, input: Input) -> Reply<Event> {
        if !self.touch.is_ready() {
            return Reply::passed();
        }
        let (felt, change) = self.touch.feel(at, input);
        let mut reply = Reply {
            taken: true,
            event: None,
            change: Some(Change::Look),
        };
        let last = self.rows.len().saturating_sub(1);
        if let Input::Move(p) | Input::Up(p) | Input::Down(p) = input {
            self.pointer = Some(p)
        }
        let v = self.view(at);
        let tracks = v.tracks;
        let mut on_bar = false;
        for (j, track) in tracks.into_iter().enumerate() {
            on_bar |= self.bars.borrow_mut()[j].input(
                at.clock,
                track,
                j == 1,
                at.flow,
                self.pointer,
                input,
            );
        }
        if on_bar {
            self.hover(at, None, None);
            return reply;
        }
        if self.wait.waiting() && matches!(input, Input::KeyDown(_) | Input::KeyUp(_)) {
            self.cancel(at);
            return Reply::passed();
        }
        match input {
            Input::Move(p) | Input::Down(p) | Input::Up(p) => {
                let (row, over) = v.hit(self, p);
                self.hover(at, row, over);
                if matches!(input, Input::Down(_)) {
                    if let Some(i) = row {
                        reply.event = self.choose(at, i);
                        if let Some(rect) = over {
                            self.held = Some(i);
                            self.send(i, Where { rect, ..at }, input);
                        }
                    } else if let Some(c) = v.heading(p) {
                        reply.event = Some(Event::Heading(c))
                    }
                } else if matches!(input, Input::Up(_))
                    && let Some(i) = self.held.take()
                {
                    if let Some(rect) = over.filter(|_| row == Some(i)) {
                        reply.event = self.send(i, Where { rect, ..at }, input)
                    } else {
                        self.send(i, at, Input::Lost);
                    }
                }
            }
            Input::Blur | Input::Lost | Input::Leave => {
                self.pointer = None;
                self.cancel(at);
                self.hover(at, None, None)
            }
            Input::KeyDown(k @ (Key::Down | Key::Up | Key::Home | Key::End)) => {
                let i = match k {
                    Key::End => last,
                    Key::Down => self.selected.map_or(0, |i| (i + 1).min(last)),
                    Key::Up => self.selected.unwrap_or(0).saturating_sub(1),
                    _ => 0,
                };
                reply.event = self.choose(at, i);
            }
            Input::KeyDown(Key::Enter) => {
                reply.event = self.selected().map(|r| Event::Open(r.key.clone()))
            }
            Input::KeyDown(Key::Space) if self.selected().is_some_and(|r| r.switch.is_some()) => {
                // DashboardPages.cs:512-519,533. Ask on down, release the
                // widened knob on up. A repeat never starts a second call.
                let i = self.selected.unwrap();
                let key = &self.rows[i].key;
                if self.held.is_none() && self.switches[key].touch().is_ready() {
                    reply.event = Some(Event::Toggle(key.clone()));
                    self.held = Some(i);
                    self.send(i, at, input);
                }
            }
            Input::KeyUp(Key::Space) if self.held.is_some() => {
                let i = self.held.take().unwrap();
                self.send(i, at, input);
            }
            _ => {
                reply.taken = felt.taken;
                reply.change = change
            }
        }
        reply
    }
}
