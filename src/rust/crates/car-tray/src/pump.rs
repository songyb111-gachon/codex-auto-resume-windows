//! Workers never touch a surface. The single UI thread drains their messages.
use crate::{
    log::{self, Log},
    wire::{Action, Surfaces, decode, deliver, encode, text},
};
use car_machine::{caught::catch, json::Value};
use car_platform::{
    files::image_probe,
    ui::{
        core_dll,
        host_window::HostWindow,
        r#loop::{self as messages, Going, Waker},
        tray::FolderNotice,
    },
};
use std::{
    path::Path,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

pub trait Core: Send + Sync + 'static {
    fn next(&self, ms: u32) -> Option<String>;
    fn stop(&self) -> i32;
    fn post(&self, action: Action) -> Value;
}
impl Core for core_dll::Core {
    fn next(&self, ms: u32) -> Option<String> {
        self.next(ms)
    }
    fn stop(&self) -> i32 {
        self.stop()
    }
    fn post(&self, action: Action) -> Value {
        encode(&action.request())
            .and_then(|s| self.post(&s))
            .map_or(Value::Null, |s| decode(&s))
    }
}

#[derive(Clone)]
pub struct Actions {
    pub log: Log,
    core: Arc<dyn Core>,
    bell: Waker,
    writes: car_surface::notice_inbox::Pending,
    pub(crate) missed_card: Arc<std::sync::atomic::AtomicBool>,
}
impl Actions {
    #[cfg(test)]
    pub(crate) fn isolated(core: Arc<dyn Core>) -> Self {
        Self {
            log: Log::start(core.clone(), |_| {}),
            core,
            bell: HostWindow::new().unwrap().waker(),
            writes: Default::default(),
            missed_card: Default::default(),
        }
    }
    /// The completion runs on this worker too. Queue its data for tick.
    pub fn ask(&self, action: Action, receive: impl FnOnce(Value) + Send + 'static) {
        // Reserve before spawning so close also sees workers that have not started.
        let writing = matches!(
            action,
            Action::Toggle(_)
                | Action::DisarmPower(_)
                | Action::Popup(..)
                | Action::NoticeAction(_)
                | Action::NoticeComplete { .. }
        );
        let token = writing.then(|| self.writes.begin());
        self.worker(move |core| {
            receive(core.post(action));
            drop(token);
        })
    }
    pub(crate) fn session_end(&self) -> impl FnOnce() + use<> {
        let writes = self.writes.clone();
        move || writes.wait(Duration::from_secs(2))
    }
    fn finish(&self, code: Option<i32>) -> Option<i32> {
        // WM_QUIT and a lost reader can beat both Closed and the ended event.
        self.finish_writes();
        code
    }
    fn finish_writes(&self) {
        self.writes.wait(Duration::from_secs(5));
    }
    fn worker(&self, work: impl FnOnce(&dyn Core) + Send + 'static) {
        let this = self.clone();
        if car_machine::stack::try_spawn_deep("car-action", move || {
            let result = catch(|| work(&*this.core));
            if result.is_err() {
                this.log.write("tray action failed (RuntimeError)")
            }
            this.bell.wake();
        })
        .is_err()
        {
            self.log.write("tray action failed (RuntimeError)");
            self.bell.wake();
        }
    }
    pub fn post(&self, action: Action) {
        self.ask(action, |_| {})
    }
    /// Keep the card transition ahead of its acknowledgement even if
    /// workers are scheduled in reverse order. Neither wait is on the STA.
    pub(crate) fn acknowledge(&self, cards: Option<Action>, ack: Action) {
        let log = self.log.clone();
        let actions = self.clone();
        self.worker(move |core| {
            if ack == Action::Closed {
                actions.finish_writes();
            }
            acknowledge(core, cards, ack, &log)
        });
    }
    pub fn waker(&self) -> Waker {
        self.bell.clone()
    }
}

fn acknowledge(core: &dyn Core, cards: Option<Action>, ack: Action, log: &Log) {
    if let Some(action) = cards
        && catch(|| core.post(action)).is_err()
    {
        log.write("tray action failed (RuntimeError)");
    }
    core.post(ack);
}

// Core events cannot postpone the identity check. Without a folder
// signal retain the original bound even for a temporary move.
const FALLBACK: Duration = Duration::from_millis(1200);
const UNWATCHED: Duration = Duration::from_millis(250);
fn probe_period(watching: bool) -> Duration {
    if watching { FALLBACK } else { UNWATCHED }
}

fn pull(
    core: &dyn Core,
    watching: bool,
    mut moved: impl FnMut() -> bool,
    mut send: impl FnMut(Value) -> bool,
    now: impl Fn() -> Instant,
) {
    let mut asked = false;
    let mut next = now();
    loop {
        let at = now();
        if !asked && at >= next {
            next = at + probe_period(watching);
            if moved() {
                asked = true;
                let _ = catch(|| core.stop());
            }
        }
        let ms = if asked {
            250
        } else {
            next.saturating_duration_since(now())
                .as_nanos()
                .div_ceil(1_000_000) as u32
        };
        let Some(reply) = core.next(ms) else {
            continue;
        };
        let event = decode(&reply);
        let kind = text(&event, "kind");
        if kind.is_empty() {
            // A failed export is not an end. Don't spin on repeated refusals.
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        let last = kind == "ended";
        if !send(event) || last {
            return;
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
enum Drain {
    Wait,
    Exit(i32),
    Lost,
}
fn drain(rx: &mpsc::Receiver<Value>, ui: &mut dyn Surfaces, failed: impl Fn()) -> Drain {
    loop {
        match rx.try_recv() {
            Ok(event) => match catch(|| {
                if text(&event, "kind") == "snapshot" {
                    car_platform::ui::tray::changed();
                }
                deliver(&event, ui)
            }) {
                Ok(Some(code)) => return Drain::Exit(code),
                Err(_) => failed(),
                _ => {}
            },
            Err(mpsc::TryRecvError::Empty) => return Drain::Wait,
            Err(mpsc::TryRecvError::Disconnected) => return Drain::Lost,
        }
    }
}

const MINUTE: Duration = Duration::from_secs(60);
fn numbers_due(
    next: &mut Instant,
    now: Instant,
    ui: &dyn Surfaces,
    post: impl FnOnce(Action),
) -> Duration {
    if now >= *next {
        post(Action::Numbers(ui.openings()));
        *next = now + MINUTE;
    }
    next.saturating_duration_since(now)
}
// A signal is only a hint. The reader and UI share one original identity
// and only the first confirmed change logs and requests a stop.
fn replacement(image: &Path, home: &Path) -> impl Fn() -> bool + use<> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let probe = image_probe(image);
    let original = probe();
    let (image, home) = (image.to_owned(), home.to_owned());
    let asked = AtomicBool::new(false);
    move || {
        if original.is_none()
            || asked.load(Ordering::Relaxed)
            || probe() == original
            || asked.swap(true, Ordering::Relaxed)
        {
            return false;
        }
        let path = image.display();
        let line = format!(
            "watcher host: {path} was moved aside or replaced; stopping as on the stop event"
        );
        log::note(&home, &line);
        true
    }
}

fn drive(
    core: Arc<dyn Core>,
    image: &Path,
    home: &Path,
    log: &Log,
    make: impl FnOnce(Actions) -> Box<dyn Surfaces>,
) -> Option<i32> {
    let Ok(host) = HostWindow::new() else {
        return None;
    };
    let actions = Actions {
        core: core.clone(),
        log: log.clone(),
        bell: host.waker(),
        writes: Default::default(),
        missed_card: Default::default(),
    };
    let mut ui = make(actions.clone());
    let (tx, rx) = mpsc::channel();
    let bell = host.waker();
    let replaced = Arc::new(replacement(image, home));
    let mut folder = FolderNotice::for_image(image);
    let watching = folder.is_some();
    let moved = replaced.clone();
    let worker = car_machine::stack::try_spawn_deep("car-pump", move || {
        let outcome = catch(|| {
            car_platform::ui::host_window::in_mta(|| {
                pull(
                    &*core,
                    watching,
                    || moved(),
                    |event| tx.send(event).is_ok() && bell.wake(),
                    Instant::now,
                );
            })
        });
        // A failed reader leaves no ended event. Disconnect before waking
        // so the STA can observe the failure on this very wake.
        drop(tx);
        if !matches!(outcome, Ok(Ok(()))) {
            bell.wake();
        }
    });
    if worker.is_err() {
        return actions.finish(None);
    }
    let registry = car_platform::registry::WinRegistry::current_user();
    let mut changes = car_platform::ui::tray::Changes::new(&registry);
    let mut numbers = Instant::now() + MINUTE;
    let mut lost = None;
    loop {
        if let Going::Over(_) = messages::pump() {
            return actions.finish(None);
        }
        host.draining();
        match drain(&rx, &mut *ui, || {
            log.write("tray action failed (RuntimeError)")
        }) {
            Drain::Wait => {}
            Drain::Exit(code) => {
                // The watcher's bounded wait for Closed can expire during a store write.
                return actions.finish(Some(code));
            }
            Drain::Lost => return actions.finish(None),
        }
        let now = Instant::now();
        let wait = numbers_due(&mut numbers, now, &*ui, |a| actions.post(a));
        let pace = match catch(|| ui.tick()) {
            Ok(next) => next.map_or(wait, |d| d.min(wait)),
            Err(_) => {
                log.write("tray message failed (RuntimeError)");
                Duration::from_millis(250)
            }
        };
        // If reopening fails the reader may already be in a long wait.
        let pace = lost.map_or(pace, |due: Instant| {
            pace.min(due.saturating_duration_since(Instant::now()))
        });
        if changes.rest(pace, folder.as_ref()) {
            folder = FolderNotice::for_image(image);
        } else if lost.is_none_or(|due| Instant::now() < due) {
            continue;
        }
        if replaced() {
            lost = None;
            folder = None;
            let _ = catch(|| actions.core.stop());
        } else {
            lost = folder.is_none().then(|| Instant::now() + UNWATCHED);
        }
    }
}

pub fn run(
    core: Arc<dyn Core>,
    image: &Path,
    home: &Path,
    make: impl FnOnce(Actions) -> Box<dyn Surfaces>,
) -> i32 {
    let log = host_log(core.clone(), home);
    let code = catch(|| drive(core.clone(), image, home, &log, make))
        .ok()
        .flatten();
    if code.is_none() {
        let _ = catch(|| core.stop());
    }
    log.flush(Duration::from_secs(5));
    code.unwrap_or(1)
}

/// The host and its console probe use exactly the same fallback writer.
pub fn host_log(core: Arc<dyn Core>, home: &Path) -> Log {
    let path = home.to_owned();
    Log::start(core, move |line| {
        log::note(&path, &format!("watcher host: {line}"))
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod replacement;
