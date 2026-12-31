//! `cloud_continue` at the tick: what `cloud_course::Course` says is next is done here, one step at a time.
//!
//! Reading usage and looking at Codex's list take seconds, so they run on a thread of their own. The claim and the hand-over
//! of the message happen in the tick, which alone can ask for core's guard. The message's turn is followed on a second
//! thread. Every claim ends in the store: by its sender, or by `recover_cloud` at the watcher's next start.
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use car_adv_policy::cloud::{ID, Scope};
use car_adv_policy::cloud_course::{Course, Found, Next, World};
use car_adv_policy::cloud_time::{Due, Owner, Usage};
use car_codex::transport::Raised as Refused;
use car_config::Paths;
use car_machine::json::{NULL, Value};
use car_machine::vocab_gen::domain_states::TERMINAL;
use car_policy::plug::{Errand, Guards, View};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use super::hookclaims::CORE_FILE;
use super::markerfree;
use super::supervise::{lock, raised, word};
use crate::capabilities::{Binding, Code, Raised, Ran, Said, Spoke, Told};
use crate::codex::cloud_exec::{Answer, Seen};
use crate::codex::cloud_usage::{Hold, observe, scopes};
use crate::runtime::{Shared, scoped_for};
use crate::state::cloud::{Armed, Recovery, Stage};
use crate::state::{AdvancedState, Result};

mod beside;
mod closing;
mod hands;
pub use beside::WORK_AT;
pub use closing::{keep_closing, uses_a_credit};
pub use hands::{Codex, Hands, Listed, Message};

/// After a step the store refused.
const QUIET: i64 = 60;
/// Steps of one thread. The course waits long before that.
const STEPS: usize = 64;
/// How long the tick waits for Codex to stand ready for the message.
const READY: Duration = Duration::from_secs(25);
/// How often a running look asks whether the switch still stands.
const ASKED: Duration = Duration::from_secs(1);
const WRITES: u32 = 5;

struct Who {
    scope: Scope,
    owner: Owner,
}

/// One arming's memory. Losing it costs another look, never another message.
#[derive(Default)]
struct Memory {
    armed: Option<Armed>,
    who: Option<Arc<Who>>,
    course: Course,
    quiet_until: i64,
    /// Whether something else kept the messages back when it was last asked, and until when it did.
    held: bool,
    held_until: i64,
    /// When Codex says that the used up allowance is back, from the last reading.
    resets_at: Option<i64>,
}

impl Memory {
    fn held_until(&self, now: i64) -> i64 {
        if self.held { now } else { self.held_until }
    }
}

struct Inner {
    core: PathBuf,
    hands: Box<dyn Hands>,
    binding: Mutex<Option<Binding>>,
    memory: Mutex<Memory>,
    stepping: AtomicBool,
    sending: AtomicBool,
    stopping: AtomicBool,
}

/// Whether core's records have this conversation too: it waits there, or had its message there since the limit was reached.
/// It gets one message, the one of whoever was first.
fn local(core: &Connection, due: &Due) -> Result<bool> {
    let ended = TERMINAL.join("','");
    let found = format!(
        "SELECT 1 FROM interruptions WHERE thread_id=?1 AND (submitted_at>=?2 OR state NOT IN ('{ended}'))"
    );
    let stopped = due.stopped();
    Ok(core
        .prepare(&found)?
        .exists((stopped.thread(), stopped.closed_at()))?)
}

/// Down again however its thread ends.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, SeqCst);
    }
}

fn started(body: impl FnOnce() + Send + 'static) -> bool {
    car_machine::stack::try_spawn_deep("car-cloud", body).is_ok()
}

impl Inner {
    /// The runtime. Never entered while `memory` or the binding is held: it may be waiting for them.
    fn shared(&self) -> Option<Arc<Shared>> {
        lock(&self.binding).as_ref()?.runtime.upgrade()
    }

    fn state(&self) -> Option<(Arc<AdvancedState>, i64)> {
        let shared = self.shared()?;
        Some(shared.enter(|runtime| (Arc::clone(&runtime.state), runtime.now() as i64)))
    }

    fn quiet(&self, now: i64) {
        lock(&self.memory).quiet_until = now + QUIET;
    }

    fn who(&self) -> Option<Arc<Who>> {
        lock(&self.memory).who.clone()
    }

    fn course<R>(
        &self,
        state: &AdvancedState,
        now: i64,
        ask: impl FnOnce(&mut Course, &World<'_>) -> R,
    ) -> Result<R> {
        let who = self.who();
        let held = lock(&self.memory).held_until(now);
        let history = state.cloud_usage()?.held_until(held);
        let kept = match &who {
            Some(who) => state.cloud_rows(&who.scope)?,
            None => Vec::new(),
        };
        let rows: Vec<_> = kept.iter().map(Recovery::row).collect();
        let world = World {
            armed: true,
            owner: who.as_ref().map(|who| &who.owner),
            history: &history,
            rows: &rows,
            now,
        };
        Ok(ask(&mut lock(&self.memory).course, &world))
    }

    fn next(&self, state: &AdvancedState, now: i64) -> Result<Next> {
        let armed = state.cloud_armed()?;
        {
            let mut memory = lock(&self.memory);
            if memory.armed != armed {
                // The turn of a message sent under the arming before is still followed.
                if self.sending.load(SeqCst) {
                    return Ok(Next::Nothing);
                }
                *memory = Memory {
                    armed,
                    ..Memory::default()
                };
            }
            let quiet = (1..=QUIET).contains(&(memory.quiet_until - now));
            if armed.is_none() || quiet {
                return Ok(Next::Nothing);
            }
        }
        self.course(state, now, |course, world| course.next(world))
    }

    /// Whether this process goes on and the switch stands as it stood when the memory began.
    fn stands(&self, state: &AdvancedState) -> bool {
        let armed = state.cloud_armed().ok().flatten();
        !self.stopping.load(SeqCst) && armed.is_some() && armed == lock(&self.memory).armed
    }

    fn keep(state: &AdvancedState, found: Vec<Found>, now: i64) -> Result<()> {
        for each in found {
            match each {
                Found::Keep(stopped) => drop(state.observe_stopped(&stopped, now)?),
                Found::Cancel { id, .. } => drop(state.cancel_cloud(&id, now)?),
            }
        }
        Ok(())
    }

    /// The journal line of a step the store does not write itself.
    fn note(state: &AdvancedState, next: &Next, now: i64) -> Result<()> {
        if let Some(said) = next.word() {
            let line = word(&format!("cloud.{said}"));
            state.note(&line, &word(ID), &NULL, &NULL, &NULL, &NULL, &now.into())?;
        }
        Ok(())
    }

    fn read(&self, state: &AdvancedState) -> Result<()> {
        let reply = self.hands.home().zip(self.hands.usage());
        if !self.stands(state) {
            return Ok(());
        }
        let at = self.state().map_or(0, |(_, now)| now);
        let mut percent = None;
        if let Some((home, (account, usage))) = reply {
            let (signed_in, metered) = scopes(&account, &usage);
            let owner = signed_in.as_ref().and_then(|s| Owner::new(s, &home));
            let seen = owner.as_ref().map_or(Err(Hold::Identity), |owner| {
                observe(owner, signed_in.as_ref(), metered.as_ref(), &usage, at)
            });
            let known = signed_in.zip(owner).filter(|_| seen != Err(Hold::Identity));
            lock(&self.memory).who = known.map(|(scope, owner)| Arc::new(Who { scope, owner }));
            if let Ok(seen) = seen {
                let held = {
                    let mut memory = lock(&self.memory);
                    memory.resets_at = seen.resets_at;
                    memory.held_until(at)
                };
                state.note_cloud_usage(seen.reading, held)?;
                percent = Some(seen.percent);
            }
        }
        let kept = percent.is_some();
        lock(&self.memory).course.read(at, kept, percent.flatten());
        Ok(())
    }

    /// `thread`: the search for this one conversation. None: the whole list.
    fn look(&self, state: &AdvancedState, thread: Option<&str>, at: i64) -> Result<()> {
        let Some(who) = self.who() else {
            return Ok(());
        };
        let asked = Cell::new(None::<(Instant, bool)>);
        let stopped = || {
            if self.stopping.load(SeqCst) {
                return true;
            }
            let last = asked.take().filter(|(at, _)| at.elapsed() < ASKED);
            let (at, stands) = last.unwrap_or_else(|| (Instant::now(), self.stands(state)));
            asked.set(Some((at, stands)));
            !stands
        };
        let mut done = Ok(());
        let now = || self.state().map_or(at, |(_, now)| now);
        let mut keep = |ask: &mut dyn FnMut(&mut Course, &World<'_>) -> Vec<Found>| {
            // What was seen for a switch that is off by now is not kept.
            if self.stands(state) {
                let now = now();
                done = self
                    .course(state, now, |course, world| ask(course, world))
                    .and_then(|found| Self::keep(state, found, now));
            }
        };
        match thread {
            None => self.hands.list(&who.owner, &stopped, &mut |whole, seen| {
                keep(&mut |course, world| course.listed(world, at, whole, seen));
            }),
            Some(thread) => self.hands.look(&who.owner, thread, &stopped, &mut |look| {
                keep(&mut |course, world| course.looked(world, thread, look));
            }),
        }
        done
    }

    fn step(&self, state: &AdvancedState, next: &Next, now: i64) -> Result<()> {
        Self::note(state, next, now)?;
        match next {
            Next::Recover => state.recover_cloud(now).map(drop),
            Next::Settle { id } => state
                .move_cloud(id, Stage::SubmissionUnknown, now)
                .map(drop),
            Next::Read => self.read(state),
            Next::List => self.look(state, None, now),
            Next::Look { thread, .. } => self.look(state, Some(thread), now),
            Next::Nothing | Next::Wait { .. } | Next::Claim { .. } | Next::Send { .. } => Ok(()),
        }
    }

    /// Whether a message may not go now: core says no, or another capability that is on keeps the messages of this
    /// edition back. Then nothing is searched for either, and the day after the opening does not begin.
    fn held(&self, now: i64, guards: &mut Guards<'_>) -> bool {
        let mut permitted = false;
        let asked = guards(&mut |yes| {
            permitted = yes;
            NULL.clone()
        });
        let shared = self.shared();
        let held = !permitted
            || asked.is_err()
            || shared.is_none_or(|shared| shared.enter(|runtime| runtime.holds_back(ID)));
        let mut memory = lock(&self.memory);
        memory.held_until = if held { now } else { memory.held_until(now) };
        memory.held = held;
        held
    }

    /// The steps that need no guard, one after another. Whether the tick is to go on. `may`: a message may go now, so a
    /// conversation is searched for.
    fn steps(&self, may: bool) -> bool {
        for _ in 0..STEPS {
            let Some((state, now)) = self.state().filter(|_| !self.stopping.load(SeqCst)) else {
                break;
            };
            let done = match self.next(&state, now) {
                Ok(Next::Claim { .. } | Next::Send { .. }) => return true,
                Ok(Next::Look { .. }) if !may => return true,
                Ok(Next::Nothing | Next::Wait { .. }) => break,
                Ok(next) => self.step(&state, &next, now),
                Err(error) => Err(error),
            };
            if done.is_err() {
                self.quiet(now);
                break;
            }
        }
        false
    }

    fn begin(self: &Arc<Self>, may: bool) {
        if self.stepping.swap(true, SeqCst) {
            return;
        }
        let inner = Arc::clone(self);
        let run = move || {
            let on = {
                let _busy = Busy(&inner.stepping);
                car_machine::caught::catch(|| inner.steps(may)).unwrap_or_else(|_| {
                    if let Some((_, now)) = inner.state() {
                        inner.quiet(now);
                    }
                    false
                })
            };
            if on {
                inner.hands.wake();
            }
        };
        if !started(run) {
            self.stepping.store(false, SeqCst);
        }
    }

    /// The reservation, in core's own transaction, where recovery is still on.
    fn reserve(
        &self,
        state: &AdvancedState,
        (id, due): (&str, &Due),
        armed: &Armed,
        now: i64,
    ) -> Result<bool> {
        let core = car_machine::pyfile::extended(&self.core);
        let mut db = Connection::open_with_flags(core, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA trusted_schema=OFF")?;
        if !state.attach(&db)? {
            return Ok(false);
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if local(&tx, due)? {
            drop(tx);
            return state.cancel_cloud(id, now).map(|_| false);
        }
        let on = tx
            .prepare("SELECT 1 FROM settings WHERE singleton=1 AND enabled=1 AND observe_only=0")?
            .exists([])?;
        let done = on && state.claim_stopped(&tx, due, armed, now)?;
        if done {
            tx.commit()?;
        }
        Ok(done)
    }

    fn claim(
        &self,
        state: &AdvancedState,
        (id, due): (&str, &Due),
        now: i64,
        guards: &mut Guards<'_>,
    ) -> Result<bool> {
        // Nor for an account that another one may have taken the place of since it was read.
        let may = !self.held(now, guards) && self.hands.stands();
        let armed = lock(&self.memory).armed;
        let Some(armed) = armed.filter(|_| may) else {
            return Ok(false);
        };
        state.observe_stopped(due.stopped(), now)?;
        let done = self.reserve(state, (id, due), &armed, now);
        let thread = due.stopped().thread();
        let claimed = matches!(done, Ok(true));
        lock(&self.memory).course.claimed(id, thread, claimed);
        done
    }

    /// The end of a claim, or what was seen of it. Where it cannot be written the course forgets the row, and the next
    /// step settles it as unknown.
    fn settle(&self, state: &AdvancedState, id: &str, stage: Stage, now: i64) {
        for n in 0..WRITES {
            if state.move_cloud(id, stage, now).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100 << n));
        }
        lock(&self.memory).course = Course::default();
    }

    fn deliver(&self, state: &AdvancedState, row: Recovery, armed: Armed, now: i64, line: &Line) {
        let id = row.id.clone();
        let later = || self.state().map_or(now, |(_, now)| now);
        let _ = Self::note(state, &Next::Send { id: id.clone() }, now);
        let standing = || state.cloud_armed().is_ok_and(|found| found == Some(armed));
        let stopped = || self.stopping.load(SeqCst);
        // `marker_free_continuation` is on: no message of this program carries the marker, this one neither.
        let plain = |shared: &Arc<Shared>| {
            scoped_for(shared, ID, |scoped| {
                scoped.armed(&word(markerfree::CAPABILITY))
            })
        };
        let marked = !self.shared().as_ref().is_some_and(plain);
        let message = Message { row, now, marked };
        let sent = car_machine::caught::catch(|| {
            self.hands.send(
                message,
                &standing,
                &mut |body| line.guarded(body),
                &stopped,
                &mut |seen| {
                    let stage = match seen {
                        Seen::Admitted => Stage::Sent,
                        Seen::Answering => Stage::Answering,
                    };
                    self.settle(state, &id, stage, later());
                },
            )
        });
        let stage = match sent {
            Ok(Answer::Admitted { finished: true }) => Stage::Finished,
            Ok(Answer::Admitted { finished: false }) => Stage::EndUnseen,
            Ok(Answer::WrongConversation) => Stage::Elsewhere,
            Ok(Answer::Refused(_)) => Stage::NotSent,
            Ok(Answer::LimitAgain) => Stage::LimitAgain,
            Ok(Answer::FailedAfterAdmission) => Stage::Failed,
            Ok(Answer::Unknown) | Err(_) => Stage::SubmissionUnknown,
        };
        self.settle(state, &id, stage, later());
    }

    /// The claimed row is given to the sender once. The tick stays until the message left or was refused.
    fn send(
        self: &Arc<Self>,
        state: Arc<AdvancedState>,
        id: &str,
        now: i64,
        guards: &mut Guards<'_>,
    ) -> Result<()> {
        let (who, armed) = (self.who(), lock(&self.memory).armed);
        let (Some(who), Some(armed)) = (who, armed) else {
            return Ok(());
        };
        let rows = state.cloud_rows(&who.scope)?;
        let Some(row) = rows.into_iter().find(|row| row.id == id) else {
            return Ok(());
        };
        lock(&self.memory).course.handed(id);
        self.sending.store(true, SeqCst);
        let (line, tick) = Line::pair();
        let (inner, kept) = (Arc::clone(self), Arc::clone(&state));
        let run = move || {
            let _busy = Busy(&inner.sending);
            inner.deliver(&kept, row, armed, now, &line);
        };
        if started(run) {
            tick.answer(guards);
        } else {
            self.sending.store(false, SeqCst);
            self.settle(&state, id, Stage::NotSent, now);
        }
        Ok(())
    }

    fn act(self: &Arc<Self>, guards: &mut Guards<'_>) {
        // A claim is handed over in the tick that made it.
        for _ in 0..2 {
            let Some((state, now)) = self.state() else {
                return;
            };
            let on = match self.next(&state, now) {
                Ok(Next::Claim { id, due }) => self.claim(&state, (&id, &due), now, guards),
                Ok(Next::Send { id }) => self.send(state, &id, now, guards).map(|()| false),
                Ok(Next::Nothing | Next::Wait { .. }) => Ok(false),
                Ok(next) => {
                    let look = matches!(next, Next::Look { .. });
                    let may = look && !self.held(now, guards);
                    if may || !look {
                        self.begin(may);
                    }
                    Ok(false)
                }
                Err(error) => Err(error),
            };
            match on {
                Ok(true) => {}
                Ok(false) => return,
                Err(_) => return self.quiet(now),
            }
        }
    }
}

/// The sender's side of core's guard, which only the tick can enter.
struct Line {
    ready: SyncSender<()>,
    permitted: Mutex<Receiver<bool>>,
    left: SyncSender<()>,
}

struct Tick {
    ready: Receiver<()>,
    permit: SyncSender<bool>,
    left: Receiver<()>,
}

impl Line {
    fn pair() -> (Line, Tick) {
        let (ready, waiting) = sync_channel(1);
        let (permit, permitted) = sync_channel(1);
        let (left, gone) = sync_channel(1);
        let line = Line {
            ready,
            permitted: Mutex::new(permitted),
            left,
        };
        let tick = Tick {
            ready: waiting,
            permit,
            left: gone,
        };
        (line, tick)
    }

    /// An error where the tick has gone: the message then never leaves.
    fn guarded(&self, body: &mut dyn FnMut(bool)) -> std::result::Result<(), Refused> {
        self.ready.send(()).map_err(|_| Refused)?;
        let permitted = lock(&self.permitted).recv().map_err(|_| Refused)?;
        body(permitted);
        let _ = self.left.send(());
        Ok(())
    }
}

impl Tick {
    fn answer(self, guards: &mut Guards<'_>) {
        if self.ready.recv_timeout(READY).is_err() {
            return;
        }
        let _ = guards(&mut |permitted| {
            if self.permit.send(permitted).is_ok() {
                // Ends with the sender's thread at the latest.
                let _ = self.left.recv();
            }
            NULL.clone()
        });
    }
}

pub struct CloudContinue(Arc<Inner>);

impl CloudContinue {
    pub fn new(paths: &Paths, hands: Box<dyn Hands>) -> Self {
        Self(Arc::new(Inner {
            core: Path::new(&paths.state_dir).join(CORE_FILE),
            hands,
            binding: Mutex::new(None),
            memory: Mutex::default(),
            stepping: AtomicBool::new(false),
            sending: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
        }))
    }

    /// Whether no thread of these is running, for a test that lets time pass between two ticks.
    #[cfg(feature = "proxy-test")]
    pub fn resting(&self) -> impl Fn() -> bool + Send + Sync + use<> {
        let inner = Arc::clone(&self.0);
        move || !inner.stepping.load(SeqCst) && !inner.sending.load(SeqCst)
    }
}

impl Drop for CloudContinue {
    fn drop(&mut self) {
        self.0.stopping.store(true, SeqCst);
    }
}

struct Step(Arc<Inner>);

impl Errand for Step {
    fn run(&self, _view: &dyn View, guards: &mut Guards<'_>) -> Ran {
        self.0.act(guards);
        Ok(NULL.clone())
    }
}

impl Code for CloudContinue {
    fn bind(&mut self, binding: Binding) -> Told {
        *lock(&self.0.binding) = Some(binding);
        Some(Ok(()))
    }

    fn recoveries(&mut self) -> Option<std::result::Result<Vec<Value>, Raised>> {
        Some(self.0.beside().map_err(|error| raised(&error)))
    }

    fn tick(&mut self, _view: &dyn View) -> Spoke {
        let inner = &self.0;
        let due = !inner.stepping.load(SeqCst)
            && inner.state().is_some_and(|(state, now)| {
                let next = inner.next(&state, now).unwrap_or_else(|_| {
                    inner.quiet(now);
                    Next::Nothing
                });
                !matches!(next, Next::Nothing | Next::Wait { .. })
            });
        Ok(if due {
            Said::Errand(Box::new(Step(Arc::clone(inner))))
        } else {
            Said::Defer
        })
    }
}

pub fn make(paths: &Paths) -> Option<Box<dyn Code>> {
    let hands = Box::new(Codex::new(paths));
    Some(Box::new(CloudContinue::new(paths, hands)))
}
