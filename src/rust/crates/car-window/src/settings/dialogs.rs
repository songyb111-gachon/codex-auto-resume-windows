//! Page bodies inside W1's modal shell. No HWND is needed to lay one out.
use super::*;
use car_ui::{
    controls::{
        By,
        button::Button,
        check::Check,
        number::{Bounds, Number},
    },
    dialog::{Answer as Buttons, Dialog, Prompt, Session, Sizing},
    edit::{Field, Kind as EditKind},
    tree::Tree,
};
use own::InputValue;
use std::collections::HashMap;

pub fn alias(w: &Words<'_>, value: String) -> Effect {
    page(
        w,
        "homes.alias",
        w.s("homes.alias"),
        w.s("action.save"),
        Some(value),
        None,
    )
}
pub fn own(w: &Words<'_>, own: &own::Own) -> Effect {
    page(
        w,
        "own",
        own.title.clone(),
        w.s("own.use"),
        None,
        Some(own.clone()),
    )
}
fn page(
    w: &Words<'_>,
    key: Key,
    title: String,
    yes: String,
    alias: Option<String>,
    own: Option<own::Own>,
) -> Effect {
    let close = w.s("action.close");
    let no = w.s("action.cancel");
    let unit = w.s("own.unit");
    let locale = w.locale.to_owned();
    let mut labels = HashMap::new();
    let mut hint = String::new();
    if let Some(o) = &own {
        hint = if o.refused {
            w.field("own.refused", "hint", &o.hint)
        } else {
            o.hint.clone()
        };
        match &o.input {
            InputValue::Time(..) => {
                for k in ["h", "m"] {
                    labels.insert(k.into(), w.s(&format!("own.unit.{k}")));
                }
            }
            InputValue::Days(days, _) => {
                for (k, _) in days {
                    labels.insert(k.clone(), w.s(&format!("day.{k}")));
                }
            }
            InputValue::Amount { units, .. } => {
                for k in units {
                    labels.insert(k.clone(), w.s(&format!("own.unit.{k}")));
                }
            }
        }
    }
    Effect::Ask(
        key,
        Ask::Dialog(Box::new(move |setter, m, room, skin| {
            // One body card adds its own 16/17 outer and 12 inner insets.
            let width = if alias.is_some() { 420. } else { 440. };
            let mut d = Dialog::build(
                Prompt {
                    title: &title,
                    close: &close,
                    body: "",
                    answer: Buttons::Page {
                        width: width + 56.,
                        height: if alias.is_some() { 170. + 57. } else { 0. },
                        sizing: Sizing::Fixed,
                        maximise: None,
                    },
                },
                setter,
                m,
                room.flow,
                skin,
            )?;
            let p = d.body;
            let tree = &mut d.tree;
            tree.set_style(
                p,
                column(0.)
                    .pad(Edges {
                        end: 16.,
                        ..pad(16., 16., 0.)
                    })
                    .grow(1),
            );
            let mut layer = None;
            let first = if let Some(value) = alias {
                let mut field = Field::new(EditKind::Line, &title);
                field.limit = 32;
                let mut e = Editor::new(field);
                e.load(&value);
                let slot = tree.add(p, column(0.).pad(pad(0., 6., 2.)), None).unwrap();
                add(tree, slot, Style::default().least(0., 38.), e)
            } else {
                let o = own.unwrap();
                let colour = if o.refused {
                    Token::Danger
                } else {
                    Token::Secondary
                };
                add(
                    tree,
                    p,
                    Style::default().widest(width - 32.),
                    Label::new(hint, Role::Body, colour),
                );
                let host = tree.add(p, column(0.).pad(pad(0., 8., 4.)), None).unwrap();
                match o.input {
                    InputValue::Time(h, min) => {
                        let line = tree.add(host, row(6.), None).unwrap();
                        let id = spin(
                            tree,
                            line,
                            format!("{title} - {}", labels["h"]),
                            h,
                            99,
                            1,
                            false,
                        );
                        add(
                            tree,
                            line,
                            Style::default(),
                            Label::new(":", Role::Body, Token::Ink),
                        );
                        spin(
                            tree,
                            line,
                            format!("{title} - {}", labels["m"]),
                            min,
                            99,
                            1,
                            false,
                        );
                        id
                    }
                    InputValue::Days(days, last) => {
                        let mut first = None;
                        let mut holder = None;
                        for (day, on) in days {
                            let line = *holder.get_or_insert_with(|| {
                                tree.add(
                                    host,
                                    Style::of(Kind::Wrap {
                                        gap: 12.,
                                        line_gap: 6.,
                                    })
                                    .widest(width - 32.)
                                    .pad(Edges::of(3., 0.)),
                                    None,
                                )
                                .unwrap()
                            });
                            let id = add(
                                tree,
                                line,
                                Style::default(),
                                Spoken(Check::new(&labels[&day], on)),
                            );
                            first.get_or_insert(id);
                            if Some(day) == last {
                                holder = None
                            }
                        }
                        first.unwrap_or(d.close)
                    }
                    InputValue::Amount {
                        count,
                        step,
                        units,
                        selected,
                        wide,
                        ..
                    } => {
                        let line = tree.add(host, row(10.), None).unwrap();
                        let id = spin(tree, line, title.clone(), count, 999999999, step, wide);
                        if !units.is_empty() {
                            let options = units
                                .iter()
                                .map(|k| (k.clone(), labels[k].clone()))
                                .collect::<Vec<_>>();
                            let widest = options
                                .iter()
                                .map(|(_, s)| {
                                    Label::new(s, Role::Body, Token::Ink).widths(&m).ideal
                                })
                                .fold(0., f32::max);
                            dropdown::add(
                                tree,
                                line,
                                m,
                                &locale,
                                dropdown::Pick {
                                    title: unit,
                                    options,
                                    live: true,
                                    selected: &units[selected],
                                    width: Some((widest + 48.).max(120.)),
                                },
                            );
                            layer = Some(dropdown::Layer::default());
                        }
                        id
                    }
                }
            };
            let foot = tree
                .add(
                    d.card,
                    row(9.).pad(Edges {
                        end: 16.,
                        bottom: 0.,
                        top: 12.,
                        start: 0.,
                    }),
                    None,
                )
                .unwrap();
            tree.add(foot, Style::default().grow(1), None);
            d.cancel = Some(add(
                tree,
                foot,
                Style::default(),
                Spoken(Button::new(no, Weight::Plain)),
            ));
            d.accept = Some(add(
                tree,
                foot,
                Style::default(),
                Spoken(Button::new(yes, Weight::Primary)),
            ));
            d.default = d.accept;
            if let Some(layer) = layer {
                add(tree, d.card, Style::default(), layer);
            }
            let mut r = d.room;
            r.height = tree.tall(r.width, m);
            d.arrange(setter, m, r, &title)?;
            d.focus(
                &Clock::new(car_ui::clock::Motion::Nothing),
                first,
                By::Keyboard,
            );
            Ok(d)
        })),
    )
}
fn add(tree: &mut Tree, p: Id, style: Style, widget: impl Widget) -> Id {
    tree.add(p, style, Some(Box::new(widget))).unwrap()
}
fn spin(tree: &mut Tree, p: Id, name: String, value: i64, max: i64, step: i64, wide: bool) -> Id {
    let style = if wide {
        Style::default().least(160., 0.)
    } else {
        Style::default()
    };
    add(
        tree,
        p,
        style,
        Number::new(
            name,
            value,
            Bounds {
                least: 0,
                most: max,
                step,
            },
        ),
    )
}
#[derive(Default)]
pub struct Routing {
    down: Option<Id>,
    last: Option<Id>,
    accept: Option<Id>,
    press: Option<Id>,
}
impl Settings {
    pub fn route_dialog(&mut self, key: Key, session: &Session, event: Option<&Event>) {
        if !matches!(key, "own" | "homes.alias") {
            return;
        }
        let clock = Clock::new(car_ui::clock::Motion::Nothing);
        session.with_dialog(|d| self.dialog_input(key, d, event, &clock));
        if let Some(id) = self.routing.press.take() {
            session.press(id)
        }
    }
    pub fn dialog_input(&mut self, key: Key, d: &mut Dialog, event: Option<&Event>, clock: &Clock) {
        let mut ids = vec![];
        d.tree.walk(|seen| ids.push(seen.id));
        let layer = ids
            .iter()
            .find_map(|id| d.tree.get::<dropdown::Layer>(*id))
            .cloned()
            .unwrap_or_default();
        let routing = &mut self.routing;
        if let Some(was) = routing.last
            && Some(was) != d.focus
        {
            input::feed(&mut d.tree, was, clock, d.room, Input::Blur);
        }
        if let Some(id) = d.focus
            && routing.last != d.focus
        {
            input::feed(&mut d.tree, id, clock, d.room, Input::Focus(By::Keyboard));
        }
        routing.last = d.focus;
        if let Some(e) = event {
            let target = match *e {
                Event::Pointer(
                    Pointer::Down { at, .. } | Pointer::Moved(at) | Pointer::Up { at, .. },
                ) => d.tree.at(at),
                _ => d.focus,
            };
            let mut id = layer.open().or(target);
            let input = input::translate(e);
            if matches!(input, Some(Input::Down(_))) {
                routing.down = id;
                if let Some(id) = id {
                    d.focus(clock, id, By::Pointer)
                }
            }
            if matches!(input, Some(Input::Up(_) | Input::Move(_))) {
                id = routing.down.or(id)
            }
            if let Some(id) = id {
                if d.tree.get::<dropdown::Field>(id).is_some() {
                    layer.feed(&mut d.tree, id, d.room, clock, e, input);
                } else if d.tree.get::<Editor>(id).is_some() || d.tree.get::<Number>(id).is_some() {
                    input::editor(&mut d.tree, id, clock, d.room, e, input);
                } else if let Some(i) = input {
                    let (_, toggle) = input::feed(&mut d.tree, id, clock, d.room, i);
                    if toggle {
                        d.tree.change::<Spoken<Check>>(id, |check| {
                            check.0.set_on(clock, !check.0.is_on())
                        });
                    }
                    let clicked = car_ui::controls::tell::<Spoken<Button>>(
                        &mut d.tree,
                        id,
                        clock,
                        d.room.flow,
                        i,
                    )
                    .event
                    .is_some();
                    if clicked && matches!(e, Event::Key(_)) {
                        // Session::press is called after the tree borrow is released.
                        routing.press = Some(id);
                    }
                }
            }
            if matches!(input, Some(Input::Up(_) | Input::Lost)) {
                routing.down = None
            }
        }
        if key == "homes.alias" {
            if let Some((_, value)) = &mut self.homes.alias
                && let Some(e) = ids.iter().find_map(|id| d.tree.get::<Editor>(*id))
            {
                *value = e.value().to_owned();
                if d.accept.is_some() {
                    routing.accept = d.accept
                }
                d.accept = routing.accept.filter(|_| !value.trim().is_empty());
                d.default = d.accept;
            }
        } else if let Some(own) = &mut self.own {
            let mut values = vec![];
            for &id in &ids {
                d.tree.change::<Number>(id, |spin| {
                    let now = spin.now();
                    let max = if matches!(own.input, InputValue::Time(..)) {
                        99
                    } else {
                        999999999
                    };
                    values.push(spin.editor().number(now, 0, max));
                    None
                });
            }
            match &mut own.input {
                InputValue::Time(h, m) if values.len() == 2 => {
                    *h = values[0];
                    *m = values[1]
                }
                InputValue::Days(days, _) => {
                    let checks = ids.iter().filter_map(|id| d.tree.get::<Spoken<Check>>(*id));
                    for ((_, on), check) in days.iter_mut().zip(checks) {
                        *on = check.0.is_on()
                    }
                }
                InputValue::Amount {
                    count, selected, ..
                } => {
                    if let Some(n) = values.first() {
                        *count = *n
                    }
                    if let Some(field) =
                        ids.iter().find_map(|id| d.tree.get::<dropdown::Field>(*id))
                    {
                        *selected = field.combo.borrow().selected().unwrap_or_default()
                    }
                }
                _ => {}
            }
        }
    }
}
