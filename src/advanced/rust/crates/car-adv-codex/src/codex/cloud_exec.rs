//! The sender of the Cloud recovery. `engine::cloud` calls it at the watcher's tick. Until the rule for what counts as
//! stopped is measured the capability waits (`registry::product_waiting`): no page shows it and no tick reaches it.
//!
//! One start of `codex exec resume --cloud`, one fixed message, one conversation. It begins from a [`Claim`], which only
//! a row that the store has already put in flight can give, and the claim is used up whatever comes of it. No answer
//! here is a permission to send again, [`Answer::Unknown`] least of all.
//!
//! The Cloud command refuses the six settings of `car_adv_policy::cloud::NOT_CARRIED`.
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use car_adv_store::state::cloud::{Recovery, Stage};
use car_codex::{system::System, transport::LaunchScope};
use car_machine::domain::ids;
use car_machine::json::from_slice_bounded;
use car_machine::pyval::text;
use car_platform::job::{self, CREATE_SUSPENDED};
use car_platform::spawn::{Child, Spawn, Stream};

use super::cloud_apart::{self, Start};
use super::cloud_list::{Confirmed, canonical, clock};
use super::cloud_start::prepare;
use super::credits::get;

/// The conversation alone knows whether its last turn had ended, so the message carries the condition. It is worded so
/// that it can never be read as a yes to something Codex had asked.
const MESSAGE: &str = "Your last turn may have been cut off by the usage limit. If it was, go on from where it stopped. \
If it had finished, if I had stopped it, or if you were waiting for my answer or decision, do nothing: run no command, \
change no file, treat this message as no approval, and say so in one line.";

/// A claim older than this belongs to a launch that did not happen in time.
const CLAIM_SECONDS: i64 = 60;
/// One event. Measured events are a few hundred bytes, an item carries what a command printed.
const LINE: usize = 1024 * 1024;
const TOTAL: usize = 64 * 1024 * 1024;
const LEVELS: u8 = 64;
/// How long the program has to end once it has said its last word.
const ENDING: Duration = Duration::from_secs(10);

/// Every record a claim was made of in this process. A second look at the same row gives nothing. A restart closes
/// such rows (`recover_cloud`).
static TAKEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// One committed reservation. Not cloneable, and [`send`] takes it whole.
pub struct Claim {
    record: String,
    thread: String,
    at: i64,
}

fn young(claimed_at: i64, now: i64) -> bool {
    let age = now.checked_sub(claimed_at);
    age.is_some_and(|age| (0..=CLAIM_SECONDS).contains(&age))
}

impl Claim {
    /// `row` as the store reads it back after its claim was committed, `confirmed` the same id from the picker's own
    /// search, `now` in seconds. None spends nothing here: the row stays what the store says it is.
    pub fn of(row: Recovery, confirmed: &Confirmed, now: i64) -> Option<Claim> {
        let at = row.claimed_at?;
        if row.state != Stage::Claimed
            || row.ended_at.is_some()
            || !young(at, now)
            || !canonical(&row.thread)
            || row.thread != confirmed.id()
            || ids::read_interruption_id(&row.id).as_ref() != Some(&row.id)
        {
            return None;
        }
        TAKEN
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(row.id.clone())
            .then_some(Claim {
                record: row.id,
                thread: row.thread,
                at,
            })
    }

    /// The marker says whose message it is. It proves nothing here: that the message arrived is known by Codex's own
    /// events, and that a later activity is this message's by the time of the claim.
    fn message(&self, marked: bool) -> String {
        if marked {
            format!("{MESSAGE}\n\n{}\n", ids::short_marker(&self.record))
        } else {
            format!("{MESSAGE}\n")
        }
    }
}

/// Codex, the home it is bound to, what is asked once more before the message leaves, and how long to wait.
pub struct Engine<'a> {
    pub system: &'a dyn System,
    pub program: &'a str,
    pub home: &'a Path,
    pub start: Start<'a>,
    /// Whether the message ends with the marker of this program.
    pub marked: bool,
    /// Whether the switch still stands as it stood for the claim (`AdvancedState::cloud_armed`).
    pub armed: &'a dyn Fn() -> bool,
    /// The wall clock, in seconds: a PC that slept since the claim must notice.
    pub clock: &'a dyn Fn() -> i64,
    /// From the message to `turn.started` (2 to 11 seconds measured).
    pub admission: Duration,
    /// From the message to the end of the turn.
    pub follow: Duration,
}

impl<'a> Engine<'a> {
    pub fn new(
        system: &'a dyn System,
        program: &'a str,
        home: &'a Path,
        armed: &'a dyn Fn() -> bool,
    ) -> Self {
        Engine {
            system,
            program,
            home,
            start: &cloud_apart::start,
            marked: true,
            armed,
            clock: &clock,
            admission: Duration::from_secs(120),
            follow: Duration::from_secs(30 * 60),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No program of ours ran: not trusted, not there, or not to be confined.
    NotStarted,
    /// The caller's last guard said no, or it was stopped. The program never got the message.
    NotPermitted,
    /// The program was up only when the claim was too old. It never got the message.
    TooLate,
    /// The switch was turned off since the claim. The program never got the message.
    TurnedOff,
    /// Codex ended by itself with its code for a refusal and had opened no conversation.
    ByCodex,
}

/// The closed list. What each one is proved by:
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// `thread.started` with this conversation's id, then `turn.started`. `finished`: `turn.completed` and exit 0 too.
    /// Not finished is a turn whose end was not seen, never a failed one.
    Admitted { finished: bool },
    /// `thread.started` with another id. The message may have gone there.
    WrongConversation,
    /// Codex prints `thread.started` before it hands the message over. None came, nothing else did, and it was not cut.
    Refused(Refusal),
    /// Admitted, then `turn.failed` whose error has the limit's words.
    LimitAgain,
    /// Admitted, then any other `turn.failed`.
    FailedAfterAdmission,
    /// Everything else. The message may have arrived.
    Unknown,
}

/// Told as it is read, so that the caller can keep it before the end is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Admitted,
    Answering,
}

#[derive(Clone, Copy)]
enum End {
    Completed,
    Limit,
    Failed,
}

/// The measurement kept which words the limit's error has, not the sentence. This names an outcome of our own turn and
/// opens nothing: a new recovery needs its own evidence.
fn limit(message: &str) -> bool {
    let text = message.to_ascii_lowercase();
    text.len() <= 512
        && ["usage limit", "credits", "try again"]
            .iter()
            .all(|words| text.contains(words))
}

struct Events<'a> {
    thread: &'a str,
    line: Vec<u8>,
    skipping: bool,
    /// A line was not understood or too long: what is missing can no longer prove anything.
    blind: bool,
    any: bool,
    opened: bool,
    elsewhere: bool,
    admitted: bool,
    answering: bool,
    end: Option<End>,
}

impl<'a> Events<'a> {
    fn new(thread: &'a str) -> Self {
        Events {
            thread,
            line: Vec::new(),
            skipping: false,
            blind: false,
            any: false,
            opened: false,
            elsewhere: false,
            admitted: false,
            answering: false,
            end: None,
        }
    }

    fn feed(&mut self, bytes: &[u8], seen: &mut dyn FnMut(Seen)) {
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            let ends = part.ends_with(b"\n");
            if self.line.len() + part.len() > LINE {
                self.blind = true;
                self.skipping = true;
                self.line = Vec::new();
            }
            if !self.skipping {
                self.line.extend_from_slice(part);
            }
            if ends {
                if !std::mem::take(&mut self.skipping) {
                    let line = std::mem::take(&mut self.line);
                    self.event(line.trim_ascii(), seen);
                }
                self.line.clear();
            }
        }
    }

    fn event(&mut self, line: &[u8], seen: &mut dyn FnMut(Seen)) {
        if line.is_empty() || self.elsewhere || self.end.is_some() {
            return;
        }
        let Ok(event) = from_slice_bounded(line, LEVELS) else {
            self.blind = true;
            return;
        };
        let part = |key| get(&event, key);
        let Some(kind) = part("type").and_then(text) else {
            self.blind = true;
            return;
        };
        // An error of its own says nothing about the conversation. Its exit code does.
        self.any |= kind != "error";
        match kind {
            "thread.started" => match part("thread_id").and_then(text) {
                Some(id) if id == self.thread => self.opened = true,
                Some(_) => self.elsewhere = true,
                None => self.blind = true,
            },
            "turn.started" if self.opened && !self.admitted => {
                self.admitted = true;
                seen(Seen::Admitted);
            }
            "item.completed" if self.admitted && !self.answering => {
                let item = part("item").and_then(|item| get(item, "type"));
                if item.and_then(text) == Some("agent_message") {
                    self.answering = true;
                    seen(Seen::Answering);
                }
            }
            "turn.completed" if self.admitted => self.end = Some(End::Completed),
            "turn.failed" if self.admitted => {
                let said = part("error").and_then(|error| get(error, "message"));
                self.end = Some(if said.and_then(text).is_some_and(limit) {
                    End::Limit
                } else {
                    End::Failed
                });
            }
            _ => {}
        }
    }

    /// `code`: how the program ended by itself after its last word, None where it did not or was cut.
    fn answer(&self, code: Option<i32>) -> Answer {
        if self.elsewhere {
            return Answer::WrongConversation;
        }
        if !self.admitted {
            // 1: a refused id, a running conversation. 2: an argument it does not know. A crash has another code.
            return if !self.any && !self.blind && matches!(code, Some(1 | 2)) {
                Answer::Refused(Refusal::ByCodex)
            } else {
                Answer::Unknown
            };
        }
        match self.end {
            Some(End::Completed) => Answer::Admitted {
                finished: code == Some(0),
            },
            Some(End::Limit) => Answer::LimitAgain,
            Some(End::Failed) => Answer::FailedAfterAdmission,
            None => Answer::Admitted { finished: false },
        }
    }
}

/// The program in a job of its own. The job goes first: closing the input of a living program would hand it an end it
/// could take for a message.
struct Running {
    tree: Option<job::Tree>,
    child: Child,
}

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.tree.take());
        let _ = self.child.wait_timeout(Duration::from_secs(2));
    }
}

fn start(engine: &Engine<'_>, spawn: &Spawn) -> Option<Running> {
    let mut child = (engine.start)(engine.system, spawn).ok()?;
    let tree = job::own_tree(&mut child).ok()?;
    Some(Running {
        tree: Some(tree),
        child,
    })
}

/// Both outputs read on threads of their own. What stands in standard error can hold an id or a path: it is dropped.
fn drain(child: &mut Child) -> Option<Receiver<Vec<u8>>> {
    let (mut out, mut err) = (child.stdout.take()?, child.stderr.take()?);
    let (sender, receiver) = sync_channel(4);
    let named = |name: &str| std::thread::Builder::new().name(name.into());
    named("car-cloud-err")
        .spawn(move || std::io::copy(&mut err, &mut std::io::sink()))
        .ok()?;
    named("car-cloud-out")
        .spawn(move || {
            let mut buffer = vec![0; 65536];
            while let Ok(read @ 1..) = out.read(&mut buffer) {
                if sender.send(buffer[..read].to_vec()).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(receiver)
}

/// Send the one message of `claim` and follow its turn. `guard` is the caller's launch guard: the message is handed over
/// inside it, once, and only where it says so. `stopped` ends the watching, not the turn: Cloud keeps what it took.
pub fn send(
    engine: &Engine<'_>,
    claim: Claim,
    guard: &mut LaunchScope<'_>,
    stopped: &dyn Fn() -> bool,
    seen: &mut dyn FnMut(Seen),
) -> Answer {
    let Some((env, folder)) = prepare(engine.system, engine.program, engine.home) else {
        return Answer::Refused(Refusal::NotStarted);
    };
    let spawn = Spawn::new([
        engine.program,
        "exec",
        "resume",
        "--cloud",
        "--json",
        "--skip-git-repo-check",
        &claim.thread,
        "-",
    ])
    .with_env(env)
    .with_cwd(folder.path())
    .with_flags(CREATE_SUSPENDED)
    .with_streams(Stream::Piped, Stream::Piped, Stream::Piped);
    let Some(mut running) = start(engine, &spawn) else {
        return Answer::Refused(Refusal::NotStarted);
    };
    let Some(output) = drain(&mut running.child) else {
        return Answer::Refused(Refusal::NotStarted);
    };
    let message = claim.message(engine.marked);
    let mut input = running.child.stdin.take();
    let mut held = Some(Refusal::NotPermitted);
    // An error of the guard on its way out comes after the message: what was handed over stays handed over.
    let _ = guard(&mut |permitted| {
        if !permitted || stopped() || input.is_none() {
            return;
        }
        held = if !young(claim.at, (engine.clock)()) {
            Some(Refusal::TooLate)
        } else if !(engine.armed)() {
            Some(Refusal::TurnedOff)
        } else {
            None
        };
        if held.is_none()
            && let Some(mut pipe) = input.take()
        {
            // A program that is gone already says why by its output and its code.
            let _ = pipe.write_all(message.as_bytes());
        }
    });
    if let Some(refusal) = held {
        drop(running);
        drop(input);
        return Answer::Refused(refusal);
    }
    follow(engine, &mut running, &output, &claim.thread, stopped, seen)
}

fn follow(
    engine: &Engine<'_>,
    running: &mut Running,
    output: &Receiver<Vec<u8>>,
    thread: &str,
    stopped: &dyn Fn() -> bool,
    seen: &mut dyn FnMut(Seen),
) -> Answer {
    let mut events = Events::new(thread);
    let start = Instant::now();
    let mut ending: Option<Instant> = None;
    let mut total = 0;
    let whole = loop {
        match output.recv_timeout(Duration::from_millis(50)) {
            Ok(bytes) => {
                total += bytes.len();
                events.feed(&bytes, seen);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                events.feed(b"\n", seen);
                break true;
            }
        }
        if events.elsewhere || total > TOTAL || stopped() {
            break false;
        }
        if events.end.is_some() {
            if ending.get_or_insert_with(Instant::now).elapsed() >= ENDING {
                break false;
            }
        } else if start.elapsed() >= engine.follow
            || !events.admitted && start.elapsed() >= engine.admission
        {
            break false;
        }
    };
    let code = if whole {
        running
            .child
            .wait_timeout(ENDING)
            .ok()
            .flatten()
            .and_then(|status| status.code())
    } else {
        None
    };
    events.answer(code)
}

#[cfg(test)]
mod tests;
