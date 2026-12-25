//! Shared page lifecycle. A Page lives across visits, a View borrows one mounted tree.
use crate::{
    bridge::{Answer, Call},
    data::{Data, Read},
    header::Shell,
    pages::PageSpec,
    plug::WindowPlug,
};
use car_platform::ui::{
    Drawn,
    desktop::{Native, Picked},
    text::Typesetter,
    window::Event,
};
pub use car_ui::{callout::Callout, skeleton::Wait, tip::Tip, tree::Label};
use car_ui::{
    chrome::Spoken,
    clock::Clock,
    controls::{
        Ability, Control,
        button::{Button, Weight},
    },
    dialog::{Dialog, Outcome},
    layout::{Measuring, Style},
    paint::Skin,
    theme::{TextSize, Theme},
    tree::{NodeId, Room, Tree},
};
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};
mod fact;
pub use fact::Fact;
pub type Key = &'static str;
pub type Factory = Box<dyn FnOnce(&Typesetter, Measuring<'_>, Room, &Skin) -> Drawn<Dialog>>;
pub enum Ask {
    Dialog(Factory),
    Windows(Native),
}
pub enum ResultOf {
    Dialog(Outcome, Option<bool>),
    Windows(Picked),
    Unavailable,
}
pub enum Message {
    Press(Key),
    Input(Event, Option<Key>),
    Access(Key, car_ui::access::Act),
    Reply(Key, Answer),
    Answered(Key, ResultOf),
    Tool(Key, car_machine::json::Value),
    Tick,
    Shown,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Action,
    Card,
    Read,
}
pub enum Effect {
    Tool(Key, car_machine::json::Value),
    Ask(Key, Ask),
    Call(Key, Call, Work),
    Show(Key),
    Refresh,
    AfterChange,
    Enabled(bool),
    /// Re-read just the status, or the settings after saving or restoring.
    Status,
    Settings,
    /// An edit has moved mouse handling to the page, until release or Uncaptured.
    Capture(bool),
    Starting,
    Started(Option<Key>),
    Section(Key),
    Period(Option<u32>),
    Preview(String),
    Focus(Key),
    Rebuild,
}
pub trait Page {
    fn build(&mut self, view: &mut View<'_>);
    fn update(&mut self, _view: &mut View<'_>) {}
    fn receive(&mut self, _message: Message, _data: &Data, _out: &mut Vec<Effect>) {}
    fn input(
        &mut self,
        _event: &Event,
        _target: Option<Key>,
        _view: &mut View<'_>,
        _out: &mut Vec<Effect>,
    ) -> bool {
        false
    }
    fn dialog(
        &mut self,
        _key: Key,
        _session: &car_ui::dialog::Session,
        _event: Option<&Event>,
        _data: &Data,
        _out: &mut Vec<Effect>,
    ) {
    }
    fn dirty(&self) -> bool {
        false
    }
    fn reopen_note(&self) -> bool {
        false
    }
    fn render(
        &mut self,
        _frame: car_ui::render_job::window::Frame<'_>,
        _v: &mut View<'_>,
        _answers: &car_ui::render_job::Answers,
        _notes: &mut Vec<String>,
    ) {
    }
}
#[derive(Default)]
pub struct Empty;
impl Page for Empty {
    fn build(&mut self, _: &mut View<'_>) {}
}

#[derive(Default)]
pub struct Nodes {
    pub named: Vec<(Key, NodeId)>,
    pub buttons: Vec<NodeId>,
    pub stops: Vec<NodeId>,
    pub focused: Option<NodeId>,
    pub tips: HashMap<NodeId, Tip>,
    pub scroll: Option<NodeId>,
    pub extension: Option<NodeId>,
    pub hover: Option<(NodeId, car_platform::ui::Point)>,
}
impl Nodes {
    pub fn key(&self, id: NodeId) -> Option<Key> {
        self.named.iter().find(|(_, node)| *node == id).map(|p| p.0)
    }
    pub fn id(&self, key: &str) -> Option<NodeId> {
        self.named
            .iter()
            .find(|(name, _)| *name == key)
            .map(|p| p.1)
    }
    pub fn name(&mut self, key: Key, id: NodeId) {
        self.named.retain(|(k, n)| *k != key && *n != id);
        self.named.push((key, id))
    }
}
pub struct View<'a> {
    pub tree: &'a mut Tree,
    pub host: NodeId,
    pub nodes: &'a mut Nodes,
    pub data: &'a Data,
    pub locale: &'a str,
    pub theme: &'a Theme,
    pub clock: &'a Clock,
    pub room: Room,
    pub measure: Measuring<'a>,
    pub plug: &'a dyn WindowPlug,
}
impl View<'_> {
    pub fn button(&mut self, parent: NodeId, key: Key, text: &str, weight: Weight) -> NodeId {
        let id = self
            .tree
            .add(
                parent,
                Style::default(),
                Some(Box::new(Spoken(Button::new(text, weight)))),
            )
            .unwrap();
        self.nodes.name(key, id);
        self.nodes.buttons.push(id);
        self.nodes.stops.push(id);
        id
    }
    pub fn enable(&mut self, id: NodeId, enabled: bool) {
        let ability = if !enabled {
            Ability::Off
        } else if self.data.busy.waiting() {
            Ability::Busy
        } else {
            Ability::Ready
        };
        self.tree
            .change::<Spoken<Button>>(id, |b| b.0.set_ability(self.clock, ability));
    }
    pub fn tip(&mut self, id: NodeId, text: String, auto_pop: Duration) {
        let mut tip = Tip::new(text, auto_pop);
        if self.nodes.hover.is_some_and(|(n, _)| n == id) {
            tip.enter(self.clock, car_ui::tip::DELAY)
        }
        self.nodes.tips.insert(id, tip);
    }
    pub fn word(&self, key: &str) -> String {
        self.data.word(self.locale, key)
    }
}
#[derive(Default)]
struct Saved {
    focus: Option<Key>,
    scroll: f32,
}
#[derive(Default)]
pub struct Book {
    pages: HashMap<Key, Box<dyn Page>>,
    saved: HashMap<Key, Saved>,
    current: Option<Key>,
    extension: Option<(Key, NodeId)>,
    owners: HashMap<Key, Key>,
    pending: HashMap<u64, (Key, Key, Work)>,
    next: u64,
    effects: VecDeque<(Key, Effect)>,
    pub dialogs: VecDeque<(Key, Key, Ask)>,
    pub focus: Option<Key>,
    pub rebuild: bool,
    pub capture: Option<bool>,
    drag: Option<Key>,
}
impl Book {
    pub fn page(&mut self, spec: PageSpec) -> &mut dyn Page {
        self.pages
            .entry(spec.name)
            .or_insert_with(spec.create)
            .as_mut()
    }
    pub fn mount(&mut self, spec: PageSpec, v: &mut View<'_>) {
        self.drag = None;
        self.current = Some(spec.name);
        self.owners.clear();
        let page = self.page(spec);
        page.build(v);
        page.update(v);
        use crate::plug::ListKind;
        let extra = match spec.name {
            "overview" => v.plug.overview_cards(),
            "pending" => v.plug.list_ext(ListKind::Pending).and_then(|e| e.parts()),
            "history" => v.plug.list_ext(ListKind::History).and_then(|e| e.parts()),
            _ => None,
        };
        self.extension = extra.zip(v.nodes.extension).map(|(e, host)| {
            let original = v.host;
            v.host = host;
            let from = v.nodes.named.len();
            let p = self.page(e);
            p.build(v);
            p.update(v);
            for &(key, _) in &v.nodes.named[from..] {
                self.owners.insert(key, e.name);
            }
            v.host = original;
            (e.name, host)
        });
        self.focus = self
            .focus
            .filter(|name| v.nodes.id(name).is_some())
            .or_else(|| self.saved.get(spec.name).and_then(|s| s.focus));
    }
    pub fn remember(&mut self, s: &Shell, focus: Option<NodeId>) {
        if let Some(name) = self.current {
            self.saved.insert(
                name,
                Saved {
                    focus: focus.and_then(|id| s.nodes.key(id)),
                    scroll: s
                        .nodes
                        .scroll
                        .and_then(|id| s.tree.page(id))
                        .map_or(0., |p| p.target() as f32 / s.room.scale),
                },
            );
        }
    }
    pub fn restore(&self, s: &mut Shell) {
        if let Some(id) = s.nodes.scroll
            && let Some(saved) = self.current.and_then(|k| self.saved.get(k))
        {
            s.tree
                .scroll(id, |p| p.jump((saved.scroll * s.room.scale).round() as i32));
        }
    }
    pub fn current(&self) -> Option<Key> {
        self.current
    }
    pub fn dirty(&self) -> bool {
        self.pages.values().any(|p| p.dirty())
    }
    pub fn note(&self) -> bool {
        self.pages.values().any(|p| p.reopen_note())
    }
    pub fn update(&mut self, v: &mut View<'_>) {
        if let Some(p) = self.current.and_then(|name| self.pages.get_mut(name)) {
            p.update(v)
        }
        if let Some((key, host)) = self.extension {
            let original = v.host;
            v.host = host;
            self.pages.get_mut(key).unwrap().update(v);
            v.host = original;
        }
    }
    pub fn render(
        &mut self,
        frame: car_ui::render_job::window::Frame<'_>,
        v: &mut View<'_>,
        answers: &car_ui::render_job::Answers,
        notes: &mut Vec<String>,
    ) {
        if let Some(p) = self.current.and_then(|k| self.pages.get_mut(k)) {
            p.render(frame, v, answers, notes)
        }
        if let Some((key, host)) = self.extension {
            let old = v.host;
            v.host = host;
            self.pages
                .get_mut(key)
                .unwrap()
                .render(frame, v, answers, notes);
            v.host = old;
        }
    }
    pub fn dialog(
        &mut self,
        page: Key,
        key: Key,
        session: &car_ui::dialog::Session,
        event: Option<&Event>,
        d: &Data,
    ) {
        let mut effects = vec![];
        if let Some(p) = self.pages.get_mut(page) {
            p.dialog(key, session, event, d, &mut effects)
        }
        self.effects.extend(effects.into_iter().map(|e| (page, e)));
    }
    pub fn input(&mut self, event: &Event, key: Option<Key>, v: &mut View<'_>) -> bool {
        let drag = match event {
            Event::Pointer(_) | Event::Uncaptured | Event::Focus(false) => self.drag,
            _ => None,
        };
        let Some(k) = drag
            .or_else(|| key.and_then(|key| self.owners.get(key).copied()))
            .or(self.current)
        else {
            return false;
        };
        let mut effects = vec![];
        let host = v.host;
        if let Some((ext, id)) = self.extension
            && ext == k
        {
            v.host = id;
        }
        let used = self
            .pages
            .get_mut(k)
            .unwrap()
            .input(event, key, v, &mut effects);
        v.host = host;
        // One pump may contain both the initial press and a move outside the card.
        for e in effects {
            if let Effect::Capture(on) = e {
                self.set_capture(k, on);
            } else {
                self.effects.push_back((k, e));
            }
        }
        if matches!(event, Event::Uncaptured | Event::Focus(false)) && self.drag.is_some() {
            self.set_capture(k, false);
        }
        used
    }
    pub fn send(&mut self, m: Message, d: &Data) {
        if let Message::Press(key) | Message::Access(key, _) | Message::Input(_, Some(key)) = &m
            && let Some(owner) = self.owners.get(key)
        {
            self.deliver(owner, m, d);
            return;
        }
        if let Some((ext, _)) = self.extension {
            match &m {
                Message::Tick => self.deliver(ext, Message::Tick, d),
                Message::Shown => self.deliver(ext, Message::Shown, d),
                _ => {}
            }
        }
        if let Some(k) = self.current {
            self.deliver(k, m, d)
        }
    }
    pub fn deliver(&mut self, k: Key, m: Message, d: &Data) {
        if let Some(p) = self.pages.get_mut(k) {
            let mut out = Vec::new();
            p.receive(m, d, &mut out);
            self.effects.extend(out.into_iter().map(|e| (k, e)));
        }
    }
    pub fn reply(&mut self, id: u64, a: Answer, d: &mut Data) {
        if let Some((k, key, work)) = self.pending.remove(&id) {
            if work != Work::Read {
                d.busy.change(work == Work::Card, false)
            }
            self.deliver(k, Message::Reply(key, a), d)
        }
    }
    fn set_capture(&mut self, owner: Key, on: bool) {
        self.drag = on.then_some(owner);
        self.capture = Some(on);
    }
    pub fn flush(&mut self, d: &mut Data, ms: u64) {
        while let Some((k, e)) = self.effects.pop_front() {
            let mounted =
                self.current == Some(k) || self.extension.is_some_and(|(name, _)| name == k);
            match e {
                Effect::Tool(key, payload) => {
                    self.pages
                        .entry("tools")
                        .or_insert_with(crate::tools::create);
                    self.deliver("tools", Message::Tool(key, payload), d);
                }
                Effect::Ask(key, q) => self.dialogs.push_back((k, key, q)),
                Effect::Call(key, c, work) => {
                    if self
                        .pending
                        .values()
                        .any(|&(page, tag, _)| page == k && key == tag)
                        || (work == Work::Action && d.busy.waiting())
                    {
                        continue;
                    }
                    if work != Work::Read {
                        d.busy.change(work == Work::Card, true)
                    }
                    self.next += 1;
                    self.pending.insert(self.next, (k, key, work));
                    d.submit(Read::Page(self.next), c)
                }
                Effect::Status => d.ask(Read::Status),
                Effect::Settings => d.ask(Read::Settings),
                Effect::Capture(on) if mounted => self.set_capture(k, on),
                Effect::Enabled(value) => d.enabled = Some(value),
                Effect::Starting => {
                    d.start_hold = true;
                    d.busy.starting = true;
                }
                Effect::Started(detail) => {
                    d.next_detail = detail;
                    d.busy.starting = false;
                    d.ask(Read::Status);
                }
                Effect::Refresh => d.f5(),
                Effect::AfterChange => d.after_change(),
                Effect::Section(section) => d.select_section(section),
                Effect::Period(days) => d.period(days),
                Effect::Preview(body) => d.schedule_preview(ms, body),
                Effect::Show(name) => {
                    d.show(name, ms);
                    self.rebuild = true
                }
                Effect::Focus(name) if mounted => self.focus = Some(name),
                Effect::Rebuild if mounted => self.rebuild = true,
                _ => {}
            }
        }
    }
}
pub fn measure(setter: &Typesetter, room: Room) -> Measuring<'_> {
    Measuring {
        measure: setter,
        text: TextSize::default(),
        scale: room.scale,
    }
}
#[cfg(test)]
mod tests;

impl Nodes {
    pub fn point(&mut self, e: &Event, tree: &Tree, c: &Clock) {
        use car_platform::ui::window::Pointer;
        let next = match e {
            Event::Pointer(Pointer::Moved(at)) => tree
                .at(*at)
                .filter(|id| self.tips.contains_key(id))
                .map(|id| (id, *at)),
            Event::Pointer(Pointer::Left | Pointer::Down { .. } | Pointer::Wheel { .. })
            | Event::Focus(false) => None,
            _ => return,
        };
        if next.map(|x| x.0) != self.hover.map(|x| x.0) {
            if let Some((id, _)) = self.hover.take()
                && let Some(t) = self.tips.get_mut(&id)
            {
                t.leave(c);
            }
            if let Some((id, _)) = next {
                self.tips.get_mut(&id).unwrap().enter(c, car_ui::tip::DELAY)
            }
            self.hover = next;
        }
    }
    pub fn deadline(&self, c: &Clock) -> Option<Duration> {
        self.tips
            .get(&self.hover?.0)?
            .deadline()
            .map(|d| d.saturating_sub(c.now()))
    }
    pub fn tooltip(
        &mut self,
        c: &Clock,
        room: Room,
        setter: &Typesetter,
    ) -> Option<(&Tip, car_platform::ui::Rect)> {
        use car_platform::ui::{Pixels, Rect};
        let (id, at) = self.hover?;
        let tip = self.tips.get_mut(&id)?;
        tip.tick(c);
        if !tip.is_open() {
            return None;
        }
        let s = room.scale;
        let p = tip.place(
            &measure(setter, room),
            Pixels::new(0, 0, room.width, room.height),
            ((at.x * s) as i32, (at.y * s) as i32),
            room.flow,
        );
        Some((
            tip,
            Rect::new(
                p.x as f32 / s,
                p.y as f32 / s,
                p.w as f32 / s,
                p.h as f32 / s,
            ),
        ))
    }
}
