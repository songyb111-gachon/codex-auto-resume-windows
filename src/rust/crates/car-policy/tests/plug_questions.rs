//! Each complete answer, and the ordered calls that produced it, as they were when every question had an older twin.
use car_machine::domain::{ids, record::RecordRef};
use car_machine::json::{self, Str, Value};
use car_machine::lax::Fault;
use car_policy::plug::*;

#[path = "byvalue/mod.rs"]
mod byvalue;
use byvalue::{Loose, Values};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

fn v(s: &str) -> Value {
    json::from_str(s).unwrap()
}
fn written(value: &Value) -> String {
    json::to_string(value, &json::Options::new()).unwrap()
}
fn record(id: char) -> Value {
    let key = id.to_string().repeat(64);
    let marker = ids::short_marker(&key);
    v(&format!(
        r#"{{"record_id":"{key}","marker":"{marker}","state":"waiting","words":"a","sent_at":null,"thread_id":"11111111-1111-7111-8111-111111111111"}}"#
    ))
}
fn power() -> Value {
    v(
        r#"{"threads":["12345678-1234-1234-1234-123456789abc","00000000-0000-0000-0000-000000000000","12345678-1234-1234-1234-123456789abc"],"tasks":"met"}"#,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Present,
    Absent,
    Odd,
    Failed,
    Panic,
}
use Mode::*;

type Trace = Arc<Mutex<Vec<String>>>;
#[derive(Clone)]
struct Probe {
    mode: Mode,
    calls: Trace,
}
impl Probe {
    fn mark(&self, line: impl Into<String>) {
        self.calls.lock().unwrap().push(line.into())
    }
    fn result<T>(&self, good: T, empty: T, odd: T) -> Result<T, HookFailed> {
        match self.mode {
            Present => Ok(good),
            Absent => Ok(empty),
            Odd => Ok(odd),
            Failed => Err(HookFailed),
            Panic => panic!("hook"),
        }
    }
    fn answer<T>(&self, good: T, odd: T) -> Hook<T> {
        self.result(Answer::Is(good), Answer::Defer, Answer::Is(odd))
    }
    fn decision(&self, word: Alternative) -> Hook<Alternative> {
        self.answer(word, Alternative::QueueForOpen)
    }
    fn object<T>(&self, make: impl Fn() -> T) -> Hook<T> {
        self.result(Answer::Is(make()), Answer::Defer, Answer::Is(make()))
    }
    fn held_reason(&self, name: &str) -> Result<Value, HookFailed> {
        let first = self.calls.lock().unwrap().iter().all(|line| line != name);
        self.mark(name);
        self.result(
            Value::from(if first { "first" } else { "later" }),
            Value::Null,
            Value::Bool(true),
        )
    }
}
struct World(i64);
impl View for World {
    fn now(&self) -> f64 {
        self.0 as f64
    }
}
impl Ledger for World {
    fn execute(&mut self, _: &str, _: &[Value]) -> Result<Vec<Vec<Value>>, Fault> {
        self.0 += 1;
        Ok(vec![vec![Value::Float(self.0 as f64)]])
    }
}
impl Channel for Probe {
    fn send(&self, _: &str, prompt: &Str, _: Option<&str>, _: Still<'_>) -> Value {
        Value::Str(prompt.clone())
    }
    fn pools(&self) -> Result<bool, HookFailed> {
        self.mark("pools");
        if self.mode == Odd {
            Err(HookFailed)
        } else {
            Ok(true)
        }
    }
}
impl Route for Probe {
    fn resume(
        &self,
        thread: &str,
        _: Option<&dyn Fn() -> bool>,
        _: Option<&Str>,
        _: Option<&str>,
    ) -> Value {
        thread.into()
    }
    fn takes_words(&self) -> Result<bool, HookFailed> {
        self.mark("takes_words");
        if self.mode == Odd {
            Err(HookFailed)
        } else {
            Ok(true)
        }
    }
}
impl StartRoute for Probe {
    fn start(&self, command: &[String]) -> Value {
        command[0].as_str().into()
    }
}
impl Errand for Probe {
    fn run(&self, view: &dyn View, _: &mut Guards<'_>) -> Result<Value, HookFailed> {
        Ok(Value::Float(view.now()))
    }
}

impl Values for Probe {
    fn edition(&self) -> Edition {
        self.mark("edition");
        Edition::Advanced
    }
    fn badge(&self) -> &'static str {
        self.mark("badge");
        "badge"
    }
    fn damaged(&self) -> Option<PlugFailure> {
        self.mark("damaged");
        Some(PlugFailure::ApiMismatch)
    }
    fn records(&self, view: &dyn View) -> Hook<Vec<Value>> {
        self.mark(format!("records {}", view.now()));
        self.answer(vec![record('a')], vec![Value::Null])
    }
    fn resumes_after_pause(&self, id: &str) -> Result<bool, HookFailed> {
        self.mark(format!("resumes {id}"));
        self.result(true, false, false)
    }
    fn gate(&self, name: &str, r: &Value, g: &Value) -> Hook<Alternative> {
        self.mark(format!("gate {name} {} {}", written(r), written(g)));
        self.decision(Alternative::AsTimeout)
    }
    fn text(&self, r: &Value, t: &Str) -> Hook<Str> {
        self.mark(format!("text {} {t:?}", written(r)));
        self.answer("changed".into(), "".into())
    }
    fn sender(&self, r: &Value) -> Hook<Box<dyn Channel>> {
        self.mark(format!("sender {}", written(r)));
        self.object(|| Box::new(self.clone()) as _)
    }
    fn outcome(&self, r: &Value, s: &str) -> Hook<Alternative> {
        self.mark(format!("outcome {} {s}", written(r)));
        self.decision(Alternative::Hold)
    }
    fn schedule(&self, r: &Value, d: &Value) -> Hook<Alternative> {
        self.mark(format!("schedule {} {}", written(r), written(d)));
        self.decision(Alternative::Resend)
    }
    fn tick(&self, w: &dyn View) -> Hook<Box<dyn Errand>> {
        self.mark(format!("tick {}", w.now()));
        self.object(|| Box::new(self.clone()) as _)
    }
    fn start_route(&self, r: &Value) -> Hook<Box<dyn StartRoute>> {
        self.mark(format!("start_route {}", written(r)));
        self.object(|| Box::new(self.clone()) as _)
    }
    fn surface(&self, s: Surface, r: &Value) -> Hook<Value> {
        self.mark(format!("surface {s:?} {}", written(r)));
        self.answer(v(r#"{"z":2,"a":0}"#), Value::Null)
    }
    fn claim_ledger(
        &self,
        c: &mut dyn Ledger,
        r: &Value,
        n: f64,
        p: &[Point],
    ) -> Hook<Alternative> {
        self.mark(format!(
            "claim {:?} {} {n} {p:?}",
            c.execute("test", &[]),
            written(r)
        ));
        self.decision(Alternative::Hold)
    }
    fn partition(&self, r: &[Value]) -> Hook<Value> {
        self.mark(format!(
            "partition {:?}",
            r.iter().map(written).collect::<Vec<_>>()
        ));
        self.answer(v("5"), v("5.0"))
    }
    fn supervise(&self, r: &Value) -> Hook<Alternative> {
        self.mark(format!("supervise {}", written(r)));
        self.decision(Alternative::Restart)
    }
    fn moved(&self, r: &Value, s: &str) -> Hook<()> {
        self.mark(format!("moved {} {s}", written(r)));
        self.answer((), ())
    }
    fn delivery(&self, r: &Value) -> Hook<Alternative> {
        self.mark(format!("delivery {}", written(r)));
        self.decision(Alternative::Silent)
    }
    fn unloaded(&self, r: &Value) -> Hook<Unloaded> {
        self.mark(format!("unloaded {}", written(r)));
        self.object(|| Unloaded::Route(Box::new(self.clone())))
    }
    fn admission(&self, r: &Value) -> Hook<Alternative> {
        self.mark(format!("admission {}", written(r)));
        self.decision(Alternative::Capacity)
    }
    fn sessions(&self) -> Hook<Vec<Value>> {
        self.mark("sessions");
        self.answer(
            vec!["ide".into(), "cli".into(), "ide".into()],
            vec!["cli".into(), v("[]")],
        )
    }
    fn eligibility(&self) -> Hook<Vec<Value>> {
        self.mark("eligibility");
        self.answer(
            vec!["every_desktop".into()],
            vec!["every_desktop".into(), "unknown".into()],
        )
    }
    fn notice(&self, r: &Value) -> Hook<()> {
        self.mark(format!("notice {}", written(r)));
        self.answer((), ())
    }
    fn power(&self, r: &Value) -> Hook<Value> {
        self.mark(format!("power {}", written(r)));
        self.answer(power(), v(r#"{"threads":[],"tasks":"bad"}"#))
    }
    fn resident(&self, w: &dyn View) -> Hook<Box<dyn Errand>> {
        self.mark(format!("resident {}", w.now()));
        self.object(|| Box::new(self.clone()) as _)
    }
    fn verify(&self, r: &Value) -> Hook<Alternative> {
        self.mark(format!("verify {}", written(r)));
        self.decision(Alternative::NotConfirmed)
    }
    fn wants(&self, p: Point) -> Result<bool, HookFailed> {
        self.mark(format!("wants {p:?}"));
        if p == Point::Gates {
            self.result(true, false, false)
        } else {
            Ok(true)
        }
    }
    fn edition_changed(&self, e: Edition) -> Result<(), HookFailed> {
        self.mark(format!("edition_changed {e:?}"));
        self.result((), (), ())
    }
    fn codex(&self, e: &str, h: &str) -> Result<(), HookFailed> {
        self.mark(format!("codex {e} {h}"));
        self.result((), (), ())
    }
    fn conversation_off(&self, t: &str) -> Result<(), HookFailed> {
        self.mark(format!("off {t}"));
        self.result((), (), ())
    }
    fn start_held(&self) -> Result<Value, HookFailed> {
        self.held_reason("start_held")
    }
    fn supervise_held(&self) -> Result<Value, HookFailed> {
        self.held_reason("supervise_held")
    }
    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        self.mark("elsewhere");
        self.result(vec!["a".into()], vec![], vec![String::new()])
    }
}

fn sender(s: Sender) -> Option<(bool, Value)> {
    match s {
        Sender::Backend => None,
        Sender::Channel {
            concurrent,
            channel,
        } => Some((
            concurrent,
            channel.send("thread", &"probe".into(), None, &|| true),
        )),
    }
}
fn route(r: UnloadedAnswer) -> Option<(bool, Value)> {
    match r {
        UnloadedAnswer::Defer => None,
        UnloadedAnswer::Queued(q) => Some((false, Alternative::from(q).as_str().into())),
        UnloadedAnswer::Route { route, words } => {
            Some((words, route.resume("thread", None, None, None)))
        }
    }
}
fn run(e: Answer<Box<dyn Errand>>) -> Answer<Result<Value, HookFailed>> {
    e.map(|e| e.run(&World(99), &mut |_| unreachable!()))
}

fn plug(mode: Mode) -> (Guarded, Trace) {
    let calls = Trace::default();
    (
        Guarded::new(Box::new(Loose(Probe {
            mode,
            calls: calls.clone(),
        }))),
        calls,
    )
}

#[test]
fn each_question_is_asked_once_and_answered_as_recorded() {
    let row = v(r#"{"record_id":"r","z":3,"a":"a"}"#);
    let r = RecordRef::from_value(&row).unwrap();
    let gates = v(r#"{"z":["PASS","ok"],"a":["WAIT","other"]}"#);
    let vector = GateQuestion::read_gates(&gates).unwrap();
    let due = v("123456789012345678901234567890");
    let text = Str::lit("prompt");
    let rows = [row.clone(), v("{}")];
    let refs = rows
        .each_ref()
        .map(|row| RecordRef::from_value(row).unwrap());
    let view = &World(19) as &dyn View;
    let points = &[Point::Schedule, Point::Gates];
    let mut seen = String::new();
    for mode in [Present, Absent, Odd, Failed, Panic] {
        let (new, calls) = plug(mode);
        let mut known = 0;
        writeln!(seen, "== {mode:?}").unwrap();
        macro_rules! seen {
            ($after:expr) => {{
                let after = $after;
                let calls = calls.lock().unwrap();
                let asked = &calls[known..];
                writeln!(seen, "{asked:?} -> {after:?}, {} failed", new.failures()).unwrap();
                known = calls.len();
            }};
        }
        seen!(new.edition());
        seen!(new.badge());
        seen!(new.held().damaged());
        seen!(
            new.record_candidates(view.into())
                .map(|rs| rs.into_iter().map(Value::from).collect::<Vec<_>>())
        );
        seen!(new.resumes_after_pause("a"));
        seen!(
            new.gate_question(GateQuestion::new("name", r, &vector))
                .map(Alternative::from)
        );
        seen!(new.text_question(TextQuestion::new(r, &text)));
        seen!(sender(new.sender_question(r.into())));
        seen!(
            new.outcome_question(OutcomeQuestion::new(r, "ended"))
                .map(Alternative::from)
        );
        seen!(
            new.schedule_question(ScheduleQuestion::from_due(r, &due))
                .map(Alternative::from)
        );
        seen!(run(new.tick_question(view.into())));
        seen!(
            new.start_request((&row).into())
                .map(|s| s.start(&["test".into()]))
        );
        seen!(
            new.surface_question(SurfaceFacts::new(Surface::Status, &row))
                .map(|x| written(&x.into()))
        );
        let mut b = World(1);
        seen!({
            let (answer, broke) =
                new.claim_question_checked(ClaimQuestion::new(&mut b, r, 33.5, points));
            assert_eq!(broke, matches!(mode, Failed | Panic));
            (answer.map(Alternative::from), broke)
        });
        seen!(
            new.claim_question(ClaimQuestion::new(&mut b, r, 33.5, points))
                .map(Alternative::from)
        );
        assert_eq!(b.0, 3);
        seen!(new.partition_question(PartitionQuestion::new(&refs)));
        seen!(
            new.supervision_question((&row).into())
                .map(Alternative::from)
        );
        seen!(new.movement(Movement::new(r, "session_withdrawn")));
        seen!(new.delivery_question(r.into()).map(Alternative::from));
        seen!(route(new.unloaded_question(r.into())));
        seen!(new.admission_question(r.into()).map(Alternative::from));
        seen!(
            new.session_kinds()
                .into_iter()
                .map(|k| k.as_str().to_owned())
                .collect::<Vec<_>>()
        );
        seen!(
            new.widenings()
                .into_iter()
                .map(|k| k.as_str().to_owned())
                .collect::<Vec<_>>()
        );
        seen!(new.notice(&|| Some(row.clone())));
        seen!(
            new.power_question((&row).into())
                .map(|x| written(&x.into_value()))
        );
        seen!(run(new.resident_question(view.into())));
        seen!(
            new.verify_question(VerifyQuestion::new(r, 22.5))
                .map(Alternative::from)
        );
        seen!(new.wants(Point::Gates));
        if mode != Panic {
            seen!(new.held().edition_changed(Edition::Standard));
        }
        seen!(new.codex("exe", "home"));
        seen!(new.conversation_off("thread"));
        for _ in 0..2 {
            seen!(new.read_start_held());
            seen!(new.read_supervise_held());
        }
        let failures = new.failures();
        seen!(new.served_elsewhere());
        assert_eq!(calls.lock().unwrap().len(), known);
        assert_eq!(new.failures(), failures);
        if matches!(mode, Present | Absent | Odd) {
            assert_eq!(failures, 0)
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/plug_questions.txt");
    if std::env::var_os("CAR_WRITE_PLUG_QUESTIONS").is_some() {
        std::fs::write(path, &seen).unwrap();
    }
    let recorded = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    for (line, (now, then)) in seen.lines().zip(recorded.lines()).enumerate() {
        assert_eq!(now, then, "line {}", line + 1);
    }
    assert_eq!(seen.lines().count(), recorded.lines().count());
}
struct Notices {
    wants: Mode,
    hook: Mode,
    calls: Trace,
}
impl Plug for Notices {
    fn wants(&self, p: Point) -> Result<bool, HookFailed> {
        self.calls.lock().unwrap().push(format!("wants {p:?}"));
        match self.wants {
            Present => Ok(true),
            Failed => Err(HookFailed),
            Panic => panic!("wants"),
            _ => Ok(false),
        }
    }
    fn notice_question(&self, q: NoticeFacts<'_>) -> Hook<()> {
        self.calls.lock().unwrap().push(written(q.fields));
        match self.hook {
            Failed => Err(HookFailed),
            Panic => panic!("notice"),
            _ => Ok(Answer::Defer),
        }
    }
}
#[test]
fn notice_counts_wants_maker_hook_and_failures_independently() {
    let null = Guarded::null();
    let called = std::cell::Cell::new(false);
    null.notice(&|| {
        called.set(true);
        None
    });
    assert!(!called.get());
    for (wants, maker, hook, trace, failures) in [
        (Absent, Present, Present, "wants Notice", 0),
        (Failed, Present, Present, "wants Notice", 1),
        (Panic, Present, Present, "wants Notice", 1),
        (Present, Panic, Present, "wants Notice make", 0),
        (Present, Absent, Present, "wants Notice make", 0),
        (Present, Present, Failed, "wants Notice make 42", 1),
        (Present, Present, Panic, "wants Notice make 42", 1),
        (Present, Present, Present, "wants Notice make 42", 0),
    ] {
        let calls = Trace::default();
        let g = Guarded::new(Box::new(Notices {
            wants,
            hook,
            calls: calls.clone(),
        }));
        g.notice(&|| {
            calls.lock().unwrap().push("make".into());
            match maker {
                Panic => panic!("make"),
                Absent => None,
                _ => Some(v("42")),
            }
        });
        assert_eq!(calls.lock().unwrap().join(" "), trace);
        assert_eq!(g.failures(), failures);
    }
}
struct Candidates(Vec<Value>);
impl Plug for Candidates {
    fn record_candidates(&self, _: RecordQuery<'_>) -> Hook<RecordCandidates> {
        Ok(Answer::Is(RecordCandidates::new(self.0.clone())))
    }
}

#[test]
fn the_ninth_record_never_replaces_an_invalid_or_duplicate_first_eight() {
    let mut rows = vec![record('a'); 8];
    rows[1] = Value::Null;
    rows.push(record('b'));
    let expected = hands::records_of(Some(&rows[..1])).unwrap();
    assert_eq!(expected.len(), 1);
    let guard = Guarded::new(Box::new(Candidates(rows.clone())));
    let view = &World(0) as &dyn View;
    let got = guard.record_candidates(view.into()).unwrap();
    assert_eq!(
        got.into_iter().map(Value::from).collect::<Vec<_>>(),
        expected
    );
    let mut flight = record('b').into_object().unwrap();
    flight.insert("words".into(), Value::Null);
    flight.insert("state".into(), "in_flight".into());
    flight.insert("sent_at".into(), v(&"9".repeat(400)));
    let bad = Value::Object(flight);
    rows[8] = bad.clone();
    assert_eq!(RecordCandidates::new(rows).finish().unwrap().len(), 1);
    let guard = Guarded::new(Box::new(Candidates(vec![bad])));
    assert_eq!(
        guard.record_candidates(view.into()).unwrap_err(),
        Fault::from_class("OverflowError")
    );
    assert_eq!(guard.failures(), 0);
}

#[test]
fn ordinary_defaults_and_unwanted_questions() {
    let row = record('a');
    let r = RecordRef::from_value(&row).unwrap();
    let view = &World(0) as &dyn View;
    for g in [Guarded::null(), Guarded::new(Box::new(NullPlug))] {
        assert_eq!(g.edition(), Edition::Standard);
        assert!(g.record_candidates(view.into()).unwrap().is_empty());
        assert_eq!(
            g.gate_question(GateQuestion::new("name", r, &Default::default())),
            Answer::Defer
        );
        assert_eq!(g.partition_question(PartitionQuestion::new(&[r])), 1);
        assert_eq!(
            g.claim_question_checked(ClaimQuestion::new(&mut World(0), r, 4.5, &[])),
            (Answer::Defer, false)
        );
        assert_eq!(g.read_start_held(), None);
        assert_eq!(g.read_supervise_held(), None);
        assert_eq!(g.verify_question(VerifyQuestion::new(r, 0.)), Answer::Defer);
        assert!(g.power_question((&row).into()).is_none());
        assert_eq!(g.failures(), 0);
    }
    let calls = Trace::default();
    let g = Guarded::new(Box::new(Notices {
        wants: Failed,
        hook: Present,
        calls: calls.clone(),
    }));
    assert_eq!(g.verify_question(VerifyQuestion::new(r, 0.)), Answer::Defer);
    assert!(g.power_question((&row).into()).is_none());
    assert_eq!(calls.lock().unwrap().join(" "), "wants Verify wants Power");
    assert_eq!(g.failures(), 2);
}
