use super::*;
use crate::actions::{PRESETS, TIERS, default_tier, tier};
use car_platform::ui::{
    Pixels, Point, Rect,
    window::{Pointer, Press},
};
use car_ui::{
    controls::{Input, Where},
    menu::{self, Item, Menu, Metrics, Reply},
    tree::Paint,
};

#[derive(Default)]
pub(super) struct Popup {
    levels: Vec<(Menu, Rect)>,
    commands: Vec<Action>,
    pub target: Option<Map>,
    reach: f32,
    still: Option<(u8, i32)>,
    closed: Option<u8>,
}
impl Widget for Popup {
    fn overhang(&self) -> f32 {
        self.reach
    }
    fn paint(&self, p: &Paint<'_, '_>, _: Rect) {
        for (menu, rect) in &self.levels {
            let (alpha, rise) = self
                .still
                .unwrap_or_else(|| menu.frame(p.clock, p.painter.scale()));
            let alpha = self.closed.unwrap_or(alpha);
            if alpha > 0 {
                p.painter.faded(alpha as f32 / 255., |painter| {
                    menu.paint(
                        &Paint { painter, ..*p },
                        rect.moved(0., rise as f32 / p.painter.scale()),
                    )
                });
            }
        }
    }
}
fn entries(w: &Words<'_>, r: &Map, commands: &mut Vec<Action>) -> Vec<Item> {
    let idle = !w.data.busy.waiting();
    let mut item = |label: String, action: Action| {
        let mut i = Item::new(&label, Some(menu::Action::Command(commands.len() as u32)));
        commands.push(action);
        i.enabled = idle && action.offered(Some(r), true, w.data.now);
        i
    };
    let mut postpone = Item::new(&w.s("menu.postpone"), None);
    postpone.enabled = idle && actions::waiting(r);
    for p in PRESETS {
        postpone
            .children
            .push(item(w.s(&format!("postpone.{p}")), Action::Postpone(p)))
    }
    postpone.children.push(Item::rule());
    postpone
        .children
        .push(item(w.s("menu.unpostpone"), Action::Unpostpone));
    let mut tiers = Item::new(&w.s("menu.tier"), None);
    tiers.enabled = idle && !yes(r, "terminal");
    for name in std::iter::once(None).chain(TIERS.map(Some)) {
        let label = name.map_or_else(
            || w.field("choice.tier_default", "tier", tier(w, default_tier(w.data))),
            |t| tier(w, t),
        );
        let mut entry = item(label, Action::Tier(name));
        entry.marked = text(r, "tier") == name;
        tiers.children.push(entry)
    }
    let worded = yes(r, "once_words");
    let mut result = vec![
        postpone,
        item(w.s("action.continue"), Action::Release),
        Item::rule(),
        tiers,
        item(w.s("menu.project_always"), Action::Project(true)),
        item(w.s("menu.project_never"), Action::Project(false)),
        Item::rule(),
        item(w.s("menu.conversation_message"), Action::Message),
        item(
            w.s(if worded {
                "menu.once_words_change"
            } else {
                "menu.once_words_add"
            }),
            Action::Once,
        ),
    ];
    if worded {
        result.push(item(w.s("menu.once_words_remove"), Action::Remove))
    }
    result
}
impl Popup {
    fn level(
        v: &View<'_>,
        items: Vec<Item>,
        anchor: Rect,
        parent: bool,
        keyboard: bool,
    ) -> (Menu, Rect) {
        let s = v.room.scale;
        let px = |x: f32| (x * s).round_ties_even() as i32;
        let name = v.word("nav.pending");
        let line = v
            .measure
            .measure
            .font_height(Role::Body.style(v.measure.text));
        let mut menu = Menu::new(
            name,
            items,
            Metrics {
                line,
                separator: 7.,
                check: 24.,
                arrow: 16.,
                shortcut: 0.,
            },
        );
        let width = menu.widths(&v.measure).ideal;
        let size = (px(width), px(menu.height(&v.measure, width)));
        let area = Pixels::new(0, 0, v.room.width, v.room.height);
        let anchor = Pixels::new(px(anchor.x), px(anchor.y), px(anchor.w), px(anchor.h));
        let p = if parent {
            menu.beside(area, anchor, size, v.room.flow, s)
        } else {
            // WindowRender.RenderMenuPlace tries the right of the pointer
            // first in either language. Live menus keep their reading order.
            let side = if v.data.still_shift.is_some() {
                car_ui::layout::Flow::LeftToRight
            } else {
                v.room.flow
            };
            menu::place(area, anchor, size, None, side, s)
        };
        menu.show(v.clock, keyboard);
        (
            menu,
            Rect::new(
                p.x as f32 / s,
                p.y as f32 / s,
                p.w as f32 / s,
                p.h as f32 / s,
            ),
        )
    }
    pub fn open(v: &View<'_>, r: &Map, p: Point, keys: bool) -> Self {
        let mut commands = Vec::new();
        let entries = entries(
            &Words {
                locale: v.locale,
                data: v.data,
            },
            r,
            &mut commands,
        );
        let level = Self::level(v, entries, Rect::new(p.x, p.y, 0., 0.), false, keys);
        Self {
            levels: vec![level],
            commands,
            target: Some(r.clone()),
            reach: v.room.height.max(v.room.width) as f32 / v.room.scale,
            ..Default::default()
        }
    }
    pub fn opening(&mut self, s: f32, ms: Option<f64>) {
        use car_ui::clock::{Clock, Motion, TRANSITION};
        let clock = Clock::new(Motion::All);
        if let Some((menu, _)) = self.levels.first_mut() {
            menu.show(&clock, false);
            clock.tick(ms.filter(|v| *v >= 0.).map_or(TRANSITION, |t| {
                std::time::Duration::from_secs_f64(t.min(1000.) / 1000.)
            }));
            self.still = Some(menu.frame(&clock, s));
        }
    }
    pub fn closing(&mut self, ms: f64) -> bool {
        let Some((alpha, _)) = self.still else {
            return false;
        };
        let part = (ms / car_ui::clock::PRESS.as_millis() as f64).clamp(0., 1.);
        self.closed =
            Some((f64::from(alpha) * (1. - car_brand::motion::ease(part))).round_ties_even() as u8);
        true
    }
    pub fn item(&self, i: usize, s: f32) -> Option<Pixels> {
        let (menu, r) = self.levels.first()?;
        if menu.items().get(i)?.is_rule() {
            return None;
        }
        let row = menu.rows(*r, s).nth(i)?;
        let px = |x: f32| (x * s).round_ties_even() as i32;
        Some(Pixels::new(px(row.x), px(row.y), px(row.w), px(row.h)))
    }
    pub fn due(&self, v: &View<'_>) -> bool {
        self.target.is_some()
            && self
                .levels
                .first()
                .and_then(|(menu, _)| menu.deadline())
                .is_some_and(|t| t <= v.clock.now())
    }
    pub fn close(&mut self, v: &View<'_>) {
        for (m, _) in &mut self.levels {
            m.close(v.clock);
        }
        self.target = None;
    }
    pub fn highlight(&mut self, v: &View<'_>, index: usize) {
        let Some((m, r)) = self.levels.first() else {
            return;
        };
        let Some(p) = m.rows(*r, v.room.scale).nth(index).map(|r| r.centre()) else {
            return;
        };
        self.route(v, &Event::Pointer(Pointer::Moved(p)));
    }
    pub fn route(&mut self, v: &View<'_>, e: &Event) -> (bool, Option<Action>) {
        if self.target.is_none() {
            return (false, None);
        }
        let input = match *e {
            Event::Pointer(Pointer::Moved(p)) => Input::Move(p),
            Event::Pointer(Pointer::Down {
                at: p,
                press: Press::Left,
                ..
            }) => Input::Down(p),
            Event::Pointer(Pointer::Up {
                at: p,
                press: Press::Left,
            }) => Input::Up(p),
            Event::Pointer(Pointer::Down { .. }) | Event::Focus(false) | Event::Uncaptured => {
                self.close(v);
                return (true, None);
            }
            Event::Pointer(Pointer::Left) => Input::Leave,
            Event::Key(k) if k.down => {
                if matches!(k.code, 18 | 121) {
                    self.close(v);
                    return (true, None);
                }
                let Some(key) = table::key_code(k.code) else {
                    return (true, None);
                };
                Input::KeyDown(key)
            }
            Event::Text(_) | Event::SystemChar(_) | Event::Beat => Input::Held,
            Event::Key(_) | Event::Menu(_) | Event::Pointer(_) => return (true, None),
            _ => return (false, None),
        };
        let level = match input {
            Input::Move(p) | Input::Down(p) | Input::Up(p) => {
                let hit = self.levels.iter().rposition(|(_, r)| r.contains(p));
                if hit.is_none() && matches!(input, Input::Down(_)) {
                    self.close(v);
                    return (true, None);
                }
                hit.unwrap_or(0)
            }
            Input::Held if matches!(e, Event::Beat) => 0,
            _ => self.levels.len() - 1,
        };
        let (menu, rect) = &mut self.levels[level];
        let at = Where {
            rect: *rect,
            clock: v.clock,
            flow: v.room.flow,
            scale: v.room.scale,
        };
        let reply = match *e {
            Event::Text(c) | Event::SystemChar(c) => menu.mnemonic(v.clock, c),
            _ => menu.handle(at, input),
        };
        match reply {
            Reply::Child(i) => {
                let mut anchor = menu.rows(*rect, at.scale).nth(i).unwrap();
                anchor.x = rect.x;
                anchor.w = rect.w;
                let child = Self::level(
                    v,
                    menu.items()[i].children.clone(),
                    anchor,
                    true,
                    matches!(e, Event::Key(_) | Event::Text(_)),
                );
                self.levels.truncate(level + 1);
                self.levels.push(child)
            }
            Reply::Close if level > 0 => {
                self.levels.pop();
                self.levels[0].0.child_closed()
            }
            Reply::Close => self.close(v),
            Reply::Run(menu::Action::Command(i)) => {
                return (true, self.commands.get(i as usize).copied());
            }
            Reply::Changed if level == 0 && menu.child().is_none() => self.levels.truncate(1),
            _ => {}
        }
        (true, None)
    }
}
#[cfg(test)]
#[test]
fn branches_follow_the_record() {
    let d = Data::new();
    let w = Words {
        locale: "en",
        data: &d,
    };
    let r=car_machine::json::from_str(r#"{"interruption_id":"a","thread_id":"b","code":"scheduled","once_words":true,"tier":"ask_first"}"#).unwrap().into_object().unwrap();
    let mut actions = vec![];
    let items = entries(&w, &r, &mut actions);
    assert_eq!(items.len(), 10);
    assert!(items[0].children[4].is_rule() && !items[0].children[5].enabled);
    assert!(items[3].children[3].marked);
    assert_eq!(items[7].label, w.s("menu.conversation_message"));
    assert_eq!(actions.last(), Some(&Action::Remove));
}
