use super::*;
use car_machine::domain::record::Record;

#[test]
fn followed_records_reads_time_once_only_after_the_first_unqueued_unknown() {
    let mut queued = Row::new();
    queued.insert(Str::lit("state"), Value::lit("submission_unknown"));
    queued.insert(Str::lit("queue_id"), Value::lit("q"));
    let mut store = LegacyStore {
        rows: vec![Row::new(), queued.clone()],
        ..Default::default()
    };
    let states = [
        RecordState::SubmissionUnknown,
        RecordState::Queued,
        RecordState::SubmissionUnknown,
    ];
    let read = |store: &LegacyStore, expected_calls| {
        let calls = Cell::new(0);
        let result = store.followed_records(&states, None, &|| {
            assert_eq!(
                store.requested.take(),
                ["submission_unknown", "queued", "submission_unknown", "all"]
            );
            calls.set(calls.get() + 1);
            (20.0, 5.0)
        });
        assert_eq!(calls.get(), expected_calls);
        result.map(|rows| rows.into_iter().map(Record::into_row).collect::<Vec<_>>())
    };
    assert_eq!(read(&store, 0), Ok(store.rows.clone()));
    store.requested.take();
    let mut unknown = queued;
    unknown.insert(Str::lit("queue_id"), Value::Null);
    for time in [Value::Float(14.0), Value::Float(15.0), Value::lit("broken")] {
        unknown.insert(Str::lit("submitted_at"), time);
        store.rows.push(unknown.clone());
    }
    let mut kept = store.rows.clone();
    kept.remove(2);
    assert_eq!(read(&store, 1), Ok(kept));
    store.fail.set(true);
    assert_eq!(read(&store, 0), Err(Fault::from_class("StoreError")));
}

#[test]
fn default_checks_home_even_without_states() {
    let store = LegacyStore::default();
    let home = HomeKey::new(Str::from_wide(&[0xd800]));
    assert_eq!(
        store.records_with(&[], Some(&home)),
        Err(Fault::from_class("UnicodeEncodeError"))
    );
    assert!(store.requested.borrow().is_empty());
}

use car_machine::domain::record::Field;
use car_scheduler::{MarkerRow, QueueRow, RecordChanges, Source, TurnRow};

type Answer<T> = Result<T, &'static str>;

struct Script {
    answer: Answer<Row>,
    calls: Cell<usize>,
}

impl Script {
    fn read<T>(&self, make: impl FnOnce(&Row) -> T) -> Answer<T> {
        self.calls.set(self.calls.get() + 1);
        self.answer.as_ref().map(make).map_err(|e| *e)
    }

    fn rows(&self, thread: &str, marker: &str) -> Answer<Vec<Row>> {
        assert_eq!((thread, marker), ("thread", "marker"));
        self.read(|r| vec![r.clone(), Row::new(), r.clone()])
    }
}

impl Source for Script {
    fn marker_rows(&self, thread: &str, marker: &str) -> Answer<Vec<Row>> {
        self.rows(thread, marker)
    }
    fn queued_rows(&self, thread: &str, marker: &str) -> Answer<Vec<Row>> {
        self.rows(thread, marker)
    }
    fn queue_row(&self, thread: &str, queue: &str, marker: &str) -> Answer<Row> {
        assert_eq!((thread, queue, marker), ("thread", "queue", "marker"));
        self.read(Clone::clone)
    }
    fn later_turns(
        &self,
        thread: &str,
        after: &Value,
        _: Option<&str>,
        marker: &str,
    ) -> Answer<Vec<Row>> {
        assert_eq!(after, &Value::Bool(false));
        self.rows(thread, marker)
    }
    fn foreign_queued(&self, thread: &str, marker: &str) -> Answer<i64> {
        assert_eq!((thread, marker), ("thread", "marker"));
        self.read(|_| -1)
    }
}

impl Store for Script {
    fn get(&self, _: &str) -> Answer<Option<Row>> {
        unreachable!()
    }
    fn settings(&self) -> Answer<Row> {
        self.read(Clone::clone)
    }
    fn thread_enabled(&self, thread: &str) -> Answer<bool> {
        assert_eq!(thread, "thread");
        self.read(|_| false)
    }
    fn update(
        &self,
        id: &str,
        changes: &Row,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Answer<()> {
        assert_eq!((id, at, event, flags), ("id", Some(2.5), Some("event"), -5));
        self.read(|row| assert!(changes.iter().eq(row.iter())))
    }
    fn correlate(&self, id: &str, turn: &str, now: f64, options: &Correlate) -> Answer<bool> {
        assert_eq!(
            (id, turn, now, options.state.as_str()),
            ("id", "turn", 5., "turn_started")
        );
        self.read(|_| true)
    }
    fn release_withdrawn(&self, id: &str, now: f64, proofs: &Withdrawn) -> Answer<bool> {
        assert_eq!((id, now, proofs.target.as_str()), ("id", 3., "foreign"));
        self.read(|_| false)
    }
    fn records_where(
        &self,
        _: &[&str],
        _: Option<&str>,
        _: &mut dyn FnMut(&Row) -> bool,
    ) -> Answer<Vec<Row>> {
        unreachable!()
    }
}

fn answers() -> Vec<Answer<Row>> {
    let mut cases = vec![Ok(Row::new()), Err("BrokenRead")];
    for cell in [
        Value::Null,
        Value::Bool(true),
        Value::lit("broken"),
        Value::Array(vec![Value::Null]),
    ] {
        let mut row = Row::new();
        row.insert("notify_future".into(), Value::Bool(false));
        row.insert("kind".into(), Value::lit("foreign"));
        for key in [
            "enabled",
            "observe_only",
            "poll_seconds",
            "armed_at",
            "id",
            "ordinal",
            "marker",
        ] {
            row.insert(key.into(), cell.clone());
        }
        cases.push(Ok(row));
    }
    cases
}

fn ordered(rows: Vec<Row>) -> Vec<Vec<(Str, Value)>> {
    rows.into_iter()
        .map(|row| row.into_iter().collect())
        .collect()
}

#[test]
fn every_source_answer_preserves_complete_rows_and_failures() {
    for answer in answers() {
        let script = Script {
            answer,
            calls: Cell::new(0),
        };
        let source: &dyn Source = &script;
        macro_rules! compare {
            ($old:ident, $new:ident, $kind:ident, $($arg:expr),*) => {{
                let old = source.$old($($arg),*).map(ordered).map_err(Fault::from_class);
                let new = source.$new($($arg),*).map(|v| ordered(v.into_iter().map($kind::into_row).collect()));
                assert_eq!(new, old);
                assert_eq!(script.calls.replace(0), 2);
            }};
        }
        compare!(marker_rows, try_marker_rows, MarkerRow, "thread", "marker");
        compare!(queued_rows, try_queued_rows, QueueRow, "thread", "marker");
        compare!(
            later_turns,
            try_later_turns,
            TurnRow,
            "thread",
            &Value::Bool(false),
            Some("turn"),
            "marker"
        );
        let old = source.queue_row("thread", "queue", "marker");
        let new = source.try_queue_row("thread", "queue", "marker");
        assert_eq!(
            new.map(|r| ordered(vec![r.into_row()])),
            old.map(|r| ordered(vec![r])).map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        assert_eq!(
            source.try_foreign_queued("thread", "marker"),
            source
                .foreign_queued("thread", "marker")
                .map_err(Fault::from_class)
        );
        assert_eq!(script.calls.get(), 2);
    }
}

#[test]
fn every_store_answer_is_forwarded_once_with_the_original_columns() {
    let options = Correlate::default();
    let proofs = Withdrawn {
        window: 1.,
        later_turn: false,
        marker_rows: 0,
        row_present: false,
        fresh: true,
        target: "foreign".into(),
        next_retry_at: Some(6.),
    };
    for answer in answers() {
        let changes = RecordChanges::from_columns(answer.clone().unwrap_or_default());
        let script = Script {
            answer,
            calls: Cell::new(0),
        };
        let store: &dyn Store = &script;
        let settings = store.session_settings();
        if let Ok(s) = &settings {
            let cell = match s.as_row().get("enabled") {
                None => Field::Missing,
                Some(Value::Null) => Field::Null,
                Some(Value::Bool(b)) => Field::Present(*b),
                Some(other) => Field::Odd(other),
            };
            assert_eq!((s.enabled(), s.observe_only()), (cell, cell));
        }
        assert_eq!(
            settings.map(|s| ordered(vec![s.into_row()])),
            store
                .settings()
                .map(|r| ordered(vec![r]))
                .map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        assert_eq!(
            store.try_thread_enabled("thread"),
            store.thread_enabled("thread").map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        assert_eq!(
            store.try_correlate("id", "turn", 5., &options),
            store
                .correlate("id", "turn", 5., &options)
                .map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        assert_eq!(
            store.try_release_withdrawn("id", 3., &proofs),
            store
                .release_withdrawn("id", 3., &proofs)
                .map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        assert_eq!(
            store.update_record(
                &InterruptionId::lit("id"),
                &changes,
                Some(2.5),
                Some("event"),
                -5
            ),
            store
                .update("id", changes.as_columns(), Some(2.5), Some("event"), -5)
                .map_err(Fault::from_class)
        );
        assert_eq!(script.calls.replace(0), 2);
        let bad = InterruptionId::new(Str::from_wide(&[0xdc00]));
        assert_eq!(
            store.update_record(&bad, &changes, None, None, 0),
            Err(Fault::from_class("UnicodeEncodeError"))
        );
        assert_eq!(script.calls.get(), 0);
    }
}

#[test]
fn selection_keeps_duplicate_states_and_only_matching_rows_in_source_order() {
    let states = [
        RecordState::Queued,
        RecordState::Submitting,
        RecordState::Queued,
    ];
    for answer in answers() {
        let store = LegacyStore {
            fail: Cell::new(answer.is_err()),
            rows: vec![Row::new(), answer.unwrap_or_default(), Row::new()],
            ..Default::default()
        };
        let mut seen = Vec::new();
        let old = store.records_where(
            &["queued", "submitting", "queued"],
            Some("home"),
            &mut |row| {
                seen.push(row.clone());
                seen.len() != 2
            },
        );
        let expected = (
            old.map(ordered).map_err(Fault::from_class),
            ordered(seen),
            store.requested.take(),
        );
        let mut seen = Vec::new();
        let new = store.select_records(&states, Some(&HomeKey::lit("home")), &mut |row| {
            seen.push(row.to_row().clone());
            seen.len() != 2
        });
        assert_eq!(
            (
                new.map(|v| ordered(v.into_iter().map(Record::into_row).collect())),
                ordered(seen),
                store.requested.take()
            ),
            expected
        );
        let home = HomeKey::new(Str::from_wide(&[0xd800]));
        assert_eq!(
            store.select_records(&[], Some(&home), &mut |_| unreachable!()),
            Err(Fault::from_class("UnicodeEncodeError"))
        );
        assert!(store.requested.take().is_empty());
    }
}

#[test]
fn session_switch_answers() {
    for (input, coerced, literal) in [
        (r#"{}"#, false, false),
        (r#"{"enabled":null,"observe_only":null}"#, false, false),
        (r#"{"enabled":false,"observe_only":false}"#, false, false),
        (r#"{"enabled":true,"observe_only":true}"#, true, true),
        (r#"{"enabled":0,"observe_only":0}"#, false, false),
        (r#"{"enabled":1,"observe_only":1}"#, true, false),
        (r#"{"enabled":"","observe_only":""}"#, false, false),
        (r#"{"enabled":"no","observe_only":"no"}"#, true, false),
        (r#"{"enabled":[],"observe_only":[]}"#, false, false),
        (r#"{"enabled":[null],"observe_only":[null]}"#, true, false),
        (r#"{"enabled":{},"observe_only":{}}"#, false, false),
        (r#"{"enabled":{"x":0},"observe_only":{"x":0}}"#, true, false),
    ] {
        let row = car_machine::json::from_str(input)
            .unwrap()
            .into_object()
            .unwrap();
        let script = Script {
            answer: Ok(row),
            calls: Cell::new(0),
        };
        let settings = script.session_settings().unwrap();
        let flags = [settings.enabled(), settings.observe_only()];
        assert_eq!(
            flags.map(|f| (f.coerced(), f.literal_true())),
            [(coerced, literal); 2],
            "{input}"
        );
    }
}

#[test]
fn session_switches_and_numbers_borrow_the_original_cells_independently() {
    use car_machine::domain::record::NumberRef;
    let row = Row::from([
        ("enabled".into(), Value::Bool(false)),
        ("armed_at".into(), Value::Float(10.5)),
        ("observe_only".into(), Value::lit("yes")),
        ("poll_seconds".into(), Value::from(11_i64)),
        ("notify_future".into(), Value::Bool(false)),
    ]);
    let script = Script {
        answer: Ok(row.clone()),
        calls: Cell::new(0),
    };
    let answer = script.session_settings().unwrap();
    assert_eq!(
        (
            answer.enabled(),
            answer.armed_at(),
            answer.observe_only(),
            answer.poll_seconds()
        ),
        (
            Field::Present(false),
            Field::Present(NumberRef::Float(10.5)),
            Field::Odd(&row["observe_only"]),
            Field::Present(11)
        )
    );
    assert!(answer.observe_only().coerced());
    assert!(!answer.observe_only().literal_true());
    assert_eq!(ordered(vec![answer.into_row()]), ordered(vec![row]));
}
