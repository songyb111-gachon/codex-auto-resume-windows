//! `codex/protocol.py`'s `Session` and `submitted` (seat adv72d): the one-turn App Server helper over
//! `codex app-server --stdio`, opened for one measurement or one capability, the methods it may call fixed by
//! [`protocol::methods_for`] / [`protocol::methods_for_capability`].
//!
//! It initialises and checks the home as the reference does (not the platform: that is core's helper's), answers every
//! request Codex makes with that request's own refusal ([`protocol::reply_to`]) and counts it by method, queues the
//! answers (128, the reader ends when full) and the notifications (1,024, dropped when full, the end of a turn never),
//! and on exit unsubscribes from every thread it resumed, closes its input, waits four seconds, ends only its own
//! process, and lets the reader go. The process is started through car-platform's one starter (`CREATE_NO_WINDOW`),
//! counted as our own app server by car-codex's `pairing::own_server` for its life. The line reading is car-codex's
//! (`TextReader`, `next_message`: the text-mode pipe's decoding and the bounded read); the writing is [`write`]'s.
//!
//! [`Channel`] is what [`submitted`] and car-adv's `headless` need of a session; a test's stand-in implements it.

use car_platform::spawn::Child;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use car_codex::appserver::{Message, TextReader, next_message};
use car_codex::errors::Error;
use car_codex::transport::Backend;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval;

use super::protocol;
use crate::vocabulary::Measurement;

mod write;
use write::Input;

/// How long `receive` waits by default, and how long the exit waits for the process.
pub const RECEIVE_SECONDS: f64 = 25.0;
pub const EXIT_SECONDS: f64 = 4.0;
pub const JOIN_SECONDS: f64 = 1.0;
pub const RESPONSES: usize = 128;
pub const EVENTS: usize = 1024;
/// `str(SessionRefused(...))`.
pub const NOT_PERMITTED: &str = "method not permitted for this session";

/// Why a session did not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// `SessionRefused`: a method this session may not call.
    Refused,
    /// `AdapterError(code)`.
    Adapter(&'static str),
    /// `RefusedByCodex` (an AdapterError "protocol_request_failed"): Codex answered no, with its numeric code.
    ByCodex { method: String, code: Option<i64> },
    /// Any other failure, by its outside name. A failure of the session's own comes from its [`FaultKind`].
    Raised(&'static str),
}

impl SessionError {
    /// `str(exc)` where the reference reads it (`protocol_timeout`), or the class's words.
    pub fn text(&self) -> &str {
        match self {
            SessionError::Refused => NOT_PERMITTED,
            SessionError::Adapter(code) => code,
            SessionError::ByCodex { .. } => "protocol_request_failed",
            SessionError::Raised(class) => class,
        }
    }

    /// The `method` a RefusedByCodex carries (`getattr(exc, "method", None)`).
    pub fn method(&self) -> Option<&str> {
        match self {
            SessionError::ByCodex { method, .. } => Some(method),
            _ => None,
        }
    }

    pub fn class(&self) -> &'static str {
        match self {
            SessionError::Refused => "SessionRefused",
            SessionError::Adapter(_) => "AdapterError",
            SessionError::ByCodex { .. } => "RefusedByCodex",
            SessionError::Raised(class) => class,
        }
    }
}

impl From<FaultKind> for SessionError {
    fn from(kind: FaultKind) -> Self {
        Self::Raised(kind.class())
    }
}

/// Core's failure keeps its own class, and a refusal its code.
impl From<Error> for SessionError {
    fn from(error: Error) -> Self {
        match error {
            Error::Adapter(code) => Self::Adapter(code),
            other => Self::Raised(other.class()),
        }
    }
}

/// The closed words alone: never a request, a reply or a path.
impl std::fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Raised(class) => formatter.write_str(class),
            named => write!(formatter, "{}: {}", named.class(), named.text()),
        }
    }
}

impl std::error::Error for SessionError {}

/// What the reader counts: what was declined with a refusal and what was refused with an error, by method.
#[derive(Debug, Default)]
struct Counts {
    declined: BTreeMap<String, i64>,
    refused: BTreeMap<String, i64>,
}

/// What a session's notifications are kept in.
type Events = Arc<Mutex<VecDeque<Map>>>;

/// A notification kept. Where there is no more room it is dropped, but for the end of a turn: that takes the place of the
/// oldest of the others.
fn keep<T>(events: &mut VecDeque<T>, value: T, ends: impl Fn(&T) -> bool) {
    if events.len() >= EVENTS {
        if !ends(&value) {
            return;
        }
        let oldest = events.iter().position(|kept| !ends(kept));
        events.remove(oldest.unwrap_or(0));
    }
    events.push_back(value);
}

/// The reader's thread: [`read`], a panic in it caught (D15) - it ends the reader as the reference's `_read` ends on any
/// exception it does not catch: the answers' sender dropped, so a call waiting sees the stream closed.
fn reading(
    stdout: impl std::io::Read,
    input: Arc<Input>,
    answers: std::sync::mpsc::SyncSender<Map>,
    events: Events,
    counts: Arc<Mutex<Counts>>,
) {
    let _ = car_machine::caught::catch(|| read(stdout, input, answers, events, counts));
}

fn read(
    stdout: impl std::io::Read,
    input: Arc<Input>,
    answers: std::sync::mpsc::SyncSender<Map>,
    events: Events,
    counts: Arc<Mutex<Counts>>,
) {
    let mut stream = TextReader::new(stdout);
    let mut log = |_: &str| {};
    loop {
        let value = match next_message(&mut stream, &mut log) {
            Ok(Message::Value(value)) => value,
            Ok(Message::Skipped) => continue,
            Ok(Message::End | Message::TooDeep) | Err(_) => return,
        };
        if value.contains_key("id") && value.contains_key("method") {
            let reply = protocol::reply_to(&Value::Object(value.clone()));
            if input.post(&reply).is_err() {
                return;
            }
            let method = match value.get("method") {
                Some(Value::Str(text)) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
                _ => "?".to_owned(),
            };
            let declined = matches!(&reply, Value::Object(map) if map.contains_key("result"));
            let mut held = counts.lock().unwrap_or_else(PoisonError::into_inner);
            let table = if declined {
                &mut held.declined
            } else {
                &mut held.refused
            };
            *table.entry(method).or_insert(0) += 1;
        } else if value.contains_key("id")
            && (value.contains_key("result") || value.contains_key("error"))
        {
            match answers.try_send(value) {
                Ok(()) => {}
                Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => return,
            }
        } else if value.contains_key("method") {
            let mut events = events.lock().unwrap_or_else(PoisonError::into_inner);
            keep(&mut events, value, |kept| {
                let method = kept.get("method");
                method.is_some_and(|method| pyval::is(method, "turn/completed"))
            });
        }
    }
}

/// One monotonic budget for a child and any pipes that must finish before it.
#[derive(Clone, Copy)]
pub struct Deadline {
    start: Instant,
    limit: Duration,
}

impl Deadline {
    pub fn after(limit: Duration) -> Self {
        Self {
            start: Instant::now(),
            limit,
        }
    }

    pub fn seconds(seconds: f64) -> Self {
        Self {
            start: Instant::now(),
            limit: Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::MAX),
        }
    }

    fn remaining(self, now: Instant) -> Duration {
        self.limit.saturating_sub(now.duration_since(self.start))
    }

    pub fn receive<T>(self, reader: &Receiver<T>) -> Result<T, RecvTimeoutError> {
        #[cfg(test)]
        shutdown::WAKES.set(shutdown::WAKES.get() + 1);
        reader.recv_timeout(self.remaining(Instant::now()))
    }

    pub fn wait(self, child: &mut Child) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.wait_with(Instant::now, |limit| {
            #[cfg(test)]
            if !limit.is_zero() {
                shutdown::WAKES.set(shutdown::WAKES.get() + 1);
            }
            child.wait_timeout(limit)
        })
    }

    fn wait_with<T>(
        self,
        now: impl Fn() -> Instant,
        mut wait: impl FnMut(Duration) -> std::io::Result<Option<T>>,
    ) -> std::io::Result<Option<T>> {
        loop {
            // The platform takes whole milliseconds and reserves the largest for infinity.
            let left = self.remaining(now());
            let millis = left
                .as_nanos()
                .div_ceil(1_000_000)
                .min(u128::from(u32::MAX - 1));
            let status = wait(Duration::from_millis(millis as u64))?;
            if status.is_some() || left.is_zero() {
                return Ok(status);
            }
            // A timer may return early. At the boundary check once with zero time left.
        }
    }
}

fn stop(process: &mut Child) {
    let wait = |child: &mut Child| Deadline::seconds(EXIT_SECONDS).wait(child);
    if !matches!(wait(process), Ok(Some(_))) {
        let _ = process.kill();
        let _ = wait(process);
    }
}

/// What a session is to `submitted` and to a headless run: a request written now and its answer awaited later, one
/// call whole, the notifications so far, and the way in and out.
pub trait Channel: Send {
    fn enter(&mut self) -> Result<(), SessionError>;
    fn submit(&mut self, method: &str, params: Option<Value>) -> Result<i64, SessionError>;
    fn receive(
        &mut self,
        method: &str,
        sequence: i64,
        params: Option<&Value>,
    ) -> Result<Value, SessionError>;
    fn call(&mut self, method: &str, params: Option<Value>) -> Result<Value, SessionError> {
        let sequence = self.submit(method, params.clone())?;
        self.receive(method, sequence, params.as_ref())
    }
    fn drain_events(&mut self) -> Vec<Value>;
    /// Whether nothing more can come from Codex: its output has closed. What came before is still to be drained.
    fn ended(&self) -> bool {
        false
    }
    /// `__exit__`: never raises.
    fn exit(&mut self);
}

/// A one-turn App Server helper for one measurement or one capability.
pub struct Session {
    pub backend: Backend,
    /// Codex's own `-c key=value` settings the server starts with.
    pub config: Vec<(String, String)>,
    pub measurement: Option<Measurement>,
    pub allowed: BTreeSet<&'static str>,
    process: Option<Child>,
    input: Arc<Input>,
    /// How long one line may take to be written.
    patience: Duration,
    sequence: i64,
    responses: Option<Receiver<Map>>,
    events: Events,
    counts: Arc<Mutex<Counts>>,
    subscribed: Vec<Value>,
    recovery: bool,
    reader: Option<Receiver<()>>,
    own: Option<(Value, Value)>,
}

impl Session {
    /// `Session(backend, measurement, capability=..., config=...)`: one of the two, never both or neither (ValueError).
    pub fn new(
        backend: Backend,
        measurement: Option<Measurement>,
        capability: Option<&str>,
        config: Vec<(String, String)>,
    ) -> Result<Session, SessionError> {
        let allowed = match (measurement, capability) {
            (Some(measurement), None) => protocol::methods_for(measurement),
            (None, Some(capability)) => protocol::methods_for_capability(capability),
            _ => return Err(FaultKind::InvalidValue.into()),
        };
        Ok(Session {
            backend,
            config,
            measurement,
            allowed,
            process: None,
            input: Arc::default(),
            patience: Duration::from_secs_f64(RECEIVE_SECONDS),
            sequence: 0,
            responses: None,
            events: Arc::default(),
            counts: Arc::default(),
            subscribed: Vec::new(),
            recovery: false,
            reader: None,
            own: None,
        })
    }

    /// A session that recovers a conversation: it never resumes one that only VS Code can run (#83). The probes, which
    /// make conversations of their own, do not ask.
    pub fn for_recovery(mut self) -> Self {
        self.recovery = true;
        self
    }

    fn start(&mut self) -> Result<(), SessionError> {
        let mut argv = self.backend.argv();
        for (key, value) in &self.config {
            argv.push("-c".to_owned());
            argv.push(format!("{key}={value}"));
        }
        argv.extend(["app-server".to_owned(), "--stdio".to_owned()]);
        let spawn = car_platform::spawn::Spawn::new(argv)
            .with_env(self.backend.environment())
            .with_cwd(&self.backend.codex_home)
            .with_streams(
                car_platform::spawn::Stream::Piped,
                car_platform::spawn::Stream::Piped,
                car_platform::spawn::Stream::Null,
            );
        let system = self.backend.system.as_ref();
        let mut child = car_codex::pairing::start_engine(system, &spawn, cfg!(test))
            .map_err(|_| FaultKind::Io)?;
        let stdout = child.stdout.take();
        let stdin = child.stdin.take();
        let pid = Value::from(i64::from(child.id()));
        self.process = Some(child);
        if let Some(stdin) = stdin {
            self.input.open(stdin).map_err(|_| FaultKind::Io)?;
        }
        self.own = car_codex::pairing::own_server(self.backend.system.as_ref(), &pid)?;
        let (send, receive) = sync_channel(RESPONSES);
        self.responses = Some(receive);
        if let Some(stdout) = stdout {
            let (input, events, counts) = (
                Arc::clone(&self.input),
                Arc::clone(&self.events),
                Arc::clone(&self.counts),
            );
            let (done, finished) = sync_channel(1);
            car_machine::stack::spawn_deep(move || {
                reading(stdout, input, send, events, counts);
                let _ = done.send(());
            });
            self.reader = Some(finished);
        }
        Ok(())
    }

    fn hello(&mut self) -> Result<(), SessionError> {
        let mut info = Map::new();
        info.insert("name".into(), "codex_auto_resume".into());
        info.insert(
            "version".into(),
            self.backend.product_version.as_str().into(),
        );
        let mut capabilities = Map::new();
        capabilities.insert("experimentalApi".into(), Value::Bool(true));
        let mut params = Map::new();
        params.insert("clientInfo".into(), Value::Object(info));
        params.insert("capabilities".into(), Value::Object(capabilities));
        let response = self.call("initialize", Some(Value::Object(params)))?;
        let Value::Object(reply) = &response else {
            return Err(SessionError::Adapter("protocol_home_mismatch"));
        };
        let home = match reply.get("codexHome") {
            None => String::new(),
            Some(Value::Str(text)) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
            Some(_) => return Err(FaultKind::WrongKind.into()),
        };
        let resolved = self
            .backend
            .system
            .resolve(&car_config::winpath::path_str(&home))
            .ok_or(FaultKind::Io)?;
        let fold = |text: &str| car_codex::refold::lower_points(&car_codex::refold::points(text));
        if fold(&resolved) != fold(&self.backend.codex_home) {
            return Err(SessionError::Adapter("protocol_home_mismatch"));
        }
        let mut initialized = Map::new();
        initialized.insert("method".into(), "initialized".into());
        let initialized = Value::Object(initialized);
        car_adv_machine::outside_the_gil(|| self.input.write(&initialized, self.patience))
    }

    /// `declined_count()`: how many requests were answered with their refusal so far.
    pub fn declined_count(&self) -> i64 {
        self.counts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .declined
            .values()
            .sum()
    }

    /// The two counters by method: (declined, refused).
    pub fn counted(&self) -> (BTreeMap<String, i64>, BTreeMap<String, i64>) {
        let held = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        (held.declined.clone(), held.refused.clone())
    }

    /// `receive(method, sequence, params, seconds)`.
    pub fn receive_within(
        &mut self,
        method: &str,
        sequence: i64,
        params: Option<&Value>,
        seconds: f64,
    ) -> Result<Value, SessionError> {
        let unavailable = SessionError::Adapter("protocol_unavailable");
        let deadline = Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
        let Some(answers) = &self.responses else {
            return Err(unavailable);
        };
        let wanted = Value::from(sequence);
        // Each answer waited for outside the runtime's Gil, as `queue.get(timeout=...)` waits with the GIL let go (seat
        // advgil); what is done with it after is the runtime's again.
        while Instant::now() < deadline {
            let left = deadline
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(10));
            let response = match car_adv_machine::outside_the_gil(|| answers.recv_timeout(left)) {
                Ok(response) => response,
                Err(RecvTimeoutError::Timeout) => return Err(unavailable),
                // The audit's F6, its advanced half (seat fixb): a reader that has ended (the helper exited, or sent a
                // line nested too deep) answers protocol_unavailable at once - the reference's queue.get waited its whole
                // time for nothing, on this call and every later one. A real timeout still waits.
                Err(RecvTimeoutError::Disconnected) => return Err(unavailable),
            };
            if !pyval::eq(response.get("id").unwrap_or(&Value::Null), &wanted) {
                continue;
            }
            if response.contains_key("error") {
                let code = match response.get("error") {
                    Some(Value::Object(error)) => match error.get("code") {
                        Some(Value::Int(code)) => code.as_i64(),
                        _ => None,
                    },
                    _ => None,
                };
                return Err(SessionError::ByCodex {
                    method: method.to_owned(),
                    code,
                });
            }
            if method == "thread/unsubscribe"
                && let Some(Value::Object(params)) = params
            {
                let gone = params.get("threadId").cloned().unwrap_or(Value::Null);
                self.subscribed.retain(|thread| !pyval::eq(thread, &gone));
            }
            return Ok(response.get("result").cloned().unwrap_or(Value::Null));
        }
        Err(SessionError::Adapter("protocol_timeout"))
    }

    fn close(&mut self) {
        let Some(mut process) = self.process.take() else {
            return;
        };
        // A Codex that reads nothing any more is not waited for as one that does.
        self.patience = self.patience.min(Duration::from_secs_f64(EXIT_SECONDS));
        let subscribed = self.subscribed.clone();
        if self.allowed.contains("thread/unsubscribe") {
            for thread in subscribed {
                let mut params = Map::new();
                params.insert(Str::from("threadId"), thread);
                let _ = self.call("thread/unsubscribe", Some(Value::Object(params)));
            }
        }
        self.input.close();
        let stuck = self.input.stuck();
        let reader = self.reader.take();
        car_adv_machine::outside_the_gil(move || {
            if stuck {
                let _ = process.kill(); // it cannot be told that nothing more comes, nor read what waits
            }
            stop(&mut process);
            if let Some(reader) = reader {
                let _ = Deadline::seconds(JOIN_SECONDS).receive(&reader);
            }
        });
        if let Some(mark) = self.own.take() {
            car_codex::pairing::own_server_gone(&mark);
        }
    }
}

impl Channel for Session {
    /// `__enter__`: the engine checked, the server started, `initialize` answered for this home, `initialized` said.
    fn enter(&mut self) -> Result<(), SessionError> {
        // Codex's version asked and its server started outside the runtime's Gil, as `subprocess` runs them (seat advgil).
        car_adv_machine::outside_the_gil(|| self.backend.compatible())?;
        car_adv_machine::outside_the_gil(|| self.start())?;
        match self.hello() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.close();
                Err(error)
            }
        }
    }

    /// `submit(method, params)`: one request written, its sequence number.
    fn submit(&mut self, method: &str, params: Option<Value>) -> Result<i64, SessionError> {
        if !self.allowed.contains(method) {
            return Err(SessionError::Refused);
        }
        self.sequence += 1;
        let sequence = self.sequence;
        let params = params.unwrap_or_else(|| Value::Object(Map::new()));
        if method == "thread/resume"
            && let Value::Object(map) = &params
            && let Some(thread) = map.get("threadId")
            && pyval::truthy(thread)
        {
            // Also covers a retry or model restoration outside P16. Never ask
            // a server of ours to interpret a VS Code-only saved profile.
            if self.recovery
                && super::home::requires_vscode(&self.backend.codex_home, thread) == Some(true)
            {
                return Err(SessionError::Refused);
            }
            self.subscribed.push(thread.clone());
        }
        let mut request = Map::new();
        request.insert(Str::from("id"), Value::from(sequence));
        request.insert(Str::from("method"), Value::from(method));
        request.insert(Str::from("params"), params);
        let request = Value::Object(request);
        car_adv_machine::outside_the_gil(|| self.input.write(&request, self.patience))
            .map_err(|_| SessionError::Adapter("protocol_unavailable"))?;
        Ok(sequence)
    }

    fn receive(
        &mut self,
        method: &str,
        sequence: i64,
        params: Option<&Value>,
    ) -> Result<Value, SessionError> {
        self.receive_within(method, sequence, params, RECEIVE_SECONDS)
    }

    /// `drain_events()`: every notification seen so far, taken.
    fn drain_events(&mut self) -> Vec<Value> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .map(Value::Object)
            .collect()
    }

    fn ended(&self) -> bool {
        let reader = self.reader.as_ref();
        reader.is_some_and(|reader| reader.try_recv() != Err(TryRecvError::Empty))
    }

    fn exit(&mut self) {
        self.close();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

/// `submitted(session, method, params)`: one request written now, its answer awaited later.
pub enum Submitted {
    Written {
        method: String,
        sequence: i64,
        params: Option<Value>,
    },
    Failed(SessionError),
}

impl Submitted {
    /// The answer, or what the request raised.
    pub fn answer(self, session: &mut dyn Channel) -> Result<Value, SessionError> {
        match self {
            Submitted::Written {
                method,
                sequence,
                params,
            } => session.receive(&method, sequence, params.as_ref()),
            Submitted::Failed(error) => Err(error),
        }
    }
}

/// `submitted(session, method, params)`: never raises itself.
pub fn submitted(session: &mut dyn Channel, method: &str, params: Option<Value>) -> Submitted {
    match session.submit(method, params.clone()) {
        Ok(sequence) => Submitted::Written {
            method: method.to_owned(),
            sequence,
            params,
        },
        Err(error) => Submitted::Failed(error),
    }
}

#[cfg(test)]
mod reader_ended_tests {
    //! The audit's F6, its advanced half (seat fixb): `receive` on a reader that has ended answers at once.
    use super::*;

    #[test]
    fn a_receive_after_the_reader_ended_answers_at_once() {
        let backend = Backend::new(
            Arc::new(car_codex::system::Platform::new()),
            &std::env::temp_dir().to_string_lossy(),
            r"C:\no-such-folder\codex.exe",
            false,
            "0.6.27",
        );
        let mut session =
            Session::new(backend, Some(Measurement::M1), None, Vec::new()).expect("a session");
        let (sender, receiver) = std::sync::mpsc::sync_channel::<Map>(1);
        drop(sender);
        session.responses = Some(receiver);
        let started = Instant::now();
        for _ in 0..2 {
            assert_eq!(
                session.receive_within("thread/loaded/list", 1, None, 5.0),
                Err(SessionError::Adapter("protocol_unavailable"))
            );
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod shutdown;
