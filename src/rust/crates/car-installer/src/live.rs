//! The program loop and the owned variant used by the Dashboard.
use crate::{
    Flow, Shortcut,
    carrier::{self, Carried},
    input::Response,
    look::{self, Look},
    native::Native,
    runner::{Delivery, Run},
    window::{Action, Close, Effect, Window},
};
use car_platform::{
    cmdline, kernel,
    spawn::{Spawn, SystemStarter},
    ui::{
        Drawn, desktop,
        dpi::PerMonitor,
        installer,
        r#loop::{self as events, Going, Until},
        peer,
        screen::Screens,
        taskbar,
        window::{
            Event, Id, Receiver, Show, Window as Handle,
            modal::{Observer, Signal},
        },
    },
};
use car_ui::{clock::Pace, edit::Clicks, scroll::Wheel};
use std::{
    cell::RefCell,
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};

const DASHBOARD: &str = "CodexAutoResumeSettings.exe";

fn relaunch(
    inside: bool,
    outside: bool,
    args: &[String],
    start: impl FnOnce(&str) -> bool,
) -> bool {
    if inside && !outside {
        let mut line = cmdline::quote_all(args);
        if !line.is_empty() {
            line.push(' ')
        }
        line.push_str("--outside");
        return start(&line);
    }
    false
}

pub fn setup(archive: Carried<'static>, args: Vec<String>, outside: bool) -> i32 {
    let host = kernel::host_app(None, None);
    if relaunch(host.family.is_some(), outside, &args, desktop::outside) {
        return 0;
    }
    let Ok(zip) = archive.bytes.archive() else {
        car_platform::setup::tell(&format!(
            "This setup program stops here: {}",
            carrier::unreadable()
        ));
        return carrier::NOT_UNPACKED;
    };
    let root = carrier::home();
    let mut facts = look::facts(&root, zip.edition(), zip.version());
    facts.shortcut = look::shortcut(&root);
    facts.inside = host.app;
    let mut flow = Flow::setup(facts, &refs(&args));
    let words = Look::read(&root).words(true);
    if flow.upgrade() && flow.mode == crate::Mode::Install && !flow.maintaining {
        flow.notes = zip.notes(words.0);
    }
    let result = present(Window::new(flow, words), None, move |answered, updates| {
        archive.logged(&answered.switches(&refs(&args)), &mut |d| updates.tell(d))
    });
    match result {
        Ok(done) => {
            if done.dashboard {
                open_dashboard(&root)
            }
            done.code.unwrap_or(crate::CANCELLED)
        }
        Err(_) => carrier::NOT_STARTED,
    }
}

fn refs(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}
fn once(there: bool, hand: impl FnOnce() -> bool, starting: impl FnOnce() -> bool) -> bool {
    there && !hand() && !starting()
}
#[test]
fn a_live_packaged_ancestor_relaunches_the_window_once() {
    use std::collections::HashMap;
    const FAMILY: &str = "ExampleApp_123456789abcd";
    let packaged = || Some(FAMILY.to_string());
    let mut table = HashMap::from([
        (3, (2, 30, None)),
        (2, (1, 20, None)),
        (1, (0, 10, packaged())),
    ]);
    let host = kernel::host_verdict(3, &table, None);
    assert_eq!(host.family, packaged());
    assert_eq!(host.app.as_deref(), Some("ExampleApp"));
    for row in [
        (0, 10, None),
        (0, 31, packaged()),
        (0, 0, packaged()),
        (2, 10, None),
    ] {
        table.insert(1, row);
        assert_eq!(kernel::decide_host(3, &table), None);
    }
    let mut table: HashMap<_, _> = (0..=33).map(|n| (n, (n + 1, 1, None))).collect();
    table.insert(33, (0, 1, packaged()));
    assert_eq!(kernel::decide_host(0, &table), None);
    assert_eq!(kernel::decide_host(1, &table), packaged());
    let args = ["-PluginName".into(), "sample".into()];
    assert!(!relaunch(false, false, &args, |_| panic!()));
    assert!(!relaunch(true, true, &args, |_| panic!()));
    for allowed in [false, true] {
        assert_eq!(
            relaunch(true, false, &args, |line| {
                assert_eq!(line, r#""-PluginName" "sample" --outside"#);
                allowed
            }),
            allowed
        );
    }
}

#[test]
fn dashboard_is_started_only_when_neither_open_nor_starting() {
    assert!(!once(false, || panic!(), || panic!()));
    assert!(!once(true, || true, || panic!()));
    assert!(!once(true, || false, || true));
    assert!(once(true, || false, || false));
}
fn open_dashboard(home: &Path) {
    let exe = home.join(DASHBOARD);
    let Some(name) = exe.to_str() else { return };
    if !once(
        exe.is_file(),
        || peer::to_an_open_one(name, None, None),
        || peer::runs_already(name),
    ) {
        return;
    }
    let start = Spawn::new([name]).with_program_quoted().with_cwd(home);
    if let Ok(child) = SystemStarter.launch(&start) {
        installer::allow_foreground(child.id())
    }
}

#[derive(Default)]
struct Mail(VecDeque<Event>);
impl Receiver for Mail {
    fn event(&mut self, _: Id, event: Event) {
        self.0.push_back(event)
    }
}

#[derive(Default)]
struct Parent(RefCell<VecDeque<Close>>);
impl Observer for Parent {
    fn notify(&self, _: bool, event: Signal) {
        match event {
            Signal::Shutdown => self.0.borrow_mut().push_back(Close::Shutdown),
            Signal::Gone | Signal::ReceiverGone | Signal::Close => {
                self.0.borrow_mut().push_back(Close::Owner)
            }
            _ => {}
        }
    }
    fn input(&self, _: &Event) -> bool {
        false
    }
    fn fading(&self) -> bool {
        false
    }
}

enum Message {
    Tell(Delivery),
    Notes(Option<String>, mpsc::Sender<bool>),
    Changed(i32, String),
}

/// Work owns no UI object. Questions wait on the worker, never on the window.
pub struct Updates(mpsc::Sender<Message>);
impl Updates {
    pub fn tell(&self, d: Delivery) {
        let _ = self.0.send(Message::Tell(d));
    }
    pub fn line(&self, s: &str) {
        self.tell(Delivery::Line(s.into()))
    }
    pub fn ask(&self, notes: Option<String>) -> bool {
        let (send, receive) = mpsc::channel();
        self.0.send(Message::Notes(notes, send)).is_ok() && receive.recv() == Ok(true)
    }
}

#[derive(Default)]
struct Follow {
    last: Option<Duration>,
    alone: Option<Duration>,
    aside: bool,
}
impl Follow {
    fn consider(&mut self, now: Duration, found: bool, running: bool) -> Option<bool> {
        if !running || found {
            self.alone = None
        } else if self.aside
            && now.saturating_sub(*self.alone.get_or_insert(now)) < Duration::from_secs(10)
        {
            return None;
        }
        let hide = running && found;
        if self.aside == hide {
            return None;
        }
        self.aside = hide;
        Some(hide)
    }
    fn tick(&mut self, n: &Native, now: Duration) {
        let s = n.scene.borrow();
        let Some(folder) = &s.window.notices.handed_to else {
            return;
        };
        let running = s.window.running();
        if running
            && self
                .last
                .is_some_and(|t| now.saturating_sub(t) < Duration::from_millis(250))
        {
            return;
        }
        self.last = Some(now);
        let next = if running {
            peer::shown_from(folder, DASHBOARD)
        } else {
            None
        };
        drop(s);
        match self.consider(now, next.is_some(), running) {
            Some(true) => {
                if let Some(handle) = next {
                    n.handle.hand_front(handle)
                }
                n.handle.show(Show::Hidden)
            }
            Some(false) => n.handle.show(Show::Beside),
            None => {}
        }
    }
}

struct Session<F> {
    task: Option<F>,
    send: mpsc::Sender<Message>,
    answer: Option<mpsc::Sender<bool>>,
    root: PathBuf,
    run: Run,
}
impl<F: FnOnce(Flow, &Updates) -> i32 + Send + 'static> Session<F> {
    fn effect(&mut self, n: &mut Native, effect: Effect) {
        match effect {
            Effect::Start => {
                let Some(work) = self.task.take() else { return };
                let send = self.send.clone();
                let flow = n.scene.borrow().window.flow.clone();
                let root = self.root.clone();
                let updates = Updates(send);
                let result = car_machine::stack::try_spawn_deep("setup run", move || {
                    let end = catch_unwind(AssertUnwindSafe(|| {
                        let code = work(flow, &updates);
                        let shortcut = code == 0 && look::shortcut(&root);
                        Delivery::Ended { code, shortcut }
                    }))
                    .unwrap_or(Delivery::Ended {
                        code: crate::NOT_STARTED,
                        shortcut: false,
                    });
                    updates.tell(end)
                });
                if result.is_err() {
                    self.run.tell(Delivery::Ended {
                        code: crate::NOT_STARTED,
                        shortcut: false,
                    })
                }
            }
            Effect::Shortcut(change) => self.shortcut(n, change),
            Effect::Guide => installer::guide(),
            Effect::Answer(yes) => {
                if let Some(reply) = self.answer.take() {
                    let _ = reply.send(yes);
                }
            }
            Effect::Language | Effect::Closed | Effect::None => {}
        }
    }
    fn shortcut(&self, n: &mut Native, change: Shortcut) {
        let send = self.send.clone();
        let root = self.root.clone();
        if car_machine::stack::try_spawn_deep("setup shortcut", move || {
            let (code, said) = catch_unwind(|| crate::install::shortcut::change(&root, change))
                .unwrap_or((1, String::new()));
            let _ = send.send(Message::Changed(code, said));
        })
        .is_err()
        {
            n.deliver(|w, c| w.changed(c, 1, ""));
        }
    }
    fn turn(&mut self, n: &mut Native, receive: &mpsc::Receiver<Message>) {
        for message in receive.try_iter().take(1024) {
            match message {
                Message::Tell(d) => self.run.tell(d),
                Message::Notes(notes, answer) => {
                    n.deliver(|w, c| {
                        w.ask(c, notes);
                        Effect::None
                    });
                    if n.scene.borrow().window.page == crate::Page::Notes && self.answer.is_none() {
                        self.answer = Some(answer)
                    } else {
                        let _ = answer.send(false);
                    }
                }
                Message::Changed(code, said) => {
                    n.deliver(|w, c| w.changed(c, code, &said));
                }
            }
        }
        if self.run.waiting() {
            n.deliver(|w, c| self.run.hear(w, c));
        }
    }
    fn respond(&mut self, n: &mut Native, response: Response, event: Option<&Event>) -> Drawn<()> {
        if let Some(action) = response.menu {
            menu(n, action, event)?
        }
        self.effect(n, response.effect);
        Ok(())
    }
}

fn menu(n: &mut Native, action: Action, event: Option<&Event>) -> Drawn<()> {
    use car_platform::ui::{clipboard, popup};
    use car_ui::{layout::Flow, tree::Change};
    let s = n.scene.borrow();
    let Some(id) = s.view.node(action) else {
        return Ok(());
    };
    let Some(edit) = s.view.tree.get::<crate::log::Log>(id) else {
        return Ok(());
    };
    let choices = edit.menu(false);
    let mouse = if let Some(Event::Menu(at)) = event {
        *at
    } else {
        None
    };
    let p = edit.menu_at(mouse)?;
    let room = s.view.room;
    let place = n.handle.place();
    let at = (
        place.x + (p.x * room.scale).round() as i32,
        place.y + (p.y * room.scale).round() as i32,
    );
    let mut items = Vec::new();
    for (i, m) in choices.iter().enumerate() {
        if m.rule_before {
            items.push(popup::Entry {
                title: String::new(),
                enabled: false,
                checked: false,
                rule: true,
                command: 0,
                children: vec![],
            })
        }
        let title = if m.shortcut.is_empty() {
            m.label.clone()
        } else {
            format!("{}\t{}", m.label, m.shortcut)
        };
        items.push(popup::Entry {
            title,
            enabled: m.enabled,
            checked: false,
            rule: false,
            command: i + 1,
            children: vec![],
        });
    }
    drop(s);
    if let Some(index) = popup::native_menu(&n.handle, &items, at, room.flow == Flow::RightToLeft)
        && let Some(choice) = choices.get(index - 1).filter(|m| m.enabled)
    {
        n.scene
            .borrow_mut()
            .view
            .tree
            .change::<crate::log::Log>(id, |editor| {
                editor.run(choice.action, &mut clipboard::System(n.handle.number()));
                Some(Change::Look)
            });
    }
    Ok(())
}

fn mouse(scale: f32) -> Clicks {
    let (lines, millis, w, h) = installer::mouse();
    Clicks {
        wheel: if lines == u32::MAX {
            Wheel::Page
        } else {
            Wheel::Lines(lines)
        },
        interval: Duration::from_millis(millis.into()),
        width: w as f32 / scale,
        height: h as f32 / scale,
    }
}
pub struct Finished {
    pub code: Option<i32>,
    pub dashboard: bool,
}

pub fn present(
    mut window: Window,
    owner: Option<&Handle>,
    work: impl FnOnce(Flow, &Updates) -> i32 + Send + 'static,
) -> Drawn<Finished> {
    let _aware = PerMonitor::enter();
    let screens = Screens::now();
    let bounds = owner.map(Handle::place).unwrap_or_else(desktop::pointer);
    let Some(monitor) = screens.of(bounds) else {
        return Ok(Finished {
            code: Some(crate::NOT_STARTED),
            dashboard: false,
        });
    };
    let root = PathBuf::from(&window.flow.facts.home);
    let look = Look::read(&root);
    let (theme, motion, scale) = look.display(monitor);
    let mut clicks = mouse(scale);
    let mail = Rc::new(RefCell::new(Mail::default()));
    let icons = taskbar::Icon::installed(&root.join("codex-auto-resume.ico"));
    let parent = Rc::new(Parent::default());
    let observer: Rc<dyn Observer> = parent.clone();
    window.modal = owner.is_some();
    let _held = owner.map(|o| {
        o.observe(&observer, true);
        o.hold_input()
    });
    let mut native = Native::prepare_for(
        window,
        &mail,
        theme,
        scale,
        monitor.work,
        motion,
        (icons.as_ref(), owner),
    )?;
    let n = &mut native;
    let watch = installer::Watch::attach(&n.handle);
    let (send, receive) = mpsc::channel();
    let mut session = Session {
        task: Some(work),
        send,
        answer: None,
        root,
        run: Run::default(),
    };
    let mut follow = Follow::default();
    let start = Instant::now();
    let initial = n.show()?;
    session.effect(n, initial);
    n.handle.come_forward();
    loop {
        let s = n.scene.borrow();
        if s.window.closed {
            return Ok(Finished {
                code: s.window.code,
                dashboard: s.window.open_dashboard(),
            });
        }
        watch.keep_visible(s.window.running() || s.window.modal);
        drop(s);
        if let Going::Over(code) = events::pump() {
            if owner.is_some() {
                events::stop(code)
            }
            return Ok(Finished {
                code: Some(code),
                dashboard: false,
            });
        }
        for why in parent.0.take() {
            n.deliver(|w, _| w.close(why));
        }
        let now = start.elapsed();
        n.tick(now);
        let batch = std::mem::take(&mut mail.borrow_mut().0);
        for event in batch {
            if matches!(event, Event::Close) {
                let why = match watch.take() {
                    installer::Close::User => Close::User,
                    installer::Close::TaskManager => Close::TaskManager,
                    installer::Close::Owner => Close::Owner,
                };
                let effect = n.deliver(|w, _| w.close(why));
                session.effect(n, effect);
                continue;
            }
            if matches!(event, Event::Scaled(_) | Event::Around(_))
                && let Some(m) = Screens::now().of(n.handle.place())
            {
                let (theme, motion, scale) = look.display(m);
                {
                    let mut scene = n.scene.borrow_mut();
                    scene.clock.set_motion(motion);
                    if scene.skin.theme() != &theme {
                        let frame = car_ui::chrome::framed(&theme);
                        n.handle.dress(
                            frame.look,
                            theme.appearance() == car_ui::theme::Appearance::Dark,
                        );
                        scene.skin.set_theme(theme);
                    }
                }
                clicks = mouse(scale);
                n.refit(scale, m.work);
            }
            let response = n.event(&event, &clicks)?;
            session.respond(n, response, Some(&event))?;
        }
        for request in n.access.take_requests() {
            let response = n.request(request)?;
            session.respond(n, response, None)?;
        }
        session.turn(n, &receive);
        follow.tick(n, now);
        if n.scene.borrow().window.closed {
            continue;
        }
        if n.handle.seen() {
            n.paint()?;
        }
        let s = n.scene.borrow();
        let wait = if s.window.running() {
            crate::runner::HEAR_INTERVAL
        } else {
            Duration::from_millis(250)
        };
        let pace = s.clock.take_pace();
        drop(s);
        events::rest(match pace {
            Pace::Frame => Until::Frame(&[]),
            Pace::Breath => Until::Time(wait.min(car_ui::clock::BREATH)),
            Pace::Still => Until::Time(wait),
        })
    }
}

#[test]
fn follows_only_until_the_other_window_is_gone_or_the_run_ends() {
    let mut f = Follow::default();
    let time = Duration::from_secs;
    assert_eq!(f.consider(time(0), true, true), Some(true));
    assert_eq!(f.consider(time(1), false, true), None);
    assert_eq!(f.consider(time(10), false, true), None);
    assert_eq!(f.consider(time(11), false, true), Some(false));
    assert_eq!(f.consider(time(12), true, true), Some(true));
    assert_eq!(f.consider(time(13), true, false), Some(false));
}
