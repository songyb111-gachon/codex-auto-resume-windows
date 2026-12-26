//! A search field on the dialog ground and a flat list on its own card.
//! Follow-through uses the same sheet without the search and action row.
use crate::{
    frame::{column, wrap},
    input,
    model::*,
    work::Choices,
};
use car_machine::json::Map;
use car_platform::ui::window::{Event, Pointer};
use car_ui::{
    chrome::Spoken,
    clock::{Clock, Motion},
    controls::{
        self, Ability, By, Control, Input, Where,
        button::{Button, Weight},
    },
    dialog::{Answer, Dialog, Prompt, Session, Sizing},
    edit::{Editor, Field, Kind, TextField},
    layout::{Edges, Place, Style},
    list::{Column, List, Row},
    scroll::Wheel,
    theme::{Role, Token},
    tree::{Change, Label, NodeId},
};
use car_window::{
    display::{text, yes},
    header::Card,
    hero::word,
    page::{Ask, Effect, Key},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
struct Nodes {
    list: Option<NodeId>,
    search: Option<NodeId>,
    note: Option<NodeId>,
    down: Option<NodeId>,
}
#[derive(Default)]
pub struct Sheet {
    pub rows: Vec<Row>,
    pub note: String,
    pub title: String,
    pub columns: Vec<(String, u32)>,
    names: Choices,
    query: String,
    empty: String,
    search: String,
    chosen: Option<String>,
    nodes: Rc<RefCell<Nodes>>,
}
impl Sheet {
    pub fn find(c: &Catalog, m: &Map) -> Self {
        let mut names = vec![];
        let mut counts = HashMap::new();
        if yes(m, "done") {
            for r in maps(m, "conversations") {
                if let (Some(id), Some(name)) = (text(r, "thread_id"), text(r, "name"))
                    && !name.is_empty()
                {
                    names.push((id.to_owned(), name.to_owned()));
                    *counts.entry(name).or_insert(0) += 1;
                }
            }
        }
        let rows = names
            .iter()
            .map(|(id, name)| {
                let label = if counts[name.as_str()] > 1
                    && let Some(prefix) = id.get(..8)
                {
                    format!("{name} ({prefix})")
                } else {
                    name.clone()
                };
                Row::new(id, vec![label])
            })
            .collect();
        Self {
            names,
            rows,
            note: if yes(m, "done") {
                String::new()
            } else {
                c.w("find.failed")
            },
            title: c.w("find.title"),
            search: c.w("find.search"),
            empty: c.w("find.none"),
            columns: vec![(c.w("resets.field.conversation"), 480)],
            ..Default::default()
        }
    }
    pub fn picked(self) -> Option<(String, String)> {
        let id = self.chosen?;
        self.names.into_iter().find(|p| p.0 == id)
    }
    pub fn filtered(&self, s: &str) -> Vec<Row> {
        let query = s.trim().to_lowercase();
        self.rows
            .iter()
            .zip(&self.names)
            .filter(|(_, (_, name))| name.to_lowercase().contains(&query))
            .map(|(r, _)| r.clone())
            .collect()
    }
    pub fn ask(&self, c: &Catalog, k: Key) -> Effect {
        let (title, cols, rows) = (self.title.clone(), self.columns.clone(), self.rows.clone());
        let nodes = self.nodes.clone();
        let find = !self.search.is_empty();
        let note = if find && rows.is_empty() && self.note.is_empty() {
            self.empty.clone()
        } else {
            self.note.clone()
        };
        let search = self.search.clone();
        let locale = c.locale.clone();
        let close = word(&locale, "action.close");
        let cancel = word(&locale, "action.cancel");
        let accept = c.w("find.use");
        Effect::Ask(
            k,
            Ask::Dialog(Box::new(move |setter, m, room, skin| {
                let mut d = Dialog::build(
                    Prompt {
                        title: &title,
                        close: &close,
                        body: "",
                        answer: Answer::Page {
                            width: if find { 520. } else { 600. },
                            height: if find { 440. } else { 460. },
                            sizing: Sizing::Fixed,
                            maximise: None,
                        },
                    },
                    setter,
                    m,
                    room.flow,
                    skin,
                )?;
                let mut ids = nodes.borrow_mut();
                let clock = Clock::new(Motion::Nothing);
                let ground = d.tree.holder(d.card).unwrap();
                d.tree.remove(d.card);
                // Keep the search and action row on canvas, outside the inset
                // list. The page occupies the dialog's full content rectangle.
                let ground = d.tree.add(ground, column(0.).grow(1), None).unwrap();
                d.card = ground;
                if find {
                    let mut f = Field::new(Kind::Line, &search);
                    f.limit = 72;
                    ids.search =
                        d.tree
                            .add(ground, Style::default(), Some(Box::new(Editor::new(f))));
                }
                ids.note = d.tree.add(
                    ground,
                    Style::default().pad(Edges::of((4. * m.scale).round_ties_even() / m.scale, 0.)),
                    Some(Box::new(Label::new(&note, Role::Body, Token::Secondary))),
                );
                d.tree.show(ids.note.unwrap(), !note.is_empty());
                let inset = d
                    .tree
                    .add(
                        ground,
                        column(0.).pad(Edges::all(8.)).grow(1),
                        Some(Box::new(Card)),
                    )
                    .unwrap();
                d.body = d.tree.add(inset, column(0.).grow(1), None).unwrap();
                let columns = cols
                    .into_iter()
                    .map(|(s, n)| Column::new(&s, n, 48., n as f32))
                    .collect();
                let mut list = List::new(
                    &title,
                    columns,
                    List::header_height(&m),
                    m.measure.font_height(Role::Body.style(m.text)),
                );
                list.locale = locale;
                list.replace(
                    Where {
                        clock: &clock,
                        flow: room.flow,
                        scale: room.scale,
                        rect: d.tree.rect(d.body),
                    },
                    rows,
                );
                ids.list = d
                    .tree
                    .add(d.body, Style::default().grow(1), Some(Box::new(list)));
                if find {
                    let bar = d
                        .tree
                        .add(
                            ground,
                            wrap().place(Place::End).pad(Edges {
                                top: 12.,
                                ..Default::default()
                            }),
                            None,
                        )
                        .unwrap();
                    d.cancel = d.tree.add(
                        bar,
                        Style::default(),
                        Some(Box::new(Spoken(Button::new(cancel, Weight::Plain)))),
                    );
                    let mut b = Button::new(accept, Weight::Primary);
                    b.set_ability(&clock, Ability::Off);
                    d.accept = d.tree.add(bar, Style::default(), Some(Box::new(Spoken(b))));
                }
                d.arrange(setter, m, d.room, &title)?;
                d.focus(&clock, ids.search.or(ids.list).unwrap(), By::Keyboard);
                Ok(d)
            })),
        )
    }
    pub fn route(&mut self, s: &Session, event: Option<&Event>) {
        let clock = Clock::new(Motion::Nothing);
        let mut press = None;
        s.with_dialog(|d| {
            let mut ids = self.nodes.borrow_mut();
            let Some(list) = ids.list else { return };
            let pos = Where {
                clock: &clock,
                flow: d.room.flow,
                scale: d.room.scale,
                rect: d.tree.rect(list),
            };
            if let Some(e) = event {
                let i = input::translate(e);
                let mut target = match e {
                    Event::Pointer(
                        Pointer::Down { at, .. }
                        | Pointer::Up { at, .. }
                        | Pointer::Moved(at)
                        | Pointer::Wheel { at, .. },
                    ) => d.tree.at(*at),
                    _ => d.focus,
                };
                if matches!(i, Some(Input::Down(_))) {
                    ids.down = target;
                    if let Some(id) = target {
                        d.focus(&clock, id, By::Pointer)
                    }
                } else if matches!(i, Some(Input::Up(_) | Input::Move(_))) {
                    target = ids.down.or(target)
                }
                if let Some(id) = target {
                    if id == list {
                        d.tree.change::<List>(id, |l| {
                            if let Event::Pointer(Pointer::Wheel {
                                notches, across, ..
                            }) = e
                            {
                                l.wheel(
                                    pos,
                                    (120. * notches).round() as i32,
                                    Wheel::Lines(3),
                                    *across,
                                );
                            } else if let Some(i) = i {
                                l.handle(pos, i);
                            }
                            Some(Change::Look)
                        });
                    } else if Some(id) == ids.search {
                        input::editor(&mut d.tree, id, &clock, d.room, e, i);
                    } else if let Some(i) = i
                        && d.tree.get::<Spoken<Button>>(id).is_some()
                        && controls::tell::<Spoken<Button>>(&mut d.tree, id, &clock, d.room.flow, i)
                            .event
                            .is_some()
                    {
                        press = Some(id)
                    }
                }
                if matches!(i, Some(Input::Up(_) | Input::Lost)) {
                    ids.down = None
                }
            }
            let Some(search) = ids.search else { return };
            let query = d.tree.get::<Editor>(search).unwrap().value().to_owned();
            if query != self.query {
                let rows = self.filtered(&query);
                self.query = query;
                let note = if !self.note.is_empty() {
                    &self.note
                } else if rows.is_empty() {
                    &self.empty
                } else {
                    ""
                };
                let id = ids.note.unwrap();
                d.tree.change::<Label>(id, |l| l.set_text(note));
                d.tree.show(id, !note.is_empty());
                d.tree.change::<List>(list, |l| {
                    l.replace(pos, rows);
                    Some(Change::Size)
                });
            }
            self.chosen = d
                .tree
                .get::<List>(list)
                .and_then(List::selected)
                .map(|r| r.key.clone());
            d.default = d.accept.filter(|_| self.chosen.is_some());
            if let Some(id) = d.accept {
                d.tree.change::<Spoken<Button>>(id, |b| {
                    b.0.set_ability(
                        &clock,
                        if self.chosen.is_some() {
                            Ability::Ready
                        } else {
                            Ability::Off
                        },
                    )
                });
            }
        });
        if let Some(id) = press {
            s.press(id)
        }
    }
}
impl crate::page::Features {
    pub fn found(&mut self, r: car_window::page::ResultOf, out: &mut Vec<Effect>) {
        let Some(find) = self.draft.find.take() else {
            return;
        };
        if matches!(
            r,
            car_window::page::ResultOf::Dialog(car_ui::dialog::Outcome::Accept, _)
        ) && let Some(mut pair) = find.picked()
        {
            if let Some(shared) = &self.shared {
                shared.borrow_mut().remember(pair.clone());
                pair.1 = shared.borrow().name(&pair.0);
            }
            self.draft.select("message.conversation", pair);
            out.push(Effect::Rebuild)
        }
    }
}
