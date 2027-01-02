use super::*;
use car_machine::domain::record::Record;
use car_machine::json::{self, Map, Options, Value};

fn fixture(name: &str, check: impl FnOnce(&Watcher, &car_control::Control, &car_store::Store)) {
    fixture_with(name, null, check);
}

fn fixture_with(
    name: &str,
    plug: Factory,
    check: impl FnOnce(&Watcher, &car_control::Control, &car_store::Store),
) {
    let base = std::env::temp_dir().join(format!("car-look-{name}-{}", std::process::id()));
    let home = base.to_string_lossy().into_owned();
    let paths = crate::app::paths(Some(&home), &home).unwrap();
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    {
        let popup = crate::surface::new_popup();
        let acted = crate::surface::held(&popup).acted.clone();
        let watcher = Watcher {
            events: Arc::new(Events::new()),
            state: Arc::new(Mutex::new(Some(paths.state_dir))),
            home: Some(home.clone()),
            project_root: home,
            plug: Arc::new(SharedPlug::new(plug)),
            popup,
            acted,
            thread: Mutex::new(None),
        };
        let control = watcher.control().unwrap();
        control.set_enabled(true).unwrap();
        let store = control.open_current().unwrap();
        check(&watcher, &control, &store);
    }
    std::fs::remove_dir_all(base).unwrap();
}

fn cases() -> Vec<(Record, &'static str)> {
    let mut rows = [
        (
            r#"{"state":"waiting_retry","last_error":"queue_process_not_started"}"#,
            "failed_retryable",
        ),
        (r#"{"state":"submitting","queue_id":[1]}"#, "submitted"),
        (
            r#"{"state":"submitting","queue_id":[],"last_error":false}"#,
            "submission_claimed",
        ),
        (
            r#"{"state":"submitting","last_error":"awaiting_delivery_receipt"}"#,
            "submitted",
        ),
        (r#"{"state":"waiting_retry","last_error":{}}"#, "scheduled"),
        (r#"{}"#, "outcome_unverified"),
        (r#"{"state":null}"#, "outcome_unverified"),
        (r#"{"state":false}"#, "outcome_unverified"),
        (r#"{"state":"future"}"#, "outcome_unverified"),
    ]
    .map(|(s, code)| {
        (
            Record::from_row(json::from_str(s).unwrap().into_object().unwrap()),
            code,
        )
    })
    .to_vec();
    let states = car_machine::vocab_gen::domain_states::STATES;
    let codes = [
        "cancelled",
        "no_progress",
        "failed_terminal",
        "handed_over",
        "exhausted",
        "outcome_unverified",
        "submitted",
        "recovered",
        "recovery_failed",
        "delivered_legacy",
        "exhausted",
        "stopped_by_user",
        "submission_unknown",
        "submission_claimed",
        "superseded",
        "superseded",
        "failed_terminal",
        "turn_finishing",
        "turn_running",
        "scheduled",
        "waiting_thread",
        "waiting_thread",
        "waiting_usage",
        "waiting_reset",
        "waiting_reset",
        "scheduled",
        "withdrawing",
    ];
    assert_eq!(states.len(), codes.len());
    rows.extend(states.iter().zip(codes).map(|(&state, code)| {
        (
            Record::from_row(Map::from([("state".into(), state.into())])),
            code,
        )
    }));
    rows
}

fn wire(value: &Value) -> String {
    json::to_string(value, &Options::wire()).unwrap()
}

#[test]
fn ordered_tick_answers() {
    fixture("answers", |_, control, store| {
        let mut look = control.look(store).unwrap();
        let cases = cases();
        for (row, code) in &cases {
            assert_eq!(
                car_machine::domain::public::public_code(row.as_value()),
                Ok(*code)
            );
        }
        for n in [0, 1, 3, 1000] {
            let mut expected = control.observe().unwrap();
            expected.pending = n as i64;
            look.pending.clear();
            for (row, code) in cases.iter().cycle().take(n) {
                look.pending.push(row.clone());
                if let Some((_, count)) = expected
                    .codes
                    .iter_mut()
                    .find(|(k, _)| k.as_str() == Some(*code))
                {
                    *count += 1;
                } else {
                    expected.codes.push(((*code).into(), 1));
                }
            }
            assert_eq!(
                wire(&control.get_status_with(store, &look).unwrap()),
                wire(&expected.to_value())
            );
        }
        for state in [Value::Array(vec![]), Value::Object(Map::new())] {
            look.pending
                .push(Record::from_row(Map::from([("state".into(), state)])));
            assert_eq!(
                control.get_status_with(store, &look),
                Err(car_control::Failure::Other("TypeError".into()))
            );
            look.pending.pop();
        }
    });
}

#[cfg(feature = "soak-probe")]
#[test]
#[ignore = "run alone with the process allocation counter"]
fn look_cost() {
    fixture("cost", |_, control, store| {
        let mut look = control.look(store).unwrap();
        let mut measure = |n| {
            look.pending = cases()
                .into_iter()
                .cycle()
                .take(n)
                .map(|(row, _)| row)
                .collect();
            let read = || control.get_status_with(store, &look).unwrap();
            drop(read());
            let before = crate::probe::rust_heap();
            let cycles = car_platform::win::thread_cycles().unwrap();
            let answer = read();
            let elapsed = car_platform::win::thread_cycles().unwrap() - cycles;
            let after = crate::probe::rust_heap();
            std::hint::black_box(answer);
            let calls = after.2 - before.2;
            println!(
                "{n} rows: {calls} allocations, {} live bytes, {elapsed} cycles",
                after.0 as i64 - before.0 as i64
            );
            calls
        };
        assert!(measure(1000) <= measure(cases().len()) + 32);
    });
}

// Model the previous event boundary independently of ownership and queue storage.
fn event(snapshot: Map, field: Map) -> String {
    wire(&Value::Object(Map::from([
        ("kind".into(), "snapshot".into()),
        ("snapshot".into(), Value::Object(snapshot)),
        ("popup".into(), Value::Object(field)),
    ])))
}

fn rows(n: usize) -> Vec<Record> {
    cases()
        .into_iter()
        .cycle()
        .take(n)
        .enumerate()
        .map(|(i, (row, _))| {
            let mut fields = row.into_row();
            fields.insert("interruption_id".into(), format!("{i:064x}").into());
            fields.insert("thread_id".into(), "thread".into());
            Record::from_row(fields)
        })
        .collect()
}

/// An edition whose due messages the status names.
fn due(_: &car_config::Paths) -> car_policy::plug::Guarded {
    use car_policy::plug::{Answer, Guarded, Hook, Plug, Surface, SurfaceFacts, SurfaceFields};
    struct Due;
    impl Plug for Due {
        fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
            if q.name != Surface::Status {
                return Ok(Answer::Defer);
            }
            let added = json::from_str(r#"{"due_prompts":2}"#).unwrap();
            Ok(Answer::Is(SurfaceFields::checked(&added).unwrap()))
        }
    }
    Guarded::new(Box::new(Due))
}

#[test]
fn a_due_message_waits_on_the_icon_as_it_does_in_the_popup() {
    use crate::surface::{ControlPopup, held, tick_view};
    for (plug, messages) in [(null as Factory, 0i64), (due, 2)] {
        fixture_with("due", plug, |watcher, control, store| {
            let mut look = control.look(store).unwrap();
            for (states, waiting, running) in
                [(&[][..], 0, 0), (&["waiting_retry", "submitted"][..], 1, 1)]
            {
                look.pending = states
                    .iter()
                    .map(|&s| Record::from_row(Map::from([("state".into(), s.into())])))
                    .collect();
                let counts = Map::from([
                    ("waiting".into(), Value::from(waiting)),
                    ("running".into(), Value::from(running)),
                ]);
                // A tick after a click counts again from the popup's own reading, which has no recovery here.
                for (before, own) in [(0, waiting), (1, 0)] {
                    tick_view(
                        &watcher.popup,
                        ControlPopup {
                            control,
                            source: None,
                        },
                        (store, &look),
                        before,
                        counts.clone(),
                        1_700_000_000.,
                        &watcher.events,
                    );
                    let event = watcher.events.next(Duration::ZERO).unwrap();
                    let snapshot = car_machine::pyval::get(&event, "snapshot").unwrap();
                    let said = car_machine::pyval::get(snapshot, "waiting").unwrap();
                    assert_eq!(said, &Value::from(own + messages), "{before}");
                }
            }
            // A click's own snapshot counts them once more, not on top of the last.
            let mut shared = held(&watcher.popup);
            for _ in 0..2 {
                assert!(shared.refresh_snapshot(control));
                let now = shared.snapshot.as_ref().unwrap();
                assert_eq!(now["waiting"], Value::from(messages));
            }
        });
    }
}

#[test]
fn ordered_events() {
    use crate::surface::{ControlPopup, held, tick_view, unavailable};
    fixture("events", |watcher, control, store| {
        let popup = &watcher.popup;
        let events = &watcher.events;
        let now = 1_700_000_000.;
        let mut look = control.look(store).unwrap();
        let mut expected = Vec::new();
        for n in [0, 1, 3, 1000] {
            look.pending = rows(n);
            let mut snapshot = Map::from([("pending".into(), (n as i64).into())]);
            tick_view(
                popup,
                ControlPopup {
                    control,
                    source: None,
                },
                (store, &look),
                0,
                snapshot.clone(),
                now,
                events,
            );
            if n >= 3 {
                snapshot.insert("recovering".into(), true.into());
            }
            let mut reference = crate::surface::Shared::default();
            let listed = control.pending_with(store, &look, None).unwrap();
            let status = control
                .get_status_with(store, &look)
                .unwrap()
                .into_object()
                .unwrap();
            reference.model.apply_read(listed, status).unwrap();
            reference.read = true;
            expected.push(event(snapshot, reference.field(now).map));
        }
        // An older failed tick must not replace the click. A current failure must.
        watcher.acted.finished();
        unavailable(popup, events, 0);
        unavailable(popup, events, 1);
        {
            let mut shared = held(popup);
            let failed = Map::from([("unavailable".into(), true.into())]);
            let mut field = shared.field(now).map;
            expected.push(event(failed.clone(), field.clone()));
            let mut last = failed;
            last.insert("failure_unseen".into(), false.into());
            last.insert("unconfirmed_unseen".into(), false.into());
            last.insert("power_nonce".into(), Value::Null);
            last.insert("power_countdown".into(), false.into());
            last.insert("power_armed".into(), Value::Null);
            field.insert("revision".into(), 1.into());
            expected.push(event(last, field));
            watcher.snapshot_now(control, &mut shared);
        }
        events.end(0);
        expected.push(wire(
            &json::from_str(r#"{"kind":"ended","exit_code":0}"#).unwrap(),
        ));
        for (i, answer) in expected.iter().enumerate() {
            let actual = wire(&events.next(Duration::ZERO).expect("missing event"));
            assert_eq!(&actual, answer, "event {i}");
        }
        assert!(events.next(Duration::ZERO).is_none());
    });
}

fn payload(n: usize) -> Map {
    Map::from([(
        "extra".into(),
        Value::Array(
            rows(n)
                .into_iter()
                .map(|r| Value::Object(r.into_row()))
                .collect(),
        ),
    )])
}

#[test]
fn retains_the_tick_storage_through_a_click() {
    use crate::surface::{ControlPopup, held, tick_view};
    fixture("storage", |watcher, control, store| {
        let look = control.look(store).unwrap();
        let address = |snapshot: &Map| {
            let Value::Array(rows) = &snapshot["extra"] else {
                panic!()
            };
            rows.as_ptr()
        };
        let snapshot = payload(3);
        let original = address(&snapshot);
        tick_view(
            &watcher.popup,
            ControlPopup {
                control,
                source: None,
            },
            (store, &look),
            0,
            snapshot,
            100.,
            &watcher.events,
        );
        let mut shared = held(&watcher.popup);
        assert_eq!(address(shared.snapshot.as_ref().unwrap()), original);
        watcher.snapshot_now(control, &mut shared);
        assert_eq!(address(shared.snapshot.as_ref().unwrap()), original);
    });
}

#[cfg(feature = "soak-probe")]
#[test]
#[ignore = "run alone with the process allocation counter"]
fn snapshot_cost() {
    fixture("snapshot", |watcher, control, _| {
        let mut shared = crate::surface::held(&watcher.popup);
        let mut measure = |n| {
            shared.snapshot = Some(payload(n));
            let calls = crate::probe::rust_heap().2;
            let copy = shared.snapshot.clone();
            let one = crate::probe::rust_heap().2 - calls;
            drop(copy);
            let mut times = [0; 21];
            let mut allocations = 0;
            for sample in &mut times {
                let before = crate::probe::rust_heap().2;
                let start = std::time::Instant::now();
                watcher.snapshot_now(control, &mut shared);
                *sample = start.elapsed().as_micros();
                allocations = crate::probe::rust_heap().2 - before;
                watcher.events.next(Duration::ZERO).unwrap();
            }
            times.sort();
            println!(
                "{n} rows: {allocations} allocations, one copy {one}, refresh p50/p95 {}/{} us",
                times[10], times[19]
            );
            (allocations, one)
        };
        let (base, _) = measure(0);
        let (calls, one) = measure(1000);
        assert!(calls <= base + one + 32);
    });
}
