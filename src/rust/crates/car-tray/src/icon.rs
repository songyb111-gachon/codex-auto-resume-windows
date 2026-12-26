//! The shell callbacks and motion clock of TrayIcon.cs. Timers 1, 2 and 3
//! keep the second, the current frame cadence and the hover probe separate.
#[cfg(test)]
use crate::stage::{Image, Placement, Tray, desktop, presence};
use crate::{
    pump::Actions,
    wire::{get, text},
    words::{self, Parts},
};
use car_brand::tray_motion::*;
use car_machine::{
    caught::catch,
    json::{Str, Value},
};
use car_platform::ui::{
    Pixels,
    dpi::PerMonitor,
    tray::{Change, Message},
};
#[cfg(not(test))]
use car_platform::{
    presence,
    ui::{
        desktop,
        taskbar::Icon as Image,
        tray::{Placement, Tray},
    },
};
use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
    time::{Instant, SystemTime},
};
const SECOND: usize = 1;
const FRAME: usize = 2;
const PROBE: usize = 3;
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
pub fn day() -> Option<&'static str> {
    let (y, m, d) = desktop::today();
    car_brand::days::day_look(y, m, d)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Select(bool),
    Double,
    Menu,
    Tip((i32, i32)),
    Hide(bool),
    Move,
    Restart,
    Close,
}
pub fn callback(v4: bool, note: u16, point: (i32, i32)) -> Option<Input> {
    Some(match (v4, note) {
        (true, 0x406) => Input::Tip(point),
        (true, 0x407) => Input::Hide(false),
        (true, 0x200) => Input::Move,
        (true, 0x201 | 0x204) => Input::Hide(true),
        (true, 0x400) | (false, 0x202) => Input::Select(false),
        (true, 0x401) => Input::Select(true),
        (_, 0x203) => Input::Double,
        (_, 0x7b) | (false, 0x205) => Input::Menu,
        _ => return None,
    })
}
#[derive(Default)]
struct Hover {
    heard: bool,
    last: Option<Instant>,
    silent: u8,
    fallback: bool,
    broken: bool,
}
impl Hover {
    fn custom(&self, v4: bool) -> bool {
        v4 && !self.broken && !self.fallback
    }
    fn moved(&mut self, v4: bool, now: Instant) -> bool {
        self.custom(v4) && !self.heard && self.last.replace(now).is_none()
    }
    fn probe(&mut self, now: Instant, over: bool) -> bool {
        let Some(last) = self.last.take() else {
            return false;
        };
        if self.heard || self.broken || (!over && now.duration_since(last).as_secs_f64() >= 1.) {
            return false;
        }
        self.silent += 1;
        self.fallback = self.silent >= 2;
        self.fallback
    }
    fn opened(&mut self) -> bool {
        self.last = None;
        self.silent = 0;
        self.heard = true;
        std::mem::take(&mut self.fallback)
    }
}
#[derive(Default)]
struct Session {
    locked: bool,
    away: bool,
}
impl Session {
    fn update(&mut self, change: usize) -> bool {
        match change {
            7 => self.locked = true,
            8 => self.locked = false,
            2 | 4 => self.away = true,
            1 | 3 => self.away = false,
            _ => return false,
        }
        true
    }
    fn held(&self) -> bool {
        self.locked || self.away
    }
}
#[derive(Default)]
struct Motion {
    frames: Option<IconFrames>,
    pending: Option<Receiver<Result<IconFrames, &'static str>>>,
    key: Option<(i64, [i64; 3])>,
    pace: Option<u32>,
    state: &'static str,
    moving: bool,
}
impl Motion {
    fn build(&mut self, size: i32, look: Option<&'static str>, actions: &Actions) {
        let (tx, rx) = mpsc::channel();
        let bell = actions.waker();
        let started = car_machine::stack::try_spawn_deep("car-frames", move || {
            let result = catch(|| {
                let start = Instant::now();
                let frames = IconFrames::new(size.into(), ICON_MOTION.at("tray_fine").i(), look)?;
                if start.elapsed().as_secs_f64() * 1000. > ICON_MOTION.at("build_budget_ms").f() {
                    return Err("over its time budget");
                }
                Ok(frames)
            })
            .unwrap_or(Err("RuntimeError"));
            let _ = tx.send(result);
            bell.wake();
        });
        if started.is_ok() {
            self.pending = Some(rx)
        } else {
            actions.log.write("tray motion unavailable (RuntimeError)")
        }
    }
    fn pixels(&mut self, elapsed: f64) -> Result<Option<Image>, &'static str> {
        let Some(frames) = &self.frames else {
            return Ok(None);
        };
        let state = Some(self.state);
        let (at, level) = icon_frame(state, elapsed, !self.moving, frames.fine)?;
        let colour = icon_level_colour(icon_head_colour(state)?, level as f64)?;
        if self.key == Some((at, colour)) {
            return Ok(None);
        }
        let image =
            Image::new(frames.size as u32, &frames.compose(at, colour)?).ok_or("RuntimeError")?;
        self.key = Some((at, colour));
        Ok(Some(image))
    }
}

#[derive(Clone, Debug)]
pub struct Content {
    pub catalog: Value,
    pub locale: String,
    pub letters: String,
    pub edition: String,
    pub settings: Value,
    pub snapshot: Value,
}
impl Content {
    pub fn new(event: &Value) -> Self {
        let mut c = Self {
            catalog: Value::Null,
            locale: String::new(),
            letters: String::new(),
            edition: text(event, "edition").into(),
            settings: get(event, "settings").clone(),
            snapshot: Value::Object(Default::default()),
        };
        c.strings(event);
        c
    }
    pub fn strings(&mut self, e: &Value) {
        self.catalog = get(e, "strings").clone();
        self.locale = match text(e, "locale") {
            "" => "en",
            s => s,
        }
        .into();
        self.letters = text(e, "letters").into();
    }
    pub(crate) fn alerts(&self) -> (bool, bool) {
        let s = &self.snapshot;
        let failures = words::flag(s, "failures");
        let unseen = |key| failures && get(s, key) == &Value::Bool(true);
        (unseen("failure_unseen"), unseen("unconfirmed_unseen"))
    }
    pub fn shown(&self, failed: bool, unconfirmed: bool) -> Value {
        let mut map = if let Value::Object(m) = &self.snapshot {
            m.clone()
        } else {
            Default::default()
        };
        map.insert(Str::new("failed"), failed.into());
        map.insert(Str::new("unconfirmed"), unconfirmed.into());
        Value::Object(map)
    }
    pub fn reduced(&self) -> bool {
        get(&self.settings, "reduce_motion") == &Value::Bool(true) || !desktop::animations()
    }
}
fn register(mut notify: impl FnMut(Change, bool) -> bool, hover: &Hover, old: bool) -> bool {
    if !notify(Change::Add, !hover.custom(old)) {
        return false;
    }
    let v4 = notify(Change::Version, false);
    if hover.custom(v4) || hover.custom(old) {
        notify(Change::Modify, !hover.custom(v4));
    }
    v4
}
pub(crate) fn recorded_add(label: &str, calls: &mut Vec<Value>) {
    register(
        |op, system| {
            calls.push(op.recorded(label, system).into());
            true
        },
        &Hover::default(),
        false,
    );
}
pub struct Icon {
    pub tray: Tray,
    pub content: Content,
    actions: Actions,
    version4: bool,
    registered: bool,
    retry_modify: bool,
    hover: Hover,
    session: Session,
    ambient: std::cell::RefCell<car_ui::still::Ambient>,
    motion: Motion,
    placement: Placement,
    epoch: Instant,
    last: String,
    failed: bool,
    unconfirmed: bool,
    pub through: Option<f64>,
}
impl Icon {
    pub fn create(e: &Value, actions: Actions) -> Option<Self> {
        let tray = Tray::new(Path::new(text(e, "icon"))).ok()?;
        let mut this = Self {
            tray,
            actions,
            content: Content::new(e),
            version4: false,
            registered: false,
            retry_modify: false,
            hover: Hover::default(),
            session: Session::default(),
            ambient: Default::default(),
            motion: Motion::default(),
            placement: Placement::default(),
            epoch: Instant::now(),
            last: String::new(),
            failed: false,
            unconfirmed: false,
            through: None,
        };
        this.add();
        this.tray.timer(SECOND, Some(1000));
        if let Some(size) = this.tray.frame_size() {
            this.motion.build(
                size,
                if desktop::contrast().is_some() {
                    None
                } else {
                    day()
                },
                &this.actions,
            );
        }
        Some(this)
    }
    pub fn shown(&self) -> Value {
        self.content.shown(self.failed, self.unconfirmed)
    }
    pub fn parts(&self) -> Parts {
        words::parts(
            &self.shown(),
            &self.content.catalog,
            now(),
            &self.content.edition,
        )
    }
    pub fn unseen(&self) -> bool {
        self.failed || self.unconfirmed
    }
    pub fn held(&self) -> bool {
        let mut ambient = self.ambient.borrow_mut();
        self.session.held() || ambient.still(self.epoch.elapsed(), presence::still)
    }
    /// Something opens now, and is not to start on an answer a second old.
    pub fn ask_again(&self) {
        self.ambient.borrow_mut().again()
    }
    pub fn rect(&self) -> Option<Pixels> {
        self.tray.rect()
    }
    pub fn strings(&mut self, e: &Value) {
        self.content.strings(e);
        self.last.clear()
    }
    pub fn add(&mut self) {
        let tip = self.parts().tooltip();
        let mut success = false;
        self.version4 = register(
            |change, system| {
                let ok = self.tray.notify(change, &tip, system);
                if change != Change::Version {
                    success = ok
                }
                ok
            },
            &self.hover,
            self.version4,
        );
        self.record(success, &tip);
        self.retry_modify = !success && self.version4;
        if !self.registered {
            self.tray.timer(FRAME, None);
            self.motion.pace = None;
        }
    }
    fn record(&mut self, ok: bool, tip: &str) {
        self.retry_modify = !ok;
        self.registered = ok;
        if ok {
            tip.clone_into(&mut self.last)
        } else {
            self.motion.key = None;
        }
    }
    fn modify(&mut self) {
        let tip = self.parts().tooltip();
        let ok = self
            .tray
            .notify(Change::Modify, &tip, !self.hover.custom(self.version4));
        self.record(ok, &tip);
    }
    pub fn tip_failed(&mut self) {
        self.hover.broken = true;
        self.actions
            .log
            .write("tray tip card unavailable (RuntimeError)");
        self.modify();
    }
    pub fn refresh(&mut self, attention: bool) {
        (self.failed, self.unconfirmed) = self.content.alerts();
        let marks = get(&self.content.snapshot, "failures");
        self.through = [
            (self.failed, "failed_at"),
            (self.unconfirmed, "unconfirmed_at"),
        ]
        .into_iter()
        .filter(|(shown, _)| *shown)
        .filter_map(|(_, key)| crate::wire::number(get(marks, key)))
        .reduce(f64::max);
        let shown = self.shown();
        if let Some(frames) = &self.motion.frames {
            let contrast = desktop::contrast().is_some();
            let look = if contrast { None } else { day() };
            if frames.look.as_deref() != look && self.motion.pending.is_none() {
                self.motion.build(frames.size as i32, look, &self.actions)
            }
            self.motion.state = ICON_FOR_LIGHT
                .at(words::light(&shown, now(), attention))
                .s();
            self.motion.moving = icon_frame_ms(Some(self.motion.state), 0., false, 1)
                .ok()
                .flatten()
                .is_some()
                && icon_motion_allowed(
                    self.content.reduced(),
                    contrast,
                    self.held(),
                    false,
                    false,
                    true,
                )
                && !self.placement.hidden()
                && self.rect().is_some();
        }
        self.paint(true);
    }
    fn paint(&mut self, refresh: bool) {
        if !self.registered {
            if !refresh {
                return;
            }
            // A change the shell refused is asked once more, with its picture; then the icon is added again.
            if !self.retry_modify {
                self.add();
                if !self.registered {
                    return;
                }
            }
        }
        let ms = self.epoch.elapsed().as_secs_f64() * 1000.;
        let next = match self.motion.pixels(ms) {
            Ok(frame) => frame.map(Some),
            Err(e) => {
                self.actions.log.write(format!("tray motion failed ({e})"));
                self.motion = Motion::default();
                self.tray.timer(FRAME, None);
                Some(None)
            }
        };
        let system = !self.hover.custom(self.version4);
        if refresh {
            let tip = self.parts().tooltip();
            let again = self.retry_modify;
            let ok = if let Some(frame) = next {
                self.tray.replace(frame, Change::Modify, &tip, system)
            } else if again || self.last != tip {
                self.tray.notify(Change::Modify, &tip, system)
            } else {
                true
            };
            self.record(ok, &tip);
            if again && !ok {
                self.add();
            }
        } else if let Some(frame) = next
            && !self.tray.replace(frame, Change::Frame, "", false)
        {
            self.motion.key = None;
        }
        let pace = self
            .motion
            .frames
            .as_ref()
            .and_then(|f| {
                icon_frame_ms(Some(self.motion.state), ms, !self.motion.moving, f.fine)
                    .ok()
                    .flatten()
            })
            .map(|ms| ms as u32);
        if pace != self.motion.pace {
            self.tray.timer(FRAME, pace);
            self.motion.pace = pace
        }
    }
    pub fn built(&mut self, attention: bool) {
        if let Some(result) = self
            .motion
            .pending
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.motion.pending = None;
            match result {
                Ok(frames) => {
                    self.motion.frames = Some(frames);
                    self.motion.key = None;
                    self.refresh(attention)
                }
                Err(reason) => {
                    self.actions
                        .log
                        .write(format!("tray motion unavailable ({reason})"));
                    self.motion.frames = None;
                    self.tray.timer(FRAME, None)
                }
            }
        }
    }
    pub fn message(&mut self, message: Message, attention: bool) -> Option<Input> {
        match message {
            Message::Callback { note, point } => match callback(self.version4, note, point)? {
                Input::Move => {
                    if self.hover.moved(self.version4, Instant::now()) {
                        self.tray.timer(PROBE, Some(2000))
                    }
                }
                event @ Input::Tip(_) => {
                    self.tray.timer(PROBE, None);
                    if self.hover.opened() {
                        self.modify()
                    }
                    if !self.hover.broken {
                        return Some(event);
                    }
                }
                other => return Some(other),
            },
            Message::Restart => return Some(Input::Restart),
            Message::Timer(PROBE) => {
                self.tray.timer(PROBE, None);
                let _dpi = PerMonitor::enter();
                let p = desktop::pointer();
                let over = self.rect().is_some_and(|r| {
                    r.x <= p.x && p.x < r.x + r.w && r.y <= p.y && p.y < r.y + r.h
                });
                if self.hover.probe(Instant::now(), over) {
                    self.actions.log.write("tray tip card waits: no hover word from the shell, Windows' tooltip meanwhile");
                    self.modify();
                }
            }
            Message::Timer(FRAME) => self.paint(false),
            Message::Timer(_) => {
                if !self.registered {
                    self.add();
                }
                self.refresh(attention)
            }
            Message::Frames => self.built(attention),
            Message::Session(n) => {
                if self.session.update(n) {
                    self.ask_again();
                    self.refresh(attention);
                    if self.session.held() {
                        return Some(Input::Hide(true));
                    }
                }
            }
            Message::Close => return Some(Input::Close),
        }
        None
    }
}
#[cfg(test)]
mod tests;
