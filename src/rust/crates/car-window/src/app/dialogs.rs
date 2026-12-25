//! One modal session per owner. The main pump remains in app::open.
use super::*;
use crate::page::{Ask, Key, ResultOf, measure};
use car_ui::dialog::Session;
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
        session: Rc<Session>,
        mail: Rc<RefCell<Mail>>,
        canvas: Box<Canvas>,
        down: Option<car_ui::tree::NodeId>,
        hover: Option<car_ui::tree::NodeId>,
        reader: Rc<access::Access>,
    },
}
impl Host {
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
            && let Some((page, key, ask)) = surface.book.dialogs.pop_front()
        {
            let focus = s.router.focus;
            let open = || -> Drawn<Kind> {
                Ok(match ask {
                    Ask::Windows(request) => {
                        let hold = Box::new(owner.hold_input());
                        let handle = owner.number();
                        let (tx, rx) = mpsc::channel();
                        let _ = std::thread::Builder::new()
                            .name("window picker".into())
                            .spawn(move || {
                                if let Ok(reply) = std::panic::catch_unwind(|| request.ask(handle))
                                {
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
                        let reader = session
                            .with_window(|window| {
                                desktop::listen(window, surface.locale, move |a, w, l| {
                                    weak.upgrade()?
                                        .with_dialog(|d| {
                                            a.get_object(w, l, || {
                                                access::read(&d.tree, &clock, d.name(), d.focus)
                                            })
                                        })
                                        .flatten()
                                })
                            })
                            .unwrap()?;
                        Kind::Own {
                            reader,
                            hover: None,
                            session,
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
                session,
                mail,
                canvas,
                down,
                hover,
                reader,
            } => {
                surface
                    .book
                    .dialog(live.page, live.key, session, None, data);
                let events = std::mem::take(&mut mail.borrow_mut().0);
                for event in events {
                    let event = input::to_tree(event, surface.room.scale / owner.dpi().scale());
                    surface
                        .book
                        .dialog(live.page, live.key, session, Some(&event), data);
                    observe(session, &s.clock, hover, *down, &event);
                    match event {
                        Event::Woken => {
                            for request in reader.take_requests() {
                                if let Some((id, act)) = session
                                    .with_dialog(|d| {
                                        access::perform(&mut d.tree, &s.clock, request)
                                    })
                                    .flatten()
                                {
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
                            session.with_window(|w| w.capture(true));
                        }
                        Event::Pointer(Pointer::Up {
                            at,
                            press: Press::Left,
                        }) => {
                            session.with_window(|w| w.capture(false));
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
                    live.focus = session.restore(&s.shell.tree);
                    ResultOf::Dialog(answer, session.checked())
                } else {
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
                    session.show()?;
                    session.with_dialog(|d| {
                        reader.update(|| access::read(&d.tree, &s.clock, d.name(), d.focus))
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
                            car_ui::scroll::Wheel::Lines(3),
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
