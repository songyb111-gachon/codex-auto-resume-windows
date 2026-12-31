//! The other PCs as a list whose headings order it. They are only looked at: a heading is all that can be pressed.
use super::*;
use car_platform::ui::{
    popup::compare,
    window::{Key as Stroke, Press},
};
use car_ui::{
    access::Act,
    controls::{By, Control, Focus, Input},
    layout::Widths,
    list::{
        Event as Hit, fit,
        order::{Order, known, press, turned},
        providers::Part,
    },
    scroll::GUTTER,
    tree::Widget,
};

pub const LIST: Key = "other.pcs";
/// What the arrow takes of a heading, and the room beside its words.
const ARROW: f32 = 13.;
const BESIDE: f32 = 14.;

/// What a PC is said to be, the one that needs a look most first.
pub fn standing(r: &Map) -> usize {
    match (get(r, "seen"), get(r, "watcher"), get(r, "recovery")) {
        ("old", ..) => 0,
        ("quiet", ..) => 1,
        (_, "stopped", _) => 2,
        (.., "paused") => 3,
        (.., "observe_only") => 4,
        _ => 5,
    }
}
fn stamp(r: &Map, key: &str) -> Option<f64> {
    Some(number(r, key)).filter(|at| *at > 0.)
}
impl Catalog {
    /// Each PC's row, as the folder has them or in the order asked for: by what a cell stands for, never by its words.
    pub fn peers(&self, w: &Words<'_>, m: &Map, order: Order) -> Vec<Row> {
        let mut rows: Vec<_> = maps(m, "peers").map(|r| (r, self.peer(w, r))).collect();
        let waiting = |r: &Map| (standing(r) > 0).then(|| int(r, "pending").into());
        let written = |r: &Map| stamp(r, "written_at").filter(|_| get(r, "seen") != "clock");
        let times = |a, b, down| known(a, b, down, f64::total_cmp);
        if let Some((column, down)) = order {
            rows.sort_by(|(a, _), (b, _)| match column {
                0 => turned(compare(w.locale, get(a, "alias"), get(b, "alias")), down),
                1 => turned(standing(a).cmp(&standing(b)), down),
                2 => times(waiting(a), waiting(b), down),
                3 => times(stamp(a, "next_check_at"), stamp(b, "next_check_at"), down),
                _ => times(written(a), written(b), down),
            });
        }
        rows.into_iter().map(|(_, row)| row).collect()
    }
}
#[derive(Default)]
pub struct Table {
    pub order: Order,
    /// The list was made anew, and has neither its place nor its headings' room yet.
    pub fresh: bool,
    held: bool,
    /// The keyboard comes with the pointer, which needs no ring to be found.
    clicked: bool,
    heading: Option<usize>,
    top: Option<String>,
    width: f32,
}
/// Today's columns, but for a heading that would not hold its words and the arrow there.
fn make_room(l: &mut List, m: car_ui::layout::Measuring<'_>, width: f32) {
    let room = ((width - GUTTER) * m.scale) as i32;
    let needs: Vec<_> = l
        .columns
        .iter()
        .map(|c| {
            let Widths { ideal, .. } = Label::new(&c.title, Role::Body, Token::Ink)
                .one_line()
                .widths(&m);
            ideal + BESIDE + ARROW
        })
        .collect();
    for col in &mut l.columns {
        col.heading = 48.;
    }
    // A heading made wider takes from the others, which may then need more themselves.
    for _ in 0..needs.len() {
        let widths = fit(&l.columns, room, m.scale);
        for ((col, &need), width) in l.columns.iter_mut().zip(&needs).zip(widths) {
            if (width as f32) < need * m.scale {
                col.heading = need;
            }
        }
    }
}
impl Table {
    pub fn update(&mut self, v: &mut View<'_>) {
        let Some(id) = v.nodes.id(LIST) else { return };
        let pos = at(v, id);
        let focus = v.nodes.focused == Some(id);
        let m = v.measure;
        v.tree.change::<List>(id, |l| {
            let mut change = None;
            if pos.rect.h > 0. {
                if self.fresh || self.width != pos.rect.w {
                    self.width = pos.rect.w;
                    make_room(l, m, pos.rect.w);
                    change = Some(Change::Look);
                }
                if std::mem::take(&mut self.fresh)
                    && let Some(i) = l
                        .rows()
                        .iter()
                        .position(|r| Some(&r.key) == self.top.as_ref())
                {
                    l.set_first_row(pos, i as i32);
                }
                let first = l.first_row();
                let first = l.rows().get(first as usize).filter(|_| first > 0);
                self.top = first.map(|r| r.key.clone());
            }
            if (l.touch().press().focus() != Focus::Away) != focus {
                let told = if focus {
                    Input::Focus(By::Keyboard)
                } else {
                    Input::Blur
                };
                l.handle(pos, told);
                if focus && !self.clicked {
                    let i = l.heading_focus.or(self.heading).unwrap_or(0);
                    l.focus_heading(pos, i);
                }
                change = Some(Change::Look);
            }
            if focus {
                self.heading = l.heading_focus;
            }
            self.clicked = false;
            change
        });
    }
    fn sort(&mut self, c: &Catalog, m: &Map, v: &mut View<'_>, i: usize) {
        self.order = press(self.order, i);
        let w = Words {
            locale: v.locale,
            data: v.data,
        };
        let rows = c.peers(&w, m, self.order);
        let id = v.nodes.id(LIST).unwrap();
        let pos = at(v, id);
        v.tree.change::<List>(id, |l| {
            l.reorder(pos, self.order, rows);
            Some(Change::Look)
        });
    }
    pub fn access(&mut self, c: &Catalog, m: &Map, v: &mut View<'_>, act: Act, part: Option<Part>) {
        let Some(id) = v.nodes.id(LIST) else { return };
        let pos = at(v, id);
        match (&act, &part) {
            (Act::Press, Some(Part::Heading(i))) => self.sort(c, m, v, *i),
            (Act::Focus, Some(Part::Heading(_))) | (Act::ScrollTo(_) | Act::ScrollBy(_), None) => {
                v.tree.change::<List>(id, |l| {
                    l.perform(pos, part.as_ref(), act);
                    Some(Change::Look)
                });
            }
            _ => {}
        }
    }
    pub fn input(
        &mut self,
        c: &Catalog,
        m: &Map,
        v: &mut View<'_>,
        e: &Event,
        out: &mut Vec<Effect>,
    ) -> bool {
        let Some(id) = v.nodes.id(LIST) else {
            return false;
        };
        let pos = at(v, id);
        let focus = v.nodes.focused == Some(id);
        let mut used = true;
        let mut hit = None;
        v.tree.change::<List>(id, |l| {
            match *e {
                Event::Pointer(Pointer::Wheel {
                    at,
                    notches,
                    across,
                    ..
                }) if pos.rect.contains(at) => {
                    used = l.wheel(pos, (notches * 120.) as i32, Wheel::Lines(3), across);
                    return used.then_some(Change::Look);
                }
                Event::Pointer(Pointer::Down {
                    at,
                    press: Press::Left,
                    ..
                }) if pos.rect.contains(at) => {
                    self.clicked = true;
                    if at.y >= pos.rect.y + l.header {
                        used = false;
                        return None;
                    }
                    self.held = true;
                    out.push(Effect::Focus(LIST));
                    out.push(Effect::Capture(true));
                    l.handle(pos, Input::Down(at));
                }
                Event::Pointer(Pointer::Up {
                    at,
                    press: Press::Left,
                }) if self.held => {
                    self.held = false;
                    out.push(Effect::Capture(false));
                    hit = l.handle(pos, Input::Up(at)).event;
                    // The pointer rests on a row no more than before.
                    l.handle(pos, Input::Leave);
                }
                Event::Focus(false) | Event::Uncaptured if self.held => {
                    self.held = false;
                    used = false;
                    l.handle(pos, Input::Lost);
                }
                Event::Key(k) if focus => match heading_key(l, pos, k) {
                    Some(event) => hit = event,
                    None => used = false,
                },
                Event::Text(_) if focus && l.heading_focus.is_some() => return None,
                _ => {
                    used = false;
                    return None;
                }
            }
            Some(Change::Look)
        });
        if let Some(Hit::Heading(i)) = hit {
            self.sort(c, m, v, i);
        }
        used
    }
}
/// No row can be walked to, so Tab goes on from the headings to what follows the list.
fn heading_key(l: &mut List, pos: Where<'_>, k: Stroke) -> Option<Option<Hit>> {
    if matches!(k.code, 27 | 40) {
        return None;
    }
    let (used, hit) = l.heading_key(pos, k)?;
    (used && (k.code != 9 || k.held.shift)).then_some(hit)
}
