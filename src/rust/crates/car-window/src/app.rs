//! The application owns the UI thread. No page pumps messages.
#[cfg(test)]
mod tests;

mod input;
mod preferences;
mod replacement;

use crate::{
    bridge::{Answer, Client, Process},
    data::{Data, Read},
    header::{COMMANDS, Layout, Shell},
    hero::Hero,
    plug::WindowPlug,
    reopen::{self, Request},
    start::{self, Start, View},
};
use car_platform::{
    registry::WinRegistry,
    ui::{
        self, Drawing, Drawn, Pixels, desktop,
        device::{Canvas, Driver, Shown},
        dpi::{Dpi, PerMonitor},
        frame::{Sizes, Stance},
        r#loop::{self as events, Going, Until},
        screen::{self, Screens},
        text::{Reading, Typesetter},
        window::{Cursor, Event, Id, Kind, Plan, Receiver, Show, Window},
    },
};
use car_ui::{
    access,
    chrome::{self, CaptionButton, Spoken},
    clock::{Clock, Motion, Pace, Quiet},
    controls::{By, tab::Tab},
    layout::{Flow, Measuring},
    light::Light,
    paint::Skin,
    theme::{Appearance, TextSize, Token},
    tree::{Change, Label, Paint, Room},
};
use input::{Action, Router};
use preferences::Preferences;
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::Path,
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const TITLE: &str = "Codex Auto Resume";

pub fn run(args: &[String], plug: &dyn WindowPlug) -> i32 {
    let request = match start::parse_with(args, |a, r| plug.argument(a, r)) {
        Err(_) => return 2,
        Ok(Start::Window(request)) => request,
        Ok(Start::Uninstall { .. } | Start::Progress(_)) => return 1, // car-installer (W4)
    };
    let Ok(exe) = std::env::current_exe() else {
        return 1;
    };
    let Some(root) = exe.parent() else { return 1 };
    let _aware = PerMonitor::enter();
    desktop::identify("CodexAutoResume.Settings");
    if let Some(ask) = start::hand_over(args, &request, false)
        && start::ask_peer(&exe, &ask)
    {
        return 0;
    }
    let view = start::outside(args, false, start::host, desktop::outside);
    if view == View::Relaunched {
        return 0;
    }
    if !start::core(root).is_file() {
        desktop::error(
            TITLE,
            &format!(
                "Codex Auto Resume is not installed in this location.\r\n\r\n{}",
                root.display()
            ),
        );
        return 1;
    }
    match open(root, request, plug, view) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[derive(Default)]
struct Mail(VecDeque<Event>);
impl Receiver for Mail {
    fn event(&mut self, _: Id, event: Event) {
        self.0.push_back(event)
    }
}

fn stamp(root: &Path) -> u64 {
    let Ok(m) = root.join("config/settings.json").metadata() else {
        return 0;
    };
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| {
            (d.as_nanos() as u64 / 100)
                .wrapping_mul(31)
                .wrapping_add(m.len())
        })
}

fn opening(work: Pixels, dpi: Dpi, request: &Request) -> Pixels {
    let min = (dpi.pixels(800.).min(work.w), dpi.pixels(420.).min(work.h));
    if let Some(at) = request.bounds {
        return reopen::place(at, work, min, request.frame);
    }
    let size = (dpi.pixels(1000.).min(work.w), dpi.pixels(618.).min(work.h));
    let (x, y) = screen::centred(work, size, work);
    Pixels::new(x, y, size.0, size.1)
}

fn seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn heading(locale: &str, data: &Data, plug: &dyn WindowPlug) -> Hero {
    let mut h = Hero::read(locale, data, seconds());
    plug.hero(&mut h);
    h
}

/// The UIA callbacks take short immutable borrows. The event receiver never
/// calls into Windows and never borrows the page or an open dialog.
struct Scene {
    shell: Shell,
    router: Router,
    clock: Clock,
    hero: Hero,
}
impl Scene {
    fn read(&self) -> (Vec<access::Node<'_>>, Option<access::Key>) {
        access::read(&self.shell.tree, &self.clock, TITLE, self.router.focus)
    }
    fn focus_page(&mut self, name: &str, by: By) {
        if let Some(i) = self.shell.names.iter().position(|&n| n == name) {
            let id = self.shell.tabs[i];
            self.router.focus(&mut self.shell, &self.clock, id, by);
        }
    }
    fn input(&mut self, event: Event, page: &str) -> Option<Action> {
        self.router.route(&mut self.shell, &self.clock, event, page)
    }
    fn invoke(&mut self, request: access::Request) -> Option<Action> {
        let (id, act) = access::perform(&mut self.shell.tree, &self.clock, request)?;
        self.router
            .accessible(&mut self.shell, &self.clock, id, act)
    }
    fn update(&mut self, hero: Hero) {
        if self.hero == hero {
            return;
        }
        let s = &mut self.shell;
        s.tree.change::<Spoken<Light>>(s.light, |l| {
            l.0.set(&self.clock, &hero.headline, hero.light)
        });
        for (id, text) in s.labels.into_iter().zip([&hero.headline, &hero.detail]) {
            s.tree.change::<Label>(id, |l| l.set_text(text))
        }
        self.hero = hero;
    }
}

struct Surface<'a> {
    locale: &'a str,
    plug: &'a dyn WindowPlug,
    skin: Skin,
    setter: Typesetter,
    room: Room,
    commands: [String; 3],
}
impl Surface<'_> {
    fn build(&self, data: &Data, clock: &Clock, hero: &Hero) -> Shell {
        Layout {
            locale: self.locale,
            room: self.room,
            measure: Measuring {
                measure: &self.setter,
                text: TextSize::default(),
                scale: self.room.scale,
            },
            theme: self.skin.theme(),
            clock,
            commands: self.commands.clone(),
            dirty: false,
            note: false,
        }
        .build(data, hero, self.plug)
    }
    fn rebuild(&self, s: &mut Scene, data: &Data, hero: Hero) {
        let mut next = self.build(data, &s.clock, &hero);
        // Retain the previous selection curve across a switch.
        if next.room == s.shell.room {
            for (i, &id) in next.tabs.iter().enumerate() {
                if let Some(old) = s.shell.tree.get::<Spoken<Tab>>(s.shell.tabs[i]) {
                    next.tree.change::<Spoken<Tab>>(id, |tab| {
                        tab.0 = old.0.clone();
                        tab.0.set_chosen(&s.clock, next.names[i] == data.page)
                    });
                }
            }
        }
        s.shell = next;
        s.router = Router::default();
        s.hero = hero;
        s.focus_page(&data.page, By::Pointer);
    }
    fn paint(&self, canvas: &mut Canvas, s: &mut Scene) -> Drawn<Shown> {
        let tree = &mut s.shell.tree;
        tree.settle(&s.clock);
        let areas = tree.take_dirty();
        let ground = self.skin.colour(Token::Canvas);
        canvas.draw(s.clock.now(), &areas, &mut |p, area| {
            p.fill(area, ground);
            tree.paint(
                &Paint {
                    painter: p,
                    skin: &self.skin,
                    setter: &self.setter,
                    clock: &s.clock,
                    flow: self.room.flow,
                    text: TextSize::default(),
                    ground,
                },
                area,
            );
        })
    }
}

fn open(root: &Path, request: Request, plug: &dyn WindowPlug, view: View) -> Drawn<i32> {
    let screens = Screens::now();
    let Some(monitor) = screens.of(request.bounds.unwrap_or_else(desktop::pointer)) else {
        return Ok(1);
    };
    let prefs = Preferences::read(root, &request, monitor, &WinRegistry::current_user());
    let factor = prefs.text.factor();
    let dpi = Dpi::new((monitor.dpi.dots() as f32 * factor).round() as u32);
    let at = opening(monitor.work, dpi, &request);
    let Ok(client) = Client::start(Process::new(root)) else {
        return Ok(1);
    };
    let mut data = Data::new();
    let (tx, rx) = mpsc::channel();
    if let Some((_, call)) = data.drain().pop() {
        let _ = client.ask(call, move |result| {
            let _ = tx.send(result);
        });
    }
    let drawing = Drawing::new()?;
    if let Ok(answer) = rx.recv_timeout(Duration::from_secs(5)) {
        data.complete(Read::Strings, answer, 0)
    }
    let locale = data
        .words
        .as_ref()
        .and_then(|w| w.language.as_str())
        .unwrap_or("en")
        .to_owned();
    let flow = Flow::of(&locale);
    let reading = if flow == Flow::RightToLeft {
        Reading::RightToLeft
    } else {
        Reading::LeftToRight
    };
    let mut quiet = Quiet {
        reduced: prefs.reduced,
        animations_off: !desktop::animations(),
        contrast: prefs.theme.is_contrast(),
        ..Quiet::default()
    };
    let clock = Clock::new(Motion::of(quiet));
    let mail = Rc::new(RefCell::new(Mail::default()));
    let icons = ui::taskbar::Icon::installed(&root.join("codex-auto-resume.ico"));
    let mut window = Window::new(
        Plan {
            kind: Kind::Main,
            title: TITLE,
            at,
            sizes: Sizes::new(
                (monitor.dpi.dips(at.w), monitor.dpi.dips(at.h)),
                (800. * factor, 420. * factor),
            ),
            framed: Some(chrome::framed(&prefs.theme)),
        },
        &mail,
    )?;
    window.set_dark(prefs.theme.appearance() == Appearance::Dark);
    let behind = request.behind(false);
    if behind {
        window.stand_behind_front();
    }
    let mut surface = Surface {
        locale: &locale,
        plug,
        skin: Skin::new(&drawing, prefs.theme),
        setter: Typesetter::new(&drawing, &locale, reading),
        room: Room {
            width: at.w,
            height: at.h,
            scale: dpi.scale(),
            flow,
        },
        commands: COMMANDS.map(|b| window.word(b).unwrap_or_default()),
    };
    let mut canvas = Canvas::new(
        &drawing,
        window.host(),
        Driver::Hardware,
        at.w as u32,
        at.h as u32,
        dpi.scale(),
    );
    let (post, answers) = window.waker().channel::<(Read, Answer)>();
    data.load(
        request.page.as_deref().unwrap_or("overview"),
        request.section.as_deref().unwrap_or("general"),
        stamp(root),
        0,
    );
    let mut hero = heading(&locale, &data, plug);
    preferences::local_version(root, &mut hero);
    let shell = surface.build(&data, &clock, &hero);
    window.set_caption(shell.header.caption.clone());
    let mut initial = Scene {
        shell,
        clock,
        hero,
        router: Router::default(),
    };
    let target = request
        .focus
        .as_deref()
        .and_then(|s| s.strip_prefix("page."))
        .unwrap_or(&data.page);
    initial.focus_page(target, By::Pointer);
    if let Some([restore, save]) = initial.shell.footer
        && let Some(which @ ("restore" | "save")) = request.focus.as_deref()
    {
        initial.router.focus(
            &mut initial.shell,
            &initial.clock,
            if which == "restore" { restore } else { save },
            By::Keyboard,
        );
    }
    let state = Rc::new(RefCell::new(initial));
    let weak = Rc::downgrade(&state);
    let access = desktop::listen(&window, &locale, move |a, w, l| {
        let state = weak.upgrade()?;
        let s = state.try_borrow().ok()?;
        a.get_object(w, l, || s.read())
    })?;
    let mut taskbar = ui::taskbar::Button::new(window.number());
    if let Some(icons) = &icons {
        taskbar.originals(icons)
    }
    let mut mark = chrome::TaskbarMark::default();
    window.show(if behind {
        Show::Beside
    } else if request.maximized {
        Show::Maximised
    } else {
        Show::Normal
    });
    if behind {
        window.stand_behind_front();
    } else if request.front(false) {
        window.come_forward();
    }
    let start = Instant::now();
    let mut tick = Duration::from_secs(1);
    let mut first = true;
    let mut busy_hold = input::BusyHold::default();
    let mut repaint = true;
    let mut rebuild = false;
    let mut follow = replacement::Follow::new(&request, surface.skin.theme(), at, &data);
    let mut handoff = None::<replacement::Replacement>;
    let mut hold = None;
    let mut row = request.row;
    data.stuck = if let View::Stuck(family) = view {
        Some(family)
    } else {
        None
    };
    loop {
        if let Going::Over(code) = events::pump() {
            return Ok(code);
        }
        if let Some(next) = handoff.as_mut() {
            match next.poll() {
                reopen::Handoff::Close => return Ok(0),
                reopen::Handoff::Resume => {
                    handoff = None;
                    drop(hold.take());
                    follow.resume();
                    tick = start.elapsed() + Duration::from_secs(1);
                }
                reopen::Handoff::Hold(ms) => {
                    events::rest(Until::Time(Duration::from_millis(ms)));
                    continue;
                }
            }
        }
        let now = start.elapsed();
        let ms = now.as_millis() as u64;
        state.borrow().clock.tick(now);
        let mut actions = vec![];
        let batch = std::mem::take(&mut mail.borrow_mut().0);
        for event in batch {
            match event {
                Event::Close | Event::EndSession => return Ok(0),
                Event::Fault(_) => return Ok(1),
                Event::Seen(seen) => {
                    quiet.unseen = !seen;
                    state.borrow().clock.set_motion(Motion::of(quiet));
                    if seen {
                        state.borrow_mut().shell.tree.change_all(Change::Look);
                        repaint = true
                    }
                }
                Event::Resized { size: (w, h), .. } if w > 0 && h > 0 => {
                    surface.room.width = w;
                    surface.room.height = h;
                    rebuild = true;
                }
                Event::Around(ui::window::Around::Settings) => {
                    quiet.animations_off = !desktop::animations();
                    state.borrow().clock.set_motion(Motion::of(quiet));
                    if let Some(map) = data.observed.as_ref().or(data.settings.as_ref()) {
                        follow.observe(map, false, monitor)
                    }
                    repaint = true;
                }
                Event::Scaled(d) => {
                    surface.room.scale = d.scale() * factor;
                    surface.setter.forget();
                    surface.skin.forget();
                    rebuild = true;
                }
                Event::Paint => {
                    state.borrow_mut().shell.tree.change_all(Change::Look);
                    repaint = true
                }
                Event::Open(ask) => {
                    if window.enabled() {
                        if let Some(page) = ask.page
                            && page != data.page
                        {
                            data.show(&page, ms);
                            rebuild = true
                        }
                        if ask.row.is_some() {
                            row = ask.row;
                            data.after_change()
                        }
                    }
                    window.come_forward();
                }
                Event::Woken => {
                    for request in access.take_requests() {
                        if let Some(a) = state.borrow_mut().invoke(request) {
                            actions.push(a)
                        }
                    }
                    repaint = true;
                }
                event => {
                    if let Event::Focus(on) = event {
                        data.active = on
                    }
                    let before = state.borrow().router.capture.is_some();
                    if let Some(a) = state.borrow_mut().input(
                        input::to_tree(event, surface.room.scale / window.dpi().scale()),
                        &data.page,
                    ) {
                        actions.push(a)
                    }
                    let captured = state.borrow().router.capture.is_some();
                    if before != captured {
                        window.capture(captured)
                    }
                    repaint = true;
                }
            }
        }
        for a in actions {
            match a {
                Action::Caption(b) => window.act(b),
                Action::Page(name) => {
                    if name == data.page {
                        continue;
                    }
                    data.show(name, ms);
                    rebuild = true
                }
                Action::Refresh => data.f5(),
                // W2d supplies the editors. W2f owns the special days.
                Action::Restore | Action::Save | Action::Pill => {}
            }
        }
        if let Ok(answer) = rx.try_recv() {
            data.complete(Read::Strings, answer, ms);
            follow.late_words(&data);
        }
        for (read, answer) in answers.take() {
            data.complete(read, answer, ms);
            if read == Read::Dashboard {
                plug.snapshot(data.snapshot.as_ref());
                if data.page == "pending" && data.snapshot.is_some() {
                    data.row_request = row.take()
                }
            }
            if read == Read::Observe
                && let Some(map) = &data.observed
            {
                follow.observe(map, false, monitor);
            }
            if read == Read::Settings && !data.settings_failed {
                if let Some(map) = &data.settings {
                    follow.observe(map, true, monitor);
                }
                if data.page == "settings" {
                    data.building_on_screen()
                }
                data.editors_ready();
            }
        }
        if let Some(next) = follow.start(&window, &state.borrow(), &data, plug) {
            handoff = Some(next);
            hold = Some(window.hold_input());
            continue;
        }
        if now >= tick {
            data.tick(ms, stamp(root), false);
            tick = now + Duration::from_secs(1);
        }
        data.preview_due(ms);
        for (read, call) in data.drain() {
            let send = post.clone();
            if client
                .ask(call, move |answer| {
                    let _ = send.send((read, answer));
                })
                .is_err()
            {
                return Ok(1);
            }
        }
        let mut hero = heading(&locale, &data, plug);
        let mut s = state.borrow_mut();
        if hero.version.is_empty() {
            hero.version.clone_from(&s.hero.version);
            hero.edition.clone_from(&s.hero.edition)
        }
        if rebuild || hero.version != s.hero.version || hero.edition != s.hero.edition {
            surface.commands = COMMANDS.map(|b| window.word(b).unwrap_or_default());
            surface.rebuild(&mut s, &data, hero);
            for id in s.shell.captions {
                s.shell.tree.change::<CaptionButton>(id, |b| {
                    b.refresh(&window);
                    Some(Change::Look)
                });
            }
            let caption = s.shell.header.caption.clone();
            drop(s);
            window.set_caption(caption);
            window.capture(false);
            s = state.borrow_mut();
            canvas.resize(
                surface.room.width as u32,
                surface.room.height as u32,
                surface.room.scale,
            );
            rebuild = false;
            repaint = true;
        } else if s.hero != hero {
            s.update(hero);
            repaint = true
        }
        let held = {
            let Scene { shell, clock, .. } = &mut *s;
            busy_hold.follow(shell, clock, data.busy.waiting())
        };
        let cursor = if held == Some(Duration::ZERO) {
            Cursor::Wait
        } else if s.router.hover.is_some_and(|id| s.shell.tabs.contains(&id)) {
            Cursor::Hand
        } else {
            Cursor::Arrow
        };
        let visible = first || window.seen();
        let shown = if visible && repaint {
            repaint = false;
            Some(surface.paint(&mut canvas, &mut s)?)
        } else {
            None
        };
        mark.follow(crate::hero::taskbar(&data, seconds()));
        let next_mark = mark.update(
            &mut taskbar,
            &s.clock,
            quiet,
            window.stance() == Stance::Minimised,
            surface.skin.theme().day().map(|day| day.name()),
        );
        let pace = if visible {
            s.clock.take_pace()
        } else {
            Pace::Still
        };
        drop(s);
        window.set_cursor(cursor);
        if let Some(shown) = shown {
            match shown {
                Shown::Yes => {
                    window.drawn();
                    if first {
                        window.open_to_others(|ask| reopen::accepts(ask, true));
                        first = false
                    }
                }
                Shown::Covered => window.covered(),
            }
            let current = state.borrow();
            access.update(|| current.read());
        }
        if !mail.borrow().0.is_empty() {
            continue;
        }
        let mut wait = tick.saturating_sub(start.elapsed());
        if let Some(remaining) = held.filter(|t| !t.is_zero()) {
            wait = wait.min(remaining)
        }
        if let Some(next) = next_mark {
            wait = wait.min(next)
        }
        match pace {
            Pace::Frame => {
                let handles = canvas.ready().into_iter().collect::<Vec<_>>();
                events::rest(Until::Frame(&handles));
                repaint = true
            }
            Pace::Breath => {
                events::rest(Until::Time(wait.min(car_ui::clock::BREATH)));
                repaint = true
            }
            Pace::Still => events::rest(Until::Time(wait)),
        }
    }
}
