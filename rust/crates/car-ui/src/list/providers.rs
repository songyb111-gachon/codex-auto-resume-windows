//! Virtual children of a list and the two pop-out trees. Build only in
//! Access's read callback. Keep one Providers per window, including while
//! nobody listens. Resolve children here before access::perform.
use super::{Clock, Control, Event, List, Rect, Where, Widget};
use crate::{
    access::{
        self, Act, Checked, Chosen, Focus, Key, Node, Opened, Press, Ready, Role, Said, Scroll,
        Step,
    },
    combo::Combo,
    menu::Menu,
    scroll::Extents,
    tree::{NodeId, Tree},
};
use car_platform::ui::{Pixels, frame::Bounds};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Heading(usize),
    Row(String),
    Cell(String, usize),
    Item(usize),
}
#[derive(Default)]
pub struct Providers {
    next: u64,
    routes: HashMap<Key, (Key, Part)>,
    old: HashMap<(Key, Part), Key>,
    popups: HashMap<Key, Role>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    MenuOpened(Key),
    MenuClosed(Key),
    TipOpened(Key),
    TipClosed(Key),
}

fn pixels(r: Rect, s: f32) -> Pixels {
    let [x, y, w, h] = [r.x, r.y, r.w, r.h].map(|d| (d * s).round() as i32);
    Pixels::new(x, y, w, h)
}
fn node<'a>(key: Key, parent: Key, said: Said<'a>, at: Pixels, clip: Pixels) -> Node<'a> {
    let shown = at.common(clip);
    Node {
        key,
        parent: Some(parent),
        said,
        at,
        shown: if shown.w <= 0 || shown.h <= 0 {
            Pixels::default()
        } else {
            shown
        },
        scroll: None,
    }
}
fn scroll(e: Extents, offset: i32) -> Option<Scroll> {
    e.overflows().then(|| Scroll {
        at: f64::from(offset) / f64::from(e.range()),
        view: f64::from(e.viewport) / f64::from(e.extent),
    })
}
fn choice(text: &str, chosen: bool) -> Said<'_> {
    Said {
        focus: Focus::Can,
        chosen: Some(if chosen { Chosen::Yes } else { Chosen::No }),
        ..Said::new(Role::Row, text)
    }
}

impl Providers {
    /// Return transitions once, including on the last update (empty nodes).
    /// The host delivers close while the corresponding provider is still alive.
    pub fn notices(&mut self, nodes: &[Node<'_>]) -> Vec<Notice> {
        let mut events = vec![];
        let mut now = HashMap::new();
        for n in nodes {
            let event = match n.said.role {
                Role::Tip => Notice::TipOpened(n.key),
                Role::Menu => Notice::MenuOpened(n.key),
                _ => continue,
            };
            if self.popups.get(&n.key) != Some(&n.said.role) {
                events.push(event)
            }
            now.insert(n.key, n.said.role);
        }
        for (&k, &role) in &self.popups {
            if now.get(&k) != Some(&role) {
                events.push(if role == Role::Tip {
                    Notice::TipClosed(k)
                } else {
                    Notice::MenuClosed(k)
                })
            }
        }
        self.popups = now;
        events
    }
    fn begin(&mut self) {
        self.old.clear();
        self.old.extend(self.routes.drain().map(|(k, v)| (v, k)));
    }
    fn key(&mut self, owner: Key, part: Part) -> Key {
        let target = (owner, part);
        let key = self.old.remove(&target).unwrap_or_else(|| {
            // Low word u32::MAX cannot name an allocated tree slot.
            self.next += 1;
            Key((self.next << 32) | u64::from(u32::MAX))
        });
        self.routes.insert(key, target);
        key
    }
    pub fn target(&self, key: Key) -> Option<(Key, &Part)> {
        self.routes.get(&key).map(|(owner, part)| (*owner, part))
    }
    /// access::read with virtual rows appended after their parent nodes.
    pub fn read<'a>(
        &mut self,
        tree: &'a Tree,
        clock: &Clock,
        title: &'a str,
        focus: Option<NodeId>,
        flow: crate::layout::Flow,
    ) -> (Vec<Node<'a>>, Option<Key>) {
        self.begin();
        let (mut nodes, mut focused) = access::read(tree, clock, title, focus);
        let scale = tree.scale();
        for index in 0..nodes.len() {
            let owner = nodes[index].key;
            let id = NodeId::of(owner);
            let at = Where {
                clock,
                scale,
                rect: tree.rect(id),
                flow,
            };
            let clip = nodes[index].shown;
            if let Some(list) = tree.get::<List>(id) {
                let v = list.view(at);
                let bar = &list.bars.borrow()[0];
                nodes[index].scroll = scroll(bar.extents(), bar.offset(clock));
                let body = pixels(v.body, scale).common(clip);
                let header = Pixels::new(body.x, clip.y, body.w, clip.h);
                for (j, (col, &head)) in list.columns.iter().zip(&v.heads).enumerate() {
                    let key = self.key(owner, Part::Heading(j));
                    let mut said = Said::new(Role::Text, &col.title);
                    said.press = Some(Press);
                    nodes.push(node(key, owner, said, pixels(head, scale), header))
                }
                if list.wait.waiting() {
                    continue;
                }
                for (i, row) in list.rows.iter().enumerate() {
                    let key = self.key(owner, Part::Row(row.key.clone()));
                    let selected = list.selected == Some(i);
                    if selected && focus == Some(id) {
                        focused = Some(key)
                    }
                    let mut said = choice(row.first(), selected);
                    said.ready = nodes[index].said.ready;
                    said.press = Some(Press);
                    let visible = v.rows().contains(&i);
                    let bounds = |r| {
                        if visible {
                            pixels(v.cell(i, r), scale)
                        } else {
                            Pixels::default()
                        }
                    };
                    nodes.push(node(key, owner, said, bounds(v.body), body));
                    for (j, (col, &head)) in list.columns.iter().zip(&v.heads).enumerate() {
                        let mut said =
                            Said::new(Role::Text, row.cells.get(j).map_or("", String::as_str));
                        said.help = col.title.as_str().into();
                        if col.switch
                            && let Some(on) = row.switch
                        {
                            said.role = Role::Switch;
                            said.name = col.title.as_str().into();
                            said.help = row.first().into();
                            said.checked = Some(if on { Checked::On } else { Checked::Off });
                            if !list.switches[&row.key].touch().is_ready() {
                                said.ready = Ready::No
                            }
                        }
                        let cell = self.key(owner, Part::Cell(row.key.clone(), j));
                        nodes.push(node(cell, key, said, bounds(head), body));
                    }
                }
            } else if let Some(menu) = tree.get::<Menu>(id) {
                for (i, (item, r)) in menu
                    .items()
                    .iter()
                    .zip(menu.rows(at.rect, scale))
                    .enumerate()
                {
                    let mut said = Said::new(
                        if item.is_rule() {
                            Role::Separator
                        } else {
                            Role::MenuItem
                        },
                        &item.label,
                    );
                    said.help = item.shortcut.as_str().into();
                    if item.usable() {
                        said.focus = Focus::Can;
                        said.press = Some(Press)
                    } else if !item.is_rule() {
                        said.ready = Ready::No
                    }
                    if item.marked {
                        said.checked = Some(Checked::On)
                    }
                    if !item.children.is_empty() {
                        said.opened = Some(if menu.child() == Some(i) {
                            Opened::Open
                        } else {
                            Opened::Closed
                        })
                    }
                    let key = self.key(owner, Part::Item(i));
                    if menu.current() == Some(i) {
                        focused = Some(key)
                    }
                    nodes.push(node(key, owner, said, pixels(r, scale), clip))
                }
            }
        }
        self.old.clear();
        (nodes, focused)
    }
    /// Separate provider for the no-activate list window. Pass the origin
    /// of the card inside its shadow, in device pixels.
    pub fn choices<'a>(
        &mut self,
        c: &'a Combo,
        clock: &Clock,
        origin: (i32, i32),
    ) -> (Vec<Node<'a>>, Option<Key>) {
        self.begin();
        let Some(d) = c.position().filter(|_| c.is_open()) else {
            return (vec![], None);
        };
        let root = Key(0);
        let place = |r| {
            let mut p = pixels(r, d.scale);
            p.x += origin.0;
            p.y += origin.1;
            p
        };
        let at = Pixels::new(origin.0, origin.1, d.card.w, d.card.h);
        let clip = place(d.column);
        let offset = c.offset(clock);
        let mut nodes = vec![Node {
            key: root,
            parent: None,
            at,
            shown: at,
            said: Said::new(Role::List, c.name()),
            scroll: scroll(
                Extents {
                    viewport: clip.h,
                    extent: c.items().len() as i32 * d.pitch - (d.pitch - d.pill),
                },
                offset,
            ),
        }];
        let mut focused = None;
        for (i, text) in c.items().iter().enumerate() {
            let key = self.key(root, Part::Item(i));
            if i == c.highlight() {
                focused = Some(key)
            }
            nodes.push(node(
                key,
                root,
                choice(text, c.selected() == Some(i)),
                place(d.item(i, offset)),
                clip,
            ))
        }
        self.old.clear();
        (nodes, focused)
    }
}
impl List {
    /// Use the stable row key again on delivery. A refresh since the request
    /// must never direct it to whoever now occupies the old row.
    pub fn perform(&mut self, at: Where<'_>, part: Option<&Part>, act: Act) -> Option<Event> {
        if !self.touch.is_ready() || self.wait.waiting() {
            return None;
        }
        let v = self.view(at);
        let (key, column) = match part {
            Some(Part::Heading(j)) if act == Act::Press && *j < self.columns.len() => {
                return Some(Event::Heading(*j));
            }
            Some(Part::Row(k)) => (k, None),
            Some(Part::Cell(k, c)) => (k, Some(*c)),
            None => {
                let b = &mut self.bars.get_mut()[0];
                let e = b.extents();
                let step = |n| match n {
                    Step::LineOn => v.step,
                    Step::LineBack => -v.step,
                    Step::PageBack => -e.page(v.step),
                    Step::PageOn => e.page(v.step),
                };
                let target = match act {
                    Act::ScrollTo(to) => (to.clamp(0., 1.) * f64::from(e.range())).round() as i32,
                    Act::ScrollBy(n) => b.target() + step(n),
                    _ => return None,
                };
                b.go(at.clock, target);
                return None;
            }
            _ => return None,
        };
        let i = self.rows.iter().position(|r| &r.key == key)?;
        self.show(at, i);
        if let Some(j) = column {
            let head = v.heads.get(j)?;
            let b = &mut self.bars.get_mut()[1];
            let dx = if at.flow == crate::layout::Flow::LeftToRight {
                head.x - v.body.x
            } else {
                v.body.end_x() - head.end_x()
            };
            let start = b.offset(at.clock) + (dx * at.scale).round() as i32;
            b.jump(b.extents().reveal(
                b.target(),
                start,
                start + (head.w * at.scale).round() as i32,
                0,
            ));
        }
        match act {
            Act::Choose | Act::Focus => self.choose(at, i),
            Act::Press => Some(Event::Open(key.clone())),
            Act::Toggle
                if column.is_some_and(|j| self.columns[j].switch)
                    && self.switches.get(key)?.touch().is_ready() =>
            {
                Some(Event::Toggle(key.clone()))
            }
            _ => None,
        }
    }
}
