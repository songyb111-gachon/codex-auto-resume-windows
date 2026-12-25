//! Schedule editor controls. The session owns the modal loop, this form owns
//! only controls attached to this instance of the dialog.
use crate::{
    dropdown,
    editor::{Draft, Step, mb},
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
        self, Ability, By, Control, Input,
        button::{Button, Weight},
        choice::{Choice, Group},
    },
    dialog::{Answer, Dialog, Prompt, Session, Sizing},
    edit::{Editor, Field, Kind as Edit, TextField},
    layout::{Edges, Kind, Measuring, Place, Style},
    scroll::Wheel,
    theme::{Role, Token},
    tree::{Change, Label, NodeId as Id},
};
use car_window::{
    display::{number, object, yes},
    header::Card,
    hero::word,
    page::{Ask, Effect},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Controls {
    page: Option<Id>,
    body: Option<Id>,
    edit: Option<Id>,
    count: Option<Id>,
    combos: Vec<(Id, Vec<String>)>,
    buttons: Vec<(Id, Step)>,
    down: Option<Id>,
    focus: Option<Id>,
    layer: dropdown::Layer,
    mode: Group,
    modes: Option<Id>,
    after: Option<Id>,
    warning: Option<Id>,
}
#[derive(Default)]
pub struct Form {
    controls: Rc<RefCell<Controls>>,
    words: Rc<Catalog>,
}
fn button(d: &mut Dialog, p: Id, title: String, weight: Weight) -> Id {
    d.tree
        .add(
            p,
            Style::default(),
            Some(Box::new(Spoken(Button::new(title, weight)))),
        )
        .unwrap()
}
fn label(d: &mut Dialog, p: Id, title: String, role: Role, t: Token) -> Id {
    d.tree
        .add(
            p,
            Style::default(),
            Some(Box::new(Label::new(title, role, t))),
        )
        .unwrap()
}
impl Controls {
    fn combo(
        &mut self,
        d: &mut Dialog,
        m: Measuring<'_>,
        c: &Catalog,
        title: &str,
        options: Choices,
        selected: &str,
    ) {
        let r = d
            .tree
            .add(
                self.body.unwrap(),
                Style::of(Kind::Row {
                    gap: 12.,
                    place: Place::Centre,
                }),
                None,
            )
            .unwrap();
        let title = c.w(title);
        d.tree.add(
            r,
            Style::default().grow(1),
            Some(Box::new(Label::new(&title, Role::Body, Token::Ink))),
        );
        let width = match self.combos.len() {
            0 => 300.,
            1 => 220.,
            _ => 120.,
        };
        self.combos.push(dropdown::add(
            &mut d.tree,
            r,
            m,
            &c.locale,
            dropdown::Pick {
                title,
                options,
                selected,
                live: true,
                width: Some(width),
            },
        ))
    }
    fn build(&mut self, d: &mut Dialog, m: Measuring<'_>, c: &Catalog, b: &Draft, prompts: &Map) {
        let clock = Clock::new(Motion::Nothing);
        let ground = d.tree.holder(d.card).unwrap();
        d.tree.remove(d.card);
        // The buttons travel with the card. Only a Page directly under
        // the title strip can shrink when the dialog reaches the work area.
        let mut style = *d.tree.style(ground);
        style.kind = Kind::Page;
        d.tree.set_style(ground, style);
        self.page = Some(ground);
        d.card = d
            .tree
            .add(
                ground,
                column(0.).pad(Edges::all(12.)).grow(1),
                Some(Box::new(Card)),
            )
            .unwrap();
        let body = d.tree.add(d.card, column(6.).grow(1), None).unwrap();
        d.body = body;
        self.body = Some(body);
        self.combo(
            d,
            m,
            c,
            "resets.field.conversation",
            b.names.clone(),
            &b.thread,
        );
        if b.id.is_none() {
            let id = button(d, body, c.w("find.button"), Weight::Plain);
            self.buttons.push((id, Step::Find))
        }
        if b.names.is_empty() {
            label(
                d,
                body,
                c.w("resets.no_conversation"),
                Role::Body,
                Token::Secondary,
            );
        }
        let title = c.w("resets.field.words");
        label(d, body, title.clone(), Role::Heading, Token::Ink);
        let mut field = Field::new(Edit::Multi, title);
        field.limit = b.limit("words");
        let mut edit = Editor::new(field);
        edit.load(&b.words);
        self.edit = d
            .tree
            .add(body, Style::default().least(0., 150.), Some(Box::new(edit)));
        self.count = Some(label(d, body, String::new(), Role::Body, Token::Secondary));
        label(d, body, c.w("editor.images"), Role::Heading, Token::Ink);
        label(
            d,
            body,
            b.image_word(c, "editor.images.help"),
            Role::Body,
            Token::Secondary,
        );
        let kept = object(prompts, "images_kept");
        let text = c
            .fill(
                "editor.images.kept",
                "n",
                kept.map_or(0, |o| int(o, "count")),
            )
            .replace(
                "{mb}",
                &c.embed(mb(kept.map_or(0., |o| number(o, "bytes")))),
            );
        label(d, body, text, Role::Body, Token::Secondary);
        if !b.images.is_empty() {
            let tiles = d.tree.add(body, wrap(), None).unwrap();
            for i in 0..b.images.len() {
                let tile = d.tree.add(tiles, column(4.), None).unwrap();
                label(
                    d,
                    tile,
                    c.fill("editor.images.picture", "n", i + 1),
                    Role::Body,
                    Token::Ink,
                );
                let id = button(d, tile, c.w("editor.images.remove"), Weight::Plain);
                self.buttons.push((id, Step::Remove(i)))
            }
        }
        let add = button(d, body, c.w("editor.images.add"), Weight::Plain);
        self.buttons.push((add, Step::File));
        if b.images.len() >= b.limit("images") {
            d.tree
                .change::<Spoken<Button>>(add, |v| v.0.set_ability(&clock, Ability::Off));
        }
        let mut triggers: Choices = [
            ("after_turn", "after_turn"),
            ("at_time", "at_time"),
            ("day", "daily"),
            ("week", "weekly"),
        ]
        .map(|(k, w)| (k.into(), c.w(&format!("queue.when.{w}"))))
        .to_vec();
        if b.steer {
            triggers.push(("steer".into(), c.w("editor.when.steer")))
        }
        self.combo(d, m, c, "queue.when", triggers, &b.trigger);
        self.combo(
            d,
            m,
            c,
            "queue.hour",
            (0..24)
                .map(|h| (h.to_string(), format!("{h:02}:00")))
                .collect(),
            &b.hour.to_string(),
        );
        self.combo(
            d,
            m,
            c,
            "queue.times",
            (1..=30).map(|n| (n.to_string(), n.to_string())).collect(),
            &b.times.to_string(),
        );
        self.combo(
            d,
            m,
            c,
            "queue.depends",
            ["no", "yes"]
                .map(|k| (k.into(), c.w(&format!("queue.depends.{k}"))))
                .to_vec(),
            if b.depends { "yes" } else { "no" },
        );
        label(d, body, c.w("editor.mode"), Role::Heading, Token::Ink);
        let group = d.tree.add(body, column(4.), None).unwrap();
        self.modes = Some(group);
        let choices = ["wait", "queue"].map(|k| {
            d.tree
                .add(
                    group,
                    Style::default(),
                    Some(Box::new(Choice::new(c.w(&format!("editor.mode.{k}")), ""))),
                )
                .unwrap()
        });
        self.mode = Group::new(
            &mut d.tree,
            &clock,
            choices.to_vec(),
            Some(usize::from(b.queue)),
        );
        self.after = Some(label(
            d,
            body,
            c.w("editor.mode.after_turn"),
            Role::Body,
            Token::Secondary,
        ));
        self.warning = Some(label(
            d,
            body,
            c.w("editor.steer.warning"),
            Role::Body,
            Token::Danger,
        ));
        if yes(prompts, "after_turn_unproven") {
            let text = if yes(prompts, "after_turn_failed") {
                c.w("queue.unproven_failed")
            } else if let Some(local) = object(prompts, "after_turn_local") {
                c.fill("queue.local", "worked", int(local, "worked"))
                    .replace("{unknown}", &c.embed(int(local, "unknown")))
            } else {
                c.w("queue.unproven")
            };
            label(d, body, text, Role::Body, Token::Secondary);
        }
        if !b.error.is_empty() {
            label(d, body, b.error.clone(), Role::Body, Token::Danger);
        }
        let actions = d
            .tree
            .add(
                d.card,
                wrap().place(Place::End).pad(Edges {
                    top: 12.,
                    ..Default::default()
                }),
                None,
            )
            .unwrap();
        d.cancel = Some(button(
            d,
            actions,
            word(&c.locale, "action.cancel"),
            Weight::Plain,
        ));
        d.accept = Some(button(d, actions, c.w("editor.save"), Weight::Primary));
        d.tree
            .add(d.card, Style::default(), Some(Box::new(self.layer.clone())));
        self.sync(d, b, c, &clock);
    }
    fn sync(&self, d: &mut Dialog, b: &Draft, c: &Catalog, clock: &Clock) {
        let steer = b.trigger == "steer";
        let after = b.trigger == "after_turn";
        let later = !steer && !after;
        for ((id, _), live) in self.combos.iter().zip([
            b.id.is_none(),
            true,
            later,
            matches!(b.trigger.as_str(), "day" | "week"),
            !steer,
        ]) {
            if let Some(field) = d.tree.get::<dropdown::Field>(*id) {
                field
                    .combo
                    .borrow_mut()
                    .set_ability(clock, if live { Ability::Ready } else { Ability::Off });
            }
        }
        d.tree.show(self.modes.unwrap(), later);
        d.tree.show(self.after.unwrap(), after);
        d.tree.show(self.warning.unwrap(), steer);
        let text = c
            .fill("resets.count", "n", b.words.encode_utf16().count())
            .replace("{most}", &c.embed(b.limit("words")));
        d.tree
            .change::<Label>(self.count.unwrap(), |l| l.set_text(&text));
        let title = c.w(if steer {
            "editor.steer.send"
        } else {
            "editor.save"
        });
        d.tree.change::<Spoken<Button>>(d.accept.unwrap(), |v| {
            let a = v.0.set_text(&title);
            v.0.set_ability(
                clock,
                if b.ready() {
                    Ability::Ready
                } else {
                    Ability::Off
                },
            )
            .or(a)
        });
        d.default = d
            .accept
            .filter(|_| b.ready() && self.layer.open().is_none());
    }
    fn event(&mut self, d: &mut Dialog, b: &mut Draft, e: &Event, clock: &Clock) -> Option<Id> {
        let input = input::translate(e);
        let hit = match e {
            Event::Pointer(
                Pointer::Down { at, .. }
                | Pointer::Moved(at)
                | Pointer::Up { at, .. }
                | Pointer::Wheel { at, .. },
            ) => d.tree.at(*at),
            _ => d.focus,
        };
        let target = self.layer.open().or(self.down).or(hit);
        if matches!(input, Some(Input::Down(_))) {
            self.down = target;
            if let Some(id) = target {
                d.focus(clock, id, By::Pointer)
            }
        }
        if matches!(input, Some(Input::Up(_) | Input::Lost)) {
            self.down = None
        }
        let id = target?;
        if Some(id) == self.edit {
            let taken = input::editor(&mut d.tree, id, clock, d.room, e, input);
            if taken {
                b.words = d.tree.get::<Editor>(id).unwrap().value().to_owned();
                return None;
            }
        }
        if let Some(i) = self.combos.iter().position(|p| p.0 == id) {
            let (used, pick) = self.layer.feed(&mut d.tree, id, d.room, clock, e, input);
            if let Some(s) = pick.and_then(|n| self.combos[i].1.get(n)) {
                match i {
                    0 if b.id.is_none() => b.thread = s.clone(),
                    1 => b.trigger = s.clone(),
                    2 => b.hour = s.parse().unwrap_or(9),
                    3 => b.times = s.parse().unwrap_or(1),
                    4 => b.depends = s == "yes",
                    _ => {}
                }
            }
            if used {
                return None;
            }
        }
        if let Event::Pointer(Pointer::Wheel { notches, .. }) = e {
            d.tree.scroll(self.page.unwrap(), |p| {
                p.wheel(clock, (notches * 120.).round() as i32, Wheel::Lines(3))
            });
        }
        if let Some(input) = input {
            if let Some(i) = self.mode.position(id) {
                if let Input::KeyDown(k) = input
                    && let Some((n, to)) = self.mode.arrow(id, k)
                {
                    d.focus(clock, to, By::Keyboard);
                    self.mode.choose(&mut d.tree, clock, Some(n));
                } else if controls::tell::<Choice>(&mut d.tree, id, clock, d.room.flow, input)
                    .event
                    .is_some()
                {
                    self.mode.choose(&mut d.tree, clock, Some(i));
                }
                b.queue = self.mode.chosen() == Some(1)
            } else if d.tree.get::<Spoken<Button>>(id).is_some()
                && controls::tell::<Spoken<Button>>(&mut d.tree, id, clock, d.room.flow, input)
                    .event
                    .is_some()
            {
                if let Some((_, step)) = self.buttons.iter().find(|p| p.0 == id) {
                    b.next = Some(*step);
                    return d.cancel;
                }
                return Some(id);
            }
        }
        None
    }
}
impl Form {
    pub fn ask(&mut self, c: &Catalog, prompts: &Map, draft: Rc<RefCell<Draft>>) -> Effect {
        self.words = Rc::new(Catalog {
            words: c.words.clone(),
            locale: c.locale.clone(),
            ..Default::default()
        });
        let c = self.words.clone();
        let controls = self.controls.clone();
        let prompts = prompts.clone();
        Effect::Ask(
            "compose",
            Ask::Dialog(Box::new(move |setter, m, room, skin| {
                let b = draft.borrow();
                let title = c.w(if b.id.is_some() {
                    "editor.title_edit"
                } else {
                    "editor.title_new"
                });
                let close = word(&c.locale, "action.close");
                let mut d = Dialog::build(
                    Prompt {
                        title: &title,
                        close: &close,
                        body: "",
                        answer: Answer::Page {
                            width: 560.,
                            height: 400.,
                            sizing: Sizing::Fixed,
                            maximise: None,
                        },
                    },
                    setter,
                    m,
                    room.flow,
                    skin,
                )?;
                let mut state = controls.borrow_mut();
                state.build(&mut d, m, &c, &b, &prompts);
                let mut size = d.room;
                size.height = d.tree.tall(size.width, m).clamp(
                    (240. * size.scale) as i32,
                    (room.height - (96. * size.scale) as i32).max((240. * size.scale) as i32),
                );
                d.arrange(setter, m, size, &title)?;
                let focus = if b.id.is_some() {
                    state.edit.unwrap()
                } else {
                    state.combos[0].0
                };
                d.focus(&Clock::new(Motion::Nothing), focus, By::Keyboard);
                Ok(d)
            })),
        )
    }
    pub fn route(&mut self, s: &Session, e: Option<&Event>, draft: &Rc<RefCell<Draft>>) {
        let clock = Clock::new(Motion::Nothing);
        let mut press = None;
        s.with_dialog(|d| {
            let mut state = self.controls.borrow_mut();
            let mut b = draft.borrow_mut();
            if let Some(e) = e {
                press = state.event(d, &mut b, e, &clock);
                state.sync(d, &b, &self.words, &clock);
            }
            if state.focus != d.focus {
                state.focus = d.focus;
                if let Some(id) = state.edit {
                    d.tree.change::<Editor>(id, |edit| {
                        edit.focus(&clock, Some(id) == d.focus);
                        Some(Change::Look)
                    });
                }
                if let (Some(id), Some(page)) = (d.focus, state.page) {
                    let rect = d.tree.pixels(id);
                    let y = rect.y - d.tree.pixels(page).y;
                    d.tree.scroll(page, |p| {
                        p.reveal(&clock, y + p.target(), y + p.target() + rect.h)
                    });
                }
            }
        });
        if let Some(id) = press {
            s.press(id)
        }
    }
}

#[cfg(test)]
fn enter_form(test: impl FnOnce(&mut Controls, &mut Dialog, &mut Draft, &Clock)) {
    let mut c = Catalog {
        words: crate::tests::english(),
        locale: "en".into(),
        ..Default::default()
    };
    c.adopt(crate::tests::map(
        r#"{"done":true,"capabilities":[{"id":"steer_send","state":"armed"}],"generation":11}"#,
    ));
    let p = crate::tests::map(r#"{"generation":11}"#);
    let mut b = Draft::new(
        &c,
        &p,
        vec![("a".into(), "A".into()), ("b".into(), "B".into())],
        None,
    )
    .unwrap();
    b.words = "hello".into();
    b.trigger = "steer".into();
    let mut form = Form::default();
    let mut d = crate::work_tests::build_dialog(form.ask(&c, &p, Rc::new(RefCell::new(b.clone()))));
    let clock = Clock::new(Motion::Nothing);
    assert!(d.default.is_some());
    test(&mut form.controls.borrow_mut(), &mut d, &mut b, &clock)
}
#[test]
fn regression_find_enter_is_not_send() {
    enter_form(|state, d, b, clock| {
        d.focus(clock, state.buttons[0].0, By::Keyboard);
        let k = crate::work_tests::key(13);
        assert!(d.page_key(k));
        assert_eq!(d.key(clock, k), None);
        assert_eq!(state.event(d, b, &Event::Key(k), clock), d.cancel);
        assert!(matches!(b.next, Some(Step::Find)));
    })
}
#[test]
fn regression_open_list_gets_escape_and_enter() {
    enter_form(|state, d, b, clock| {
        for code in [27, 13] {
            for k in [115, 40] {
                state.event(d, b, &Event::Key(crate::work_tests::key(k)), clock);
            }
            assert!(state.layer.open().is_some());
            let k = crate::work_tests::key(code);
            assert!(d.page_key(k));
            assert_eq!(d.key(clock, k), None);
            assert_eq!(state.event(d, b, &Event::Key(k), clock), None);
            assert!(state.layer.open().is_none());
            assert_eq!(b.thread, if code == 27 { "a" } else { "b" });
        }
    })
}
