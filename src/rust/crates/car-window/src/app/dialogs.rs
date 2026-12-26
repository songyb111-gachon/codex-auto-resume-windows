//! One modal session per owner. The main pump remains in app::open.
use super::*;
use crate::page::{Ask, Key, ResultOf, measure};
use car_ui::dialog::Session;
mod editing;
use ui::window::{Pointer, Press};
#[derive(Default)]
pub(super) struct Host {
    live: Option<Live>,
}
struct Live {
    page: Key,
    key: Key,
    focus: Option<car_ui::tree::NodeId>,
    control: Option<Key>,
    tab: Option<Key>,
    kind: Kind,
}
enum Kind {
    Native(mpsc::Receiver<desktop::Picked>, Box<dyn std::any::Any>),
    Own {
        editing: Option<Box<editing::Editing>>,
        session: Rc<Session>,
        floats: Box<super::floating::Floating>,
        mail: Rc<RefCell<Mail>>,
        canvas: Box<Canvas>,
        down: Option<car_ui::tree::NodeId>,
        hover: Option<car_ui::tree::NodeId>,
        reader: Rc<access::Access>,
        providers: Rc<RefCell<car_ui::list::providers::Providers>>,
    },
}
impl Host {
    pub(super) fn edit_menu(&mut self, surface: &Surface<'_>) {
        if let Some(Live {
            kind:
                Kind::Own {
                    editing: Some(edit),
                    session,
                    ..
                },
            ..
        }) = &mut self.live
        {
            edit.menu(session, surface);
        }
    }
    pub fn active(&self) -> bool {
        self.live.is_some()
    }
    pub fn step(
        &mut self,
        owner: &Rc<Window>,
        surface: &mut Surface<'_>,
        s: &mut Scene,
        data: &Data,
        drawing: &Drawing,
        work: Pixels,
    ) -> Drawn<()> {
        if self.live.is_none()
            && owner.enabled()
            && owner.stance() != Stance::Minimised
            && let Some((page, key, ask)) = surface.book.next_dialog(surface.plug)
        {
            let focus = s.router.focus;
            let open = || -> Drawn<Kind> {
                Ok(match ask {
                    Ask::Windows(request) => {
                        let hold = Box::new(owner.hold_input());
                        let handle = owner.number();
                        let (tx, rx) = mpsc::channel();
                        let _ = car_machine::stack::try_spawn_deep("window picker", move || {
                            if let Ok(reply) = std::panic::catch_unwind(|| request.ask(handle)) {
                                let _ = tx.send(reply);
                            }
                        });
                        Kind::Native(rx, hold)
                    }
                    Ask::Dialog(make) => {
                        let d = make(
                            &surface.setter,
                            measure(&surface.setter, surface.room),
                            surface.room,
                            &surface.skin,
                        )?;
                        let r = d.room;
                        let mail = Rc::new(RefCell::new(Mail::default()));
                        let session = Session::ask(
                            owner,
                            &mail,
                            d,
                            work,
                            surface.skin.theme(),
                            s.clock.clone(),
                            focus,
                        )?;
                        session.queue_input();
                        if key == "own" {
                            session.review_answers();
                        }
                        let floats =
                            Box::new(session.with_window(super::floating::Floating::new).unwrap());
                        let canvas = session
                            .with_window(|w| {
                                Canvas::new(
                                    drawing,
                                    w.host(),
                                    Driver::Hardware,
                                    r.width as u32,
                                    r.height as u32,
                                    r.scale,
                                )
                            })
                            .unwrap();
                        let weak = Rc::downgrade(&session);
                        let clock = s.clock.clone();
                        let providers =
                            Rc::new(RefCell::new(car_ui::list::providers::Providers::default()));
                        let routes = providers.clone();
                        let reader = session
                            .with_window(|window| {
                                desktop::listen(window, surface.locale, move |a, w, l| {
                                    weak.upgrade()?
                                        .with_dialog(|d| {
                                            a.get_object(w, l, || {
                                                routes.borrow_mut().read(
                                                    &d.tree,
                                                    &clock,
                                                    d.name(),
                                                    d.focus,
                                                    d.room.flow,
                                                )
                                            })
                                        })
                                        .flatten()
                                })
                            })
                            .unwrap()?;
                        Kind::Own {
                            editing: Some(Box::new(editing::Editing::new(&session))),
                            reader,
                            providers,
                            hover: None,
                            session,
                            floats,
                            mail,
                            canvas: Box::new(canvas),
                            down: None,
                        }
                    }
                })
            };
            let Ok(kind) = open() else {
                surface
                    .book
                    .deliver(page, Message::Answered(key, ResultOf::Unavailable), data);
                return Ok(());
            };
            self.live = Some(Live {
                page,
                key,
                focus,
                control: focus.and_then(|id| s.shell.nodes.key(id)),
                tab: surface.book.current(),
                kind,
            });
        }
        let Some(live) = &mut self.live else {
            return Ok(());
        };
        let answer = match &mut live.kind {
            Kind::Native(rx, _hold) => match rx.try_recv() {
                Ok(p) => ResultOf::Windows(p),
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(_) => ResultOf::Unavailable,
            },
            Kind::Own {
                editing,
                session,
                floats,
                mail,
                canvas,
                down,
                hover,
                reader,
                providers,
            } => {
                if let Some(edit) = editing {
                    edit.follow(session);
                }
                surface
                    .book
                    .dialog(live.page, live.key, session, None, data);
                let mut events = std::mem::take(&mut mail.borrow_mut().0);
                session.with_window(|w| events.extend(floats.events(w, w.dpi().scale())));
                for event in events {
                    faults::heard(&event);
                    let event = input::to_tree(event, surface.room.scale / owner.dpi().scale());
                    if let Some(edit) = editing
                        && !session.checking()
                        && edit.before(session, &event)
                    {
                        continue;
                    }
                    if session.checking()
                        && matches!(event, Event::Key(_) | Event::Pointer(_) | Event::Text(_))
                    {
                        continue;
                    }
                    let (outside, opened) = session
                        .with_dialog(|d| {
                            (
                                super::floating::outside(&mut d.tree, &s.clock, &event),
                                super::floating::combo(&d.tree).is_some(),
                            )
                        })
                        .unwrap_or_default();
                    if outside || (!opened && session.dispatch(&event)) {
                        continue;
                    }
                    surface
                        .book
                        .dialog(live.page, live.key, session, Some(&event), data);
                    if opened {
                        match &event {
                            Event::Key(k) if k.code == 9 => {
                                session.dispatch(&event);
                                continue;
                            }
                            Event::Key(_) | Event::Text(_) => continue,
                            Event::Pointer(p) => {
                                match p {
                                    Pointer::Down { .. } => {
                                        session.with_window(|w| capture(w, mail, true));
                                    }
                                    Pointer::Up { .. } => {
                                        session.with_window(|w| capture(w, mail, false));
                                        *down = None;
                                    }
                                    _ => {}
                                }
                                continue;
                            }
                            _ => {}
                        }
                    }
                    observe(session, &s.clock, hover, *down, &event);
                    match event {
                        Event::Woken => {
                            for request in reader.take_requests() {
                                if let Some((id, act, part)) = session
                                    .with_dialog(|d| {
                                        super::scene::resolve(
                                            providers,
                                            &mut d.tree,
                                            &s.clock,
                                            request,
                                        )
                                    })
                                    .flatten()
                                {
                                    if session.checking() {
                                        continue;
                                    }
                                    let r = crate::page::DialogAction {
                                        id,
                                        act: act.clone(),
                                        part,
                                    };
                                    if surface.book.dialog_access(live.page, live.key, session, &r)
                                    {
                                        continue;
                                    }
                                    if session.with_dialog(|d| {
                                        if d.tree.get::<car_ui::list::List>(id).is_none() {
                                            return false;
                                        }
                                        let at = car_ui::controls::Where {
                                            clock: &s.clock,
                                            rect: d.tree.rect(id),
                                            scale: d.room.scale,
                                            flow: d.room.flow,
                                        };
                                        d.tree.change::<car_ui::list::List>(id, |list| {
                                            list.perform(at, r.part.as_ref(), act.clone());
                                            Some(Change::Look)
                                        });
                                        true
                                    }) == Some(true)
                                        && act != access::Act::Focus
                                    {
                                        continue;
                                    }
                                    match act {
                                        access::Act::Focus => {
                                            session.with_dialog(|d| {
                                                d.focus(&s.clock, id, By::Keyboard)
                                            });
                                        }
                                        access::Act::Press
                                        | access::Act::Toggle
                                        | access::Act::Choose => session.press(id),
                                        _ => {}
                                    }
                                }
                            }
                        }
                        Event::Pointer(Pointer::Down {
                            at,
                            press: Press::Left,
                            ..
                        }) => {
                            *down = session.with_dialog(|d| d.tree.at(at)).flatten();
                            session.with_window(|w| capture(w, mail, true));
                        }
                        Event::Pointer(Pointer::Up {
                            at,
                            press: Press::Left,
                        }) => {
                            session.with_window(|w| capture(w, mail, false));
                            if let Some(id) = down.take()
                                && session.with_dialog(|d| d.tree.at(at)) == Some(Some(id))
                            {
                                if session.with_dialog(|d| Some(id) == d.maximise) == Some(true) {
                                    session.with_window(|w| w.act(ui::frame::Button::Maximise));
                                } else {
                                    session.press(id)
                                }
                            }
                        }
                        Event::Uncaptured => *down = None,
                        Event::Resized {
                            size: (width, height),
                            ..
                        } if width > 0 && height > 0 => {
                            if let Some(caption) = session
                                .with_dialog(|d| -> Drawn<_> {
                                    let room = Room {
                                        width,
                                        height,
                                        ..d.room
                                    };
                                    let title = d.name().to_owned();
                                    d.arrange(
                                        &surface.setter,
                                        measure(&surface.setter, room),
                                        room,
                                        &title,
                                    )?;
                                    canvas.resize(width as u32, height as u32, room.scale);
                                    Ok(d.caption())
                                })
                                .transpose()?
                            {
                                session.with_window(|w| w.set_caption(caption));
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(answer) = session.take(session.ticket) {
                    // The input context owns the last window reference after
                    // Session tears down the pair. Release the hold before restore.
                    drop(editing.take());
                    live.focus = session.restore(&s.shell.tree);
                    ResultOf::Dialog(answer, session.checked())
                } else {
                    if live.key == "own" {
                        // A validation refusal may wrap to another line. Keep the existing
                        // tree, selection and editor while giving the note its measured height.
                        if let Some((room, caption)) = session
                            .with_dialog(|d| -> Drawn<_> {
                                if !d.tree.is_stale(d.room) {
                                    return Ok(None);
                                }
                                let mut room = d.room;
                                let m = measure(&surface.setter, room);
                                room.height = d.tree.tall(room.width, m);
                                let title = d.name().to_owned();
                                d.arrange(&surface.setter, m, room, &title)?;
                                Ok(Some((room, d.caption())))
                            })
                            .transpose()?
                            .flatten()
                        {
                            session.with_window(|w| {
                                let size = (
                                    room.width as f32 / room.scale,
                                    room.height as f32 / room.scale,
                                );
                                w.set_sizes(Sizes::new(size, size));
                                let mut area = w.place();
                                area.y = (area.y + (area.h - room.height) / 2)
                                    .min((work.y + work.h) - room.height)
                                    .max(work.y);
                                area.h = room.height;
                                w.move_to(area);
                                w.set_caption(caption)
                            });
                            canvas.resize(room.width as u32, room.height as u32, room.scale);
                        }
                    }
                    session
                        .with_window(|w| {
                            session
                                .with_dialog(|d| {
                                    floats.update(w, surface, drawing, &s.clock, &d.tree, d.room)
                                })
                                .transpose()
                        })
                        .transpose()?;
                    let shown = session
                        .with_dialog(|d| {
                            d.tree.settle(&s.clock);
                            d.tree.change_all(Change::Look);
                            let areas = d.tree.take_dirty();
                            let ground = surface.skin.colour(Token::Canvas);
                            canvas.draw(s.clock.now(), &areas, &mut |p, area| {
                                p.fill(area, ground);
                                d.tree.paint(
                                    &Paint {
                                        painter: p,
                                        skin: &surface.skin,
                                        setter: &surface.setter,
                                        clock: &s.clock,
                                        flow: d.room.flow,
                                        text: TextSize::default(),
                                        ground,
                                    },
                                    area,
                                );
                            })
                        })
                        .transpose()?;
                    if matches!(shown, Some(Shown::Yes)) {
                        session.with_window(|w| w.drawn());
                    }
                    if let Some(edit) = editing {
                        edit.follow(session);
                    }
                    session.show()?;
                    session.with_dialog(|d| {
                        if reader.is_asked() || floats.active() {
                            let (nodes, focus) = providers.borrow_mut().read(
                                &d.tree,
                                &s.clock,
                                d.name(),
                                d.focus,
                                d.room.flow,
                            );
                            providers.borrow_mut().publish(reader, &nodes, focus)
                        }
                    });
                    return Ok(());
                }
            }
        };
        let Live {
            page,
            key,
            focus,
            control,
            tab,
            kind,
        } = self.live.take().unwrap();
        drop(kind);
        // A resize can replace the tree while the question is up. An old NodeId
        // can name a different widget in the replacement tree.
        let restored = match control {
            Some(name) => s.shell.nodes.id(name),
            None => focus,
        };
        if let Some(id) = restored
            && tab == surface.book.current()
            && s.shell.tree.holds(id)
            && owner.foreground()
            && owner.visible()
            && owner.enabled()
        {
            s.router.focus(&mut s.shell, &s.clock, id, By::Keyboard);
        }
        surface
            .book
            .deliver(page, Message::Answered(key, answer), data);
        Ok(())
    }
}

fn observe(
    session: &Session,
    clock: &Clock,
    hover: &mut Option<car_ui::tree::NodeId>,
    down: Option<car_ui::tree::NodeId>,
    event: &Event,
) {
    use car_ui::{
        controls::{Control, Input, Where, check::Check},
        dialog::{AnswerButton, Dialog},
        tree::NodeId,
    };
    let feed = |d: &mut Dialog, id: NodeId, input: Input| {
        let at = Where {
            clock,
            rect: d.tree.rect(id),
            flow: d.room.flow,
            scale: d.room.scale,
        };
        d.tree
            .change::<AnswerButton>(id, |b| b.handle(at, input).change);
        d.tree
            .change::<Spoken<Check>>(id, |b| b.0.handle(at, input).change);
        d.tree
            .change::<CaptionButton>(id, |b| b.handle(at, input).change);
    };
    session.with_dialog(|d| match event {
        Event::Pointer(Pointer::Down {
            at,
            press: Press::Left,
            ..
        }) => {
            if let Some(id) = d.tree.at(*at) {
                if d.stops().contains(&id) {
                    d.focus(clock, id, By::Pointer)
                }
                feed(d, id, Input::Down(*at))
            }
        }
        Event::Pointer(Pointer::Moved(at)) => {
            let next = down.or_else(|| d.tree.at(*at));
            if *hover != next
                && let Some(id) = hover.take()
            {
                feed(d, id, Input::Leave)
            }
            *hover = next;
            if let Some(id) = next {
                feed(d, id, Input::Move(*at))
            }
        }
        Event::Pointer(Pointer::Up {
            at,
            press: Press::Left,
        }) => {
            if let Some(id) = down {
                feed(d, id, Input::Up(*at))
            }
        }
        Event::Uncaptured | Event::Focus(false) | Event::Pointer(Pointer::Left) => {
            if let Some(id) = hover.take() {
                feed(d, id, Input::Leave)
            }
            if let Some(id) = down
                && !matches!(event, Event::Pointer(Pointer::Left))
            {
                feed(d, id, Input::Lost)
            }
        }
        Event::Pointer(Pointer::Wheel {
            at,
            notches,
            across: false,
            ..
        }) => {
            let mut node = d.tree.at(*at);
            while let Some(id) = node {
                if d.tree.page(id).is_some() {
                    d.tree.scroll(id, |p| {
                        p.wheel(
                            clock,
                            (120. * notches) as i32,
                            car_ui::scroll::Wheel::system(),
                        )
                    });
                    break;
                }
                node = d.tree.holder(id)
            }
        }
        _ => {}
    });
}
