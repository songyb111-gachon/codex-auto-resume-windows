//! Workers never touch a surface. The single UI thread drains their messages.
use crate::{
    log::{self, Log},
    wire::{Action, Surfaces, decode, deliver, encode, text},
};
use car_machine::{caught::catch, json::Value};
use car_platform::{
    files::file_identity,
    ui::{
        core_dll,
        host_window::HostWindow,
        r#loop::{self as messages, Going, Until, Waker},
    },
};
use std::{
    path::Path,
    sync::{Arc, Mutex, mpsc},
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
    writes: Arc<Mutex<Vec<mpsc::Receiver<()>>>>,
}
impl Actions {
    #[cfg(test)]
    pub(crate) fn isolated(core: Arc<dyn Core>) -> Self {
        Self {
            log: Log::start(core.clone(), |_| {}),
            core,
            bell: HostWindow::new().unwrap().waker(),
            writes: Default::default(),
        }
    }
    /// The completion runs on this worker too. Queue its data for tick.
    pub fn ask(&self, action: Action, receive: impl FnOnce(Value) + Send + 'static) {
        // Reserve a place before spawning. Dropping the sender also covers a failed spawn or panic.
        let writing = matches!(
            action,
            Action::Toggle(_) | Action::DisarmPower | Action::Popup(..) | Action::NoticeAction(_)
        );
        let token = writing.then(|| {
            let (tx, rx) = mpsc::channel();
            let mut writes = self.writes.lock().unwrap();
            writes.retain(|r| matches!(r.try_recv(), Err(mpsc::TryRecvError::Empty)));
            writes.push(rx);
            tx
        });
        self.worker(move |core| {
            receive(core.post(action));
            drop(token);
        })
    }
    fn finish_writes(&self) {
        for pending in self.writes.lock().unwrap().drain(..) {
            let _ = pending.recv();
        }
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

fn pull(core: &dyn Core, mut moved: impl FnMut() -> bool, mut send: impl FnMut(Value) -> bool) {
    let mut asked = false;
    loop {
        if !asked && moved() {
            asked = true;
            let _ = catch(|| core.stop());
        }
        let Some(reply) = core.next(250) else {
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
            Ok(event) => match catch(|| deliver(&event, ui)) {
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
    };
    let mut ui = make(actions.clone());
    let (tx, rx) = mpsc::channel();
    let bell = host.waker();
    let (image, home) = (image.to_owned(), home.to_owned());
    let original = file_identity(&image);
    let worker = car_machine::stack::try_spawn_deep("car-pump", move || {
        let outcome = catch(|| {
            car_platform::ui::host_window::in_mta(|| {
                let moved = || {
                    if original.is_none() || file_identity(&image) == original {
                        return false;
                    }
                    let path = image.display();
                    let line = format!(
                        "watcher host: {path} was moved aside or replaced; stopping as on the stop event"
                    );
                    log::note(&home, &line);
                    true
                };
                pull(&*core, moved, |event| tx.send(event).is_ok() && bell.wake());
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
        return None;
    }
    let mut numbers = Instant::now() + MINUTE;
    loop {
        if let Going::Over(_) = messages::pump() {
            return None;
        }
        host.draining();
        match drain(&rx, &mut *ui, || {
            log.write("tray action failed (RuntimeError)")
        }) {
            Drain::Wait => {}
            Drain::Exit(code) => {
                // The watcher's bounded wait for Closed can expire during a store write.
                actions.finish_writes();
                return Some(code);
            }
            Drain::Lost => return None,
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
        messages::rest(Until::Time(pace));
    }
}

pub fn run(
    core: Arc<dyn Core>,
    image: &Path,
    home: &Path,
    make: impl FnOnce(Actions) -> Box<dyn Surfaces>,
) -> i32 {
    let path = home.to_owned();
    let log = Log::start(core.clone(), move |line| {
        log::note(&path, &format!("watcher host: {line}"))
    });
    let code = catch(|| drive(core.clone(), image, home, &log, make))
        .ok()
        .flatten();
    if code.is_none() {
        let _ = catch(|| core.stop());
    }
    log.flush(Duration::from_secs(5));
    code.unwrap_or(1)
}

#[cfg(test)]
mod tests;
