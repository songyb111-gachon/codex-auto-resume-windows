use super::*;
use crate::capabilities::Said;
use crate::runtime::Runtime;
use car_adv_machine::raised::{RuntimeFault, RuntimeResult};
use car_machine::lax::Fault;
use rusqlite::Connection;

fn off(r: &Runtime) -> States {
    States(
        r.registry
            .iter()
            .map(|d| (d.id.clone(), ArmingState::Off))
            .collect(),
    )
}

fn gate(r: &Runtime, held: bool) {
    let record = car_machine::json::from_str(r#"{"category":"terminal_auth","interruption_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).unwrap();
    let answer = r
        .ask(Point::Gates, &[&"known_failure".into(), &record])
        .unwrap();
    if held {
        assert!(matches!(
            answer,
            Said::Word(car_policy::plug::Alternative::Hold)
        ));
    } else {
        assert!(matches!(answer, Said::Defer));
    }
}

type Snapshot = (
    States,
    Vec<(String, Option<f64>)>,
    bool,
    Option<f64>,
    BTreeMap<String, f64>,
    Option<f64>,
    Vec<(String, String)>,
);
fn snapshot(r: &Runtime) -> Snapshot {
    (
        r.states.borrow().clone(),
        r.since.borrow().clone(),
        r.unreadable.get(),
        r.at.get(),
        r.down_at.borrow().clone(),
        r.refused_tripped.get(),
        r.arming().why(),
    )
}

#[test]
fn missing_unreadable_locked_partial_and_newer_files_keep_the_same_gate() {
    for case in ["missing", "unreadable", "locked", "partial", "newer"] {
        let home = Home::new(case);
        home.plain().runtime().enter(|r| {
            let path = &r.state.path;
            let mut lock = None;
            if case != "missing" {
                r.state
                    .writing(|db| Ok(db.busy_timeout(Duration::ZERO)?))
                    .unwrap();
                if case == "locked" {
                    let db = Connection::open(path).unwrap();
                    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
                    lock = Some(db);
                } else {
                    r.state.close();
                    match case {
                        "unreadable" => std::fs::write(path, [0xff; 512]).unwrap(),
                        "partial" => std::fs::OpenOptions::new()
                            .write(true)
                            .open(path)
                            .unwrap()
                            .set_len(100)
                            .unwrap(),
                        "newer" => Connection::open(path)
                            .unwrap()
                            .execute_batch("PRAGMA user_version=9999; PRAGMA application_id=0")
                            .unwrap(),
                        _ => unreachable!(),
                    }
                }
            }
            let failed = case != "missing";
            let expected = (
                off(r),
                vec![],
                failed,
                Some(NOW),
                BTreeMap::new(),
                None,
                vec![],
            );
            assert_eq!(r.states(true, &[]), off(r), "{case}");
            assert_eq!(snapshot(r), expected, "{case}");
            gate(r, failed);
            assert_eq!(r.try_states(true, &[]), Ok(off(r)));
            assert_eq!(snapshot(r), expected, "{case}");
            gate(r, failed);
            if !failed {
                r.faults.set("admission", true);
                gate(r, true);
                r.faults.set("admission", false);
                gate(r, false);
            }
            assert_eq!(path.exists(), failed);
            drop(lock);
        });
    }
}

fn scripted<T>(target: &str, column: usize, f: impl FnOnce(&Arming<'_>) -> T) -> T {
    let script = Script {
        target: if column == 0 { "" } else { target },
        column,
        calls: Default::default(),
    };
    over(&script, f)
}

fn over<T>(port: &dyn StatePort, f: impl FnOnce(&Arming<'_>) -> T) -> T {
    let registry = registry::shipped(false).unwrap();
    let memo = Memo::default();
    let catalogs = catalogs();
    let arming = Arming::over(
        port,
        &NoEdges,
        &registry,
        &catalogs,
        Lent {
            view: None,
            policy: &|| Ok(crate::policy::none()),
            measured: None,
            clock: &|| NOW,
            live: None,
        },
        &memo,
    );
    f(&arming)
}

fn raw(method: &str) -> RuntimeFault {
    Fault::of("TypeError", method).into()
}

#[test]
fn a_raw_read_is_neither_an_empty_answer_nor_a_completed_pass() {
    for (method, column) in [("note_kept", 6), ("arming", 4), ("follow", 7)] {
        scripted(method, column, |a| {
            let answer: RuntimeResult<States> = a.try_current(None, None);
            assert_eq!(answer, Err(raw(method)));
        });
    }
}

#[test]
fn a_forwarded_raw_failure_still_returns_the_original_diagnostic() {
    let script = Script {
        target: "arming",
        column: 5,
        calls: Default::default(),
    };
    let port = Faulted {
        inner: &script,
        faults: Arc::new(Faults::default()),
    };
    over(&port, |a| {
        assert_eq!(
            a.try_read(None, None, &[]),
            Err(Fault::of("OperationalError", "arming").into())
        );
        let old = caught::catch(|| a.read(None, None, &[])).unwrap_err();
        assert_eq!(
            caught::raised(&*old),
            Some(&caught::Raised {
                class: "OperationalError",
                message: "arming".into()
            })
        );
    });
}

#[test]
fn try_states_preserves_cache_at_zero_five_and_backwards_and_on_other() {
    let home = Home::new("refresh");
    home.plain().runtime().enter(|r| {
        let empty = off(r);
        let armed = States(vec![(ID.into(), ArmingState::Armed)]);
        for (age, refresh) in [(0., false), (4.75, false), (5., true), (-0.25, true)] {
            r.at.set(Some(NOW - age));
            *r.states.borrow_mut() = armed.clone();
            let before = snapshot(r);
            let expected = if refresh {
                (
                    empty.clone(),
                    vec![],
                    false,
                    Some(NOW),
                    BTreeMap::new(),
                    None,
                    vec![],
                )
            } else {
                before
            };
            assert_eq!(r.try_states(false, &[]), Ok(expected.0.clone()), "{age}");
            assert_eq!(snapshot(r), expected, "{age}");
        }
    });
}

#[test]
fn a_stored_row_and_an_unreadable_refresh_match_the_original_pass() {
    let home = Home::new("stored-row");
    home.plain().runtime().enter(|r| {
        scripted("", 0, |a| {
            let original = a.read(None, None, &[]);
            let expected = original.states.clone();
            let since = vec![(ID.to_owned(), Some(NOW - 1.))];
            assert_eq!(original.since, since);
            assert_eq!(expected.state_of(ID), ArmingState::Off);
            assert_eq!(a.try_read(None, None, &[]), Ok(original));
            assert_eq!(r.try_states_with(true, &[], a), Ok(expected.clone()));
            let down = BTreeMap::from([(ID.to_owned(), NOW)]);
            assert_eq!(
                snapshot(r),
                (
                    expected,
                    since,
                    false,
                    Some(NOW),
                    down.clone(),
                    None,
                    vec![]
                )
            );
            r.faults.set("arming", true);
            assert_eq!(r.try_states(true, &[]), Ok(off(r)));
            assert_eq!(
                snapshot(r),
                (off(r), vec![], true, Some(NOW), down, None, vec![])
            );
            gate(r, true);
            r.faults.set("arming", false);
            assert_eq!(r.try_states(true, &[]), Ok(off(r)));
            gate(r, false);
        });
    });
}

#[test]
fn a_failed_refresh_leaves_all_previous_entries_for_the_next_call() {
    let home = Home::new("partial-pass");
    home.plain().runtime().enter(|r| {
        let empty = off(r);
        *r.states.borrow_mut() = States(vec![(ID.into(), ArmingState::Armed)]);
        *r.since.borrow_mut() = vec![(ID.into(), Some(NOW - 9.))];
        r.down_at.borrow_mut().insert(ID.into(), NOW - 20.);
        r.at.set(Some(NOW - 6.));
        r.refused_tripped.set(Some(NOW - 8.));
        r.unreadable.set(true);
        let before = snapshot(r);
        for (method, column) in [("arming", 4), ("note_kept", 6), ("follow", 7)] {
            scripted(method, column, |a| {
                assert_eq!(r.try_states_with(false, &[], a), Err(raw(method)));
                assert_eq!(snapshot(r), before);
            });
        }
        assert_eq!(r.try_states(false, &[]), Ok(empty));
        assert_eq!(
            snapshot(r),
            (off(r), vec![], false, Some(NOW), before.4, before.5, vec![])
        );
    });
}

#[test]
fn both_writes_keep_the_whole_answer_or_return_the_original_error() {
    for method in ["set_keep_on", "set_option"] {
        for (column, refusal) in [
            (0, ""),
            (1, "state_unavailable"),
            (2, "stale_generation"),
            (3, "invalid_request"),
            (4, ""),
        ] {
            scripted(method, column, |a| {
                let request = KeepRequest {
                    capability: ID.into(),
                    keep_on: false.into(),
                    send_again: false.into(),
                    generation: 1_i64.into(),
                    confirmed: Value::Array(vec![]),
                    actor: "dashboard".into(),
                };
                let keep = method == "set_keep_on";
                let answer = if keep {
                    a.try_set_keep_on(&request)
                } else {
                    a.try_set_option(
                        &request.capability,
                        &"choice".into(),
                        &Value::Null,
                        &request.generation,
                        &request.actor,
                    )
                };
                let old = caught::catch(|| {
                    if keep {
                        a.set_keep_on(&request)
                    } else {
                        a.set_option(
                            &request.capability,
                            &"choice".into(),
                            &Value::Null,
                            &request.generation,
                            &request.actor,
                        )
                    }
                });
                if column == 4 {
                    assert_eq!(answer, Err(raw(method)));
                    assert_eq!(
                        caught::raised(&*old.unwrap_err()),
                        Some(&caught::Raised {
                            class: "TypeError",
                            message: method.into()
                        })
                    );
                } else {
                    let expected = match (column, keep) {
                        (0, true) => r#"{"done":true,"refusal":null,"generation":0}"#.to_owned(),
                        (0, false) => r#"{"generation":0,"done":true,"refusal":null}"#.to_owned(),
                        _ => format!(r#"{{"done":false,"refusal":"{refusal}","generation":1}}"#),
                    };
                    let expected = car_machine::json::from_str(&expected).unwrap();
                    assert_eq!(old.unwrap(), expected);
                    assert_eq!(answer, Ok(expected));
                }
            });
        }
    }
}
