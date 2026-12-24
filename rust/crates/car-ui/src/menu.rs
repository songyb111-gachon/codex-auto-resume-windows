//! SoftMenu, SoftMenuDrop and SoftMenuRenderer. Each level is a separate
//! combo::layer. The host keeps the parent laid while its child has input.
use crate::{
    access::{self, Said},
    clock::{Clock, Glide, PRESS, TRANSITION},
    combo::{GAP, PAD},
    controls::{
        Input, Key, exact,
        words::{Margin, Words},
    },
    edit,
    layout::{Flow, Measuring, Widths},
    paint::Body,
    theme::{Corner, Recipe, Role, Token},
    tree::{Paint, Widget},
};
use car_platform::ui::{Pixels, Point, Rect, painter::Stroke, text::Align};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Edit(edit::Action),
    Command(u32),
}
#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub shortcut: String,
    pub enabled: bool,
    pub marked: bool,
    pub action: Option<Action>,
    pub children: Vec<Item>,
    mnemonic: Option<char>,
    start: usize,
}
impl Item {
    pub fn new(text: &str, action: Option<Action>) -> Self {
        let mut label = String::new();
        let mut mnemonic = None;
        let mut start = 0;
        let mut chars = text.chars();
        while let Some(mut c) = chars.next() {
            if c == '&' {
                let Some(next) = chars.next() else { break };
                c = next;
                if c != '&' && mnemonic.is_none() {
                    mnemonic = Some(c);
                    start = label.encode_utf16().count();
                }
            }
            label.push(c)
        }
        Self {
            label,
            action,
            mnemonic,
            start,
            enabled: true,
            marked: false,
            shortcut: String::new(),
            children: vec![],
        }
    }
    pub fn rule() -> Self {
        Self::new("", None)
    }
    pub fn is_rule(&self) -> bool {
        self.label.is_empty() && self.action.is_none() && self.children.is_empty()
    }
    pub fn usable(&self) -> bool {
        self.enabled && (self.action.is_some() || !self.children.is_empty())
    }
}
pub fn editor(entries: [edit::Entry; 6]) -> Vec<Item> {
    let mut items = Vec::new();
    for entry in entries {
        if entry.rule_before {
            items.push(Item::rule())
        }
        let mut item = Item::new(&entry.label, Some(Action::Edit(entry.action)));
        item.enabled = entry.enabled;
        item.shortcut = entry.shortcut;
        items.push(item)
    }
    items
}
/// Dimensions supplied by the host's ToolStrip measurements or tray plan,
/// in DIPs. The text height excludes the item's own padding.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub line: f32,
    pub separator: f32,
    pub check: f32,
    pub arrow: f32,
    pub shortcut: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    Pass,
    Changed,
    Child(usize),
    Close,
    Run(Action),
}
pub struct Menu {
    pub cues: bool,
    name: String,
    items: Vec<Item>,
    metrics: Metrics,
    current: Option<usize>,
    held: Option<usize>,
    child: Option<usize>,
    open: bool,
    alpha: Glide<f32>,
}
impl Menu {
    pub fn new(name: impl Into<String>, items: Vec<Item>, metrics: Metrics) -> Self {
        Self {
            cues: false,
            name: name.into(),
            items,
            metrics,
            current: None,
            held: None,
            child: None,
            open: false,
            alpha: Glide::at(0.),
        }
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn current(&self) -> Option<usize> {
        self.current
    }
    pub fn child(&self) -> Option<usize> {
        self.child
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn show(&mut self, clock: &Clock, keyboard: bool) {
        self.cues = keyboard;
        self.open = true;
        self.held = None;
        self.child = None;
        self.current = None;
        if keyboard {
            self.walk(true)
        }
        self.alpha.jump(0.);
        self.alpha.go(clock, 1., TRANSITION)
    }
    pub fn close(&mut self, clock: &Clock) -> Reply {
        if !self.open {
            return Reply::Pass;
        }
        self.open = false;
        self.child = None;
        self.held = None;
        self.alpha.go(clock, 0., PRESS);
        Reply::Close
    }
    pub fn frame(&self, clock: &Clock, scale: f32) -> (u8, i32) {
        let a = self.alpha.value(clock);
        (
            (255. * a).round_ties_even() as u8,
            if self.open {
                ((GAP * scale).round_ties_even() * (1. - a)).round_ties_even() as i32
            } else {
                0
            },
        )
    }
    pub fn child_closed(&mut self) {
        self.child = None
    }
    pub fn perform(&mut self, clock: &Clock, i: usize, act: access::Act) -> Reply {
        use access::Act;
        if !self.open || !self.items.get(i).is_some_and(Item::usable) {
            return Reply::Pass;
        }
        match act {
            Act::Press | Act::Toggle | Act::Choose | Act::Open => self.choose(clock, i),
            Act::Focus => {
                self.current = Some(i);
                Reply::Changed
            }
            Act::Close if self.child == Some(i) => {
                self.child_closed();
                Reply::Changed
            }
            _ => Reply::Pass,
        }
    }
    fn walk(&mut self, forward: bool) {
        let n = self.items.len();
        for step in 1..=n {
            let i = if forward {
                (self.current.unwrap_or(n - 1) + step) % n
            } else {
                (self.current.unwrap_or(0) + n - step) % n
            };
            if self.items[i].usable() {
                self.current = Some(i);
                self.child = None;
                break;
            }
        }
    }
    pub fn choose(&mut self, clock: &Clock, i: usize) -> Reply {
        if !self.open || !self.items.get(i).is_some_and(Item::usable) {
            return Reply::Pass;
        }
        self.current = Some(i);
        if !self.items[i].children.is_empty() {
            self.child = Some(i);
            return Reply::Child(i);
        }
        let action = self.items[i].action.unwrap();
        self.close(clock);
        Reply::Run(action)
    }
    pub fn mnemonic(&mut self, clock: &Clock, c: char) -> Reply {
        if !self.open {
            return Reply::Pass;
        }
        let hits: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                (item.usable()
                    && item
                        .mnemonic
                        .is_some_and(|ch| ch.to_lowercase().eq(c.to_lowercase())))
                .then_some(i)
            })
            .collect();
        match hits.as_slice() {
            [] => Reply::Pass,
            [only] => self.choose(clock, *only),
            _ => {
                self.current = Some(
                    hits.iter()
                        .copied()
                        .find(|&i| self.current.is_none_or(|at| i > at))
                        .unwrap_or(hits[0]),
                );
                self.child = None;
                Reply::Changed
            }
        }
    }
    pub fn handle(&mut self, at: crate::controls::Where<'_>, input: Input) -> Reply {
        if !self.open {
            return Reply::Pass;
        }
        let clock = at.clock;
        if matches!(input, Input::KeyDown(_) | Input::Cues) {
            self.cues = true
        }
        match input {
            Input::Lost | Input::Blur | Input::KeyDown(Key::Escape) => return self.close(clock),
            Input::KeyDown(k @ (Key::Up | Key::Down | Key::Home | Key::End)) => {
                if matches!(k, Key::Home | Key::End) {
                    self.current = None
                }
                self.walk(matches!(k, Key::Down | Key::Home))
            }
            Input::KeyDown(k @ (Key::Left | Key::Right)) => {
                if (k == Key::Right) != (at.flow == Flow::LeftToRight) {
                    return self.close(clock);
                }
                if let Some(i) = self.current
                    && !self.items[i].children.is_empty()
                {
                    return self.choose(clock, i);
                }
            }
            Input::KeyDown(Key::Enter | Key::Space) => {
                if let Some(i) = self.current {
                    return self.choose(clock, i);
                }
            }
            Input::Down(p) | Input::Move(p) | Input::Up(p) => {
                if matches!(input, Input::Down(_)) && !at.rect.contains(p) {
                    return self.close(clock);
                }
                let i = self
                    .rows(at.rect, at.scale)
                    .position(|r| r.contains(p))
                    .filter(|&i| self.items[i].usable());
                if i != self.current {
                    self.child = None
                }
                self.current = i;
                if matches!(input, Input::Down(_)) {
                    self.held = i
                }
                if matches!(input, Input::Up(_))
                    && self.held.take() == i
                    && let Some(i) = i
                {
                    return self.choose(clock, i);
                }
                if matches!(input, Input::Move(_))
                    && let Some(i) = i
                    && !self.items[i].children.is_empty()
                    && self.child != Some(i)
                {
                    return self.choose(clock, i);
                }
            }
            Input::Leave if self.child.is_none() => self.current = None,
            _ => return Reply::Pass,
        }
        Reply::Changed
    }
    pub fn rows(&self, r: Rect, s: f32) -> impl Iterator<Item = Rect> + '_ {
        let pad = exact(GAP, s);
        let mut y = r.y + pad;
        self.items.iter().map(move |item| {
            let (h, m) = if item.is_rule() {
                (exact(self.metrics.separator, s), 0.)
            } else {
                (exact(self.metrics.line, s) + 2. * pad, exact(1., s))
            };
            let row = Rect::new(r.x + pad, y + m, (r.w - 2. * pad).max(0.), h);
            y += h + 2. * m;
            row
        })
    }
}
/// Anchor at the pointer, or at an item in the parent. Flip before
/// clamping. The shadow alone may extend outside the work area.
pub fn place(
    area: Pixels,
    anchor: Pixels,
    size: (i32, i32),
    parent: Option<Pixels>,
    flow: Flow,
    s: f32,
) -> Pixels {
    let (w, h) = (size.0.min(area.w), size.1.min(area.h));
    let gap = (2. * s).round_ties_even() as i32;
    let pad = if parent.is_some() {
        (GAP * s).round_ties_even() as i32
    } else {
        0
    };
    let (a, b) = parent.map_or((anchor.x - w, anchor.x), |p| {
        (p.x - gap - w, p.x + p.w + gap)
    });
    let x = if flow == Flow::RightToLeft {
        if a >= area.x { a } else { b }
    } else if b + w <= area.x + area.w {
        b
    } else {
        a
    };
    let y = if anchor.y - pad + h <= area.y + area.h {
        anchor.y - pad
    } else {
        anchor.y + anchor.h + pad - h
    };
    Pixels::new(
        x.clamp(area.x, area.x + area.w - w),
        y.clamp(area.y, area.y + area.h - h),
        w,
        h,
    )
}
fn words(label: &str, align: Align) -> Words {
    Words::new(label, Role::Body, align, Margin::Kept)
}
impl Widget for Menu {
    fn name(&self) -> &str {
        &self.name
    }
    fn said(&self) -> Said<'_> {
        Said::new(access::Role::Menu, &self.name)
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        let fixed = self.metrics.check
            + self.metrics.arrow
            + self.metrics.shortcut
            + 2. * exact(GAP, m.scale);
        let ideal = self
            .items
            .iter()
            .map(|i| words(&i.label, Align::Start).line(m, Role::Body).width + fixed)
            .fold(fixed, f32::max);
        Widths {
            least: fixed,
            ideal,
        }
    }
    fn height(&self, m: &Measuring<'_>, _: f32) -> f32 {
        let pad = exact(GAP, m.scale);
        2. * pad
            + self
                .items
                .iter()
                .map(|i| {
                    if i.is_rule() {
                        exact(self.metrics.separator, m.scale)
                    } else {
                        exact(self.metrics.line, m.scale) + 2. * (pad + exact(1., m.scale))
                    }
                })
                .sum::<f32>()
    }
    fn overhang(&self) -> f32 {
        crate::controls::LIFT
    }
    fn paint(&self, w: &Paint<'_, '_>, r: Rect) {
        let p = w.painter;
        let s = p.scale();
        let c = |t| w.skin.colour(t);
        let hc = w.skin.theme().is_contrast();
        w.skin.card(p, r);
        for (i, (item, row)) in self.items.iter().zip(self.rows(r, s)).enumerate() {
            if item.is_rule() {
                let inset = exact(PAD, s);
                p.fill(
                    Rect::new(
                        row.x + inset,
                        row.y + crate::controls::middle(row.h, 0., s),
                        (row.w - 2. * inset).max(0.),
                        s.floor() / s,
                    ),
                    c(Token::Line),
                );
                continue;
            }
            let hot = self.current == Some(i) && item.usable();
            if hot {
                w.skin.body(
                    p,
                    row,
                    Body {
                        corner: Corner::Small,
                        fill: c(if hc { Token::Accent } else { Token::Raised }),
                        edge: c(Token::Line),
                        depth: Some(Recipe::Control),
                    },
                );
            }
            let ink = if !item.enabled {
                c(if hc { Token::Muted } else { Token::Secondary })
            } else if hc && hot {
                c(Token::OnAccent)
            } else {
                c(Token::Ink)
            };
            let at = |x, width: f32| {
                w.flow
                    .place(Rect::new(x, 0., width.max(0.), row.h), row.w)
                    .moved(row.x, row.y)
            };
            let Metrics {
                check,
                arrow,
                shortcut,
                ..
            } = self.metrics;
            if item.marked {
                let diameter = exact(6., s).max(crate::controls::middle(row.h.min(check), 0., s));
                p.fill_circle(
                    at(0., check).centre(),
                    diameter / 2.,
                    if item.enabled && !(hc && hot) {
                        c(Token::Accent)
                    } else {
                        ink
                    },
                );
            }
            let end = row.w - arrow - shortcut;
            let label = words(&item.label, Align::Start);
            let room = at(check, end - check);
            label.draw_line(w, room, Role::Body, ink);
            if self.cues
                && let Some(c) = item.mnemonic
            {
                use car_platform::ui::text::{Fit, Setting};
                let line = Setting::line(Role::Body.style(w.text));
                if let Ok(one) = w.setter.paragraph(&item.label, &line) {
                    let (a, b) = label.margins(one.extent().height, s);
                    let setting = Setting {
                        fit: Fit::Ellipsis,
                        ..label.setting(w.text, room.w - a - b)
                    };
                    if let Ok(text) = w.setter.paragraph(&item.label, &setting)
                        && !text.is_cut()
                        && let Ok(boxes) = text.boxes(item.start..item.start + c.len_utf16())
                    {
                        let top = room.y + (room.h - text.extent().height) / 2.;
                        let thin = crate::theme::hairline(s);
                        for part in boxes {
                            p.fill(
                                Rect::new(
                                    room.x + a + part.x,
                                    top + part.end_y() - thin,
                                    part.w,
                                    thin,
                                ),
                                ink,
                            );
                        }
                    }
                }
            }
            if !item.shortcut.is_empty() {
                words(&item.shortcut, Align::End).draw_line(w, at(end, shortcut), Role::Body, ink)
            }
            if !item.children.is_empty() {
                let mid = at(row.w - arrow, arrow).centre();
                let dx = if w.flow == Flow::LeftToRight {
                    1.75
                } else {
                    -1.75
                };
                for dy in [-3.5, 3.5] {
                    p.line(
                        Point::new(mid.x - dx, mid.y + dy),
                        Point::new(mid.x + dx, mid.y),
                        ink,
                        Stroke {
                            width: 1.5,
                            round: true,
                        },
                    );
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clock::Motion, controls::Where};
    fn menu(items: Vec<Item>) -> Menu {
        Menu::new(
            "Menu",
            items,
            Metrics {
                line: 16.,
                check: 16.,
                separator: 6.,
                arrow: 12.,
                shortcut: 55.,
            },
        )
    }
    #[test]
    fn children_mnemonics_and_closing() {
        let clock = Clock::new(Motion::All);
        let at = Where {
            clock: &clock,
            rect: Rect::new(0., 0., 100., 100.),
            flow: Flow::RightToLeft,
            scale: 1.,
        };
        let mut off = Item::new("&Disabled", Some(Action::Command(1)));
        off.enabled = false;
        let mut sub = Item::new("&More", None);
        sub.children
            .push(Item::new("Item", Some(Action::Command(2))));
        let mut m = menu(vec![
            off,
            Item::rule(),
            sub,
            Item::new("A && &B", Some(Action::Command(3))),
        ]);
        // SoftMenu.cs:260-262,429-444,479. First top is 4+1 and text gets 4 per side.
        assert_eq!(
            m.rows(at.rect, 1.).next().unwrap(),
            Rect::new(4., 5., 92., 24.)
        );
        m.show(&clock, true);
        assert_eq!(m.current(), Some(2));
        assert_eq!(m.frame(&clock, 1.5), (0, 6));
        assert_eq!(m.handle(at, Input::KeyDown(Key::Left)), Reply::Child(2));
        m.child_closed();
        assert_eq!(m.mnemonic(&clock, 'd'), Reply::Pass);
        assert_eq!(m.mnemonic(&clock, 'b'), Reply::Run(Action::Command(3)));
        assert_eq!(m.mnemonic(&clock, 'b'), Reply::Pass);
        for input in [
            Input::Blur,
            Input::Down(Point::new(-1., 1.)),
            Input::KeyDown(Key::Escape),
        ] {
            m.show(&clock, false);
            assert_eq!(m.handle(at, input), Reply::Close)
        }
    }
    #[test]
    fn editors_entries_keep_their_own_actions_rules_and_shortcuts() {
        let entries = std::array::from_fn(|i| edit::Entry {
            label: "&Copy".into(),
            shortcut: "Ctrl+C".into(),
            enabled: i == 2,
            rule_before: i == 1 || i == 5,
            action: edit::Action::Copy,
        });
        let clock = Clock::new(Motion::Nothing);
        let mut m = menu(editor(entries));
        m.show(&clock, true);
        assert_eq!(m.items().len(), 8);
        assert_eq!(m.items()[3].shortcut, "Ctrl+C");
        assert_eq!(
            m.mnemonic(&clock, 'C'),
            Reply::Run(Action::Edit(edit::Action::Copy))
        )
    }
}
