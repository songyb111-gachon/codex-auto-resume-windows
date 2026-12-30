//! The ledger freshness tests cover time and bind order. The runtime's internal claim tests
//! cover absent and foreign loans and private bookkeeping. The arming tests cover scripted
//! port failures. Here real state writes meet the public runtime and guarded claim boundaries.

use car_adv::capabilities::{Code, Said, Spoke};
use car_adv::plug::AdvancedPlug;
use car_adv::runtime::{Options, Raise, claim::with_replaced_claim};
use car_adv_machine::raised::{CapabilityFault, Raised, RuntimeFault};
use car_adv_machine::vocabulary::{
    Actor, ArmingState, AutoResult, Measurement, OptionKey, Refusal,
};
use car_adv_policy::{
    measured::Table,
    registry,
    seam::{Edges, StateFault, StatePort, Unavailable},
    statement::Catalogs,
};
use car_adv_store::{
    ledger::Answer as Decision,
    state::{AdvancedState, Error},
};
use car_machine::json::{Map, Value, from_str};
use car_machine::lax::{DatabaseCause, Fault as Diagnostic, FaultContext};
use car_policy::plug::{Alternative, Answer, Guarded, Ledger, Point};
use rusqlite::Connection;
use std::cell::RefCell;
use std::error::Error as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

const NOW: f64 = 1_800_000_000.25;
const ID: &str = "parallel_dispatch";
struct Counter(Mutex<u64>);

#[test]
fn a_capability_keeps_its_own_name_cause_and_place() {
    for class in ["TypeError", "VendorFault", ""] {
        let original = Raised {
            class: class.to_owned(),
            cause: Some("Root".into()),
            at: Some("source:17".into()),
        };
        let typed = CapabilityFault::from(original.clone());
        assert_eq!(
            typed,
            CapabilityFault {
                diagnostic: FaultContext::from_external(class, ""),
                cause: Some("Root".into()),
                at: Some("source:17".into()),
            }
        );
        assert_eq!(Raised::from(typed), original);
    }
    let missing = Raised::missing();
    assert_eq!(
        Raised::from(CapabilityFault::from(missing.clone())),
        missing
    );
}

#[test]
fn a_caller_location_survives_the_conversion() {
    let place = line!() + 1;
    let typed = CapabilityFault::from(Raised::here("LocalFailure"));
    let at = format!("fault_table.rs:{place}");
    assert_eq!(
        typed,
        CapabilityFault {
            diagnostic: FaultContext::from_external("LocalFailure", ""),
            cause: None,
            at: Some(at.clone()),
        }
    );
    assert_eq!(
        Raised::from(typed).log_line("test"),
        format!("advanced test: a hook raised LocalFailure at {at}")
    );
}

#[test]
fn only_the_class_cause_and_nonempty_place_reach_the_log() {
    let error = CapabilityFault {
        diagnostic: FaultContext::from_external("External", "private"),
        cause: Some("Inner".into()),
        at: Some(String::new()),
    };
    assert_eq!(
        Raised::from(error).log_line("test"),
        "advanced test: a hook raised External (from Inner)"
    );
}

#[test]
fn the_extended_code_and_native_text_survive_the_port() {
    use rusqlite::ffi;
    let source = rusqlite::Error::SqliteFailure(
        ffi::Error::new(ffi::SQLITE_BUSY_SNAPSHOT),
        Some("snapshot detail".to_owned()),
    );
    let typed = StateFault::from(Error::Sqlite(source))
        .into_runtime()
        .unwrap();
    let expected = rusqlite::Error::SqliteFailure(
        ffi::Error::new(ffi::SQLITE_BUSY_SNAPSHOT),
        Some("snapshot detail".to_owned()),
    );
    assert_eq!(
        typed
            .diagnostic
            .source()
            .unwrap()
            .downcast_ref::<rusqlite::Error>(),
        Some(&expected)
    );
    assert_eq!(
        typed,
        RuntimeFault {
            class: "OperationalError",
            diagnostic: Diagnostic::database(DatabaseCause::BusyOrLocked, expected),
        }
    );
}

impl car_adv_store::state::seam::Tokens for Counter {
    fn hex(&self, count: usize) -> String {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *held += 1;
        format!("{:0>width$x}", *held, width = count * 2)
    }
}

/// Fixed answers keep the runtime inside the scratch home.
struct NoEdges;

impl Edges for NoEdges {
    fn default_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn default_live_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn table_for(&self, _engine: Option<&str>) -> Result<Table, Unavailable> {
        Ok(Table::new())
    }
    fn checked_for(
        &self,
        _engine: Option<&str>,
    ) -> Result<std::collections::BTreeMap<Measurement, AutoResult>, Unavailable> {
        Ok(Default::default())
    }
    fn sending_points(&self) -> Vec<Point> {
        Vec::new()
    }
    fn hook_follow(&self, _armed: bool) {}
    fn power_tasks_follow(&self, _armed: bool) {}
    fn account_forget(&self) {}
    fn usage_touched(&self, _key: OptionKey) -> Vec<i64> {
        Vec::new()
    }
    fn usage_order_problem(
        &self,
        _values: &std::collections::BTreeMap<String, std::collections::BTreeMap<OptionKey, i64>>,
        _windows: &[i64],
    ) -> (Option<String>, Option<String>) {
        (None, None)
    }
    fn usage_previews(&self, _now: f64) -> Vec<(i64, Option<String>)> {
        Vec::new()
    }
    fn wording_problem(&self, _words: &Value) -> Option<String> {
        None
    }
    fn wording_limit(&self) -> i64 {
        0
    }
    fn wording_placeholders(&self) -> Vec<String> {
        Vec::new()
    }
}

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
struct Two;
impl Code for Two {
    fn partition(&mut self, _: &Value) -> Spoke {
        Ok(Said::Value(2_i64.into()))
    }
}
fn fixture(name: &str) -> (Home, AdvancedPlug) {
    let dir = std::env::temp_dir().join(format!("fault-table-{}-{name}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let home = Home(dir);
    let os = || car_config::Os::here(false, Arc::new(car_control::host::Probe));
    let text = home.0.to_string_lossy();
    let paths = car_config::Paths::new(Some(&text), &text, &|_| None, os()).unwrap();
    let definition = registry::shipped(false).unwrap().get(ID).unwrap().clone();

    let registry = Arc::new(registry::Registry::new(vec![definition]).unwrap());
    let plug = AdvancedPlug::new(
        paths,
        Box::new(move || Options {
            registry: registry.clone(),
            clock: Arc::new(|| NOW),
            policy: Arc::new(|| Ok(car_adv_policy::policy::none())),
            view: Some(Arc::new(|| {
                Ok(from_str(
                    r#"{
                "status":"ok", "engine":{"found":true,"version":"0.170.0"},
                "capabilities":{"exact_thread_recovery":{
                    "state":"COMPATIBLE","reason":"local_checks_passed"
                }}
            }"#,
                )
                .unwrap())
            })),
            measured: Some(Arc::new(|| Ok(Table::new()))),
            live: None,
            catalogs: Catalogs::new(String::new(), Box::new(|| "en".to_owned())),
            edges: Box::new(NoEdges),
            maker: Arc::new(|_, _| Some(Box::new(Two))),
            tokens: Arc::new(Counter(Mutex::new(0))),
            log: None,
            auto_check: None,
        }),
        Box::new(os),
    );
    (home, plug)
}

fn arm(state: &AdvancedState, id: &str) -> Result<(bool, i64), StateFault> {
    StatePort::move_to(
        state,
        id,
        ArmingState::Armed,
        Actor::Dashboard,
        None,
        Some(&1_i64.into()),
        Some("0.170.0"),
        None,
        Some(0),
        NOW,
    )
}

#[test]
fn an_invalid_choice_stops_before_opening_or_checking_the_generation() {
    let (_home, plug) = fixture("choices");
    let state = plug.runtime().enter(|r| r.state.clone());
    let choose = |n: Value, generation: i64| {
        StatePort::set_option(
            &*state,
            ID,
            &"workers".into(),
            &n,
            &generation.into(),
            Actor::Dashboard,
            NOW,
        )
    };
    assert_eq!(arm(&state, "missing"), Err(StateFault::State));
    assert!(!state.exists());
    assert_eq!(
        choose(Value::Float(3.0), 99),
        Err(StateFault::Refused(Refusal::OptionInvalid))
    );
    assert!(!state.exists());
    assert_eq!(choose(3_i64.into(), 0), Ok(1));
    assert_eq!(choose(4_i64.into(), 0), Err(StateFault::Stale));
    assert_eq!(
        choose(Value::Null, 0),
        Err(StateFault::Refused(Refusal::OptionInvalid))
    );
    assert_eq!(
        StatePort::options(&*state, ID)
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        [(OptionKey::Workers, 3)]
    );
    assert_eq!(choose(4_i64.into(), 1), Ok(2));
}

struct Loan(Connection);
impl Ledger for Loan {
    fn lend(&mut self, with: &mut dyn FnMut(&dyn std::any::Any)) -> bool {
        with(&self.0);
        true
    }
}

#[derive(Clone, Copy, Debug)]
enum Fault {
    State,
    Stale,
    Refused,
    Steer,
    Type,
    Constraint,
    Missing,
    Bind,
}
impl Fault {
    fn fail(self, db: &Connection) -> Error {
        match self {
            Self::State => Error::state("unavailable"),
            Self::Stale => Error::stale(),
            Self::Refused => Error::refused("option_invalid"),
            Self::Steer => Error::steer_refused("expired"),
            Self::Type => Error::type_error("wrong value"),
            Self::Constraint => db
                .execute("INSERT INTO sample VALUES(1,NULL)", [])
                .unwrap_err()
                .into(),
            Self::Missing => db.execute("DELETE FROM missing", []).unwrap_err().into(),
            Self::Bind => db
                .execute("DELETE FROM sample WHERE id=?", [])
                .unwrap_err()
                .into(),
        }
    }
}

fn sample(db: &Connection) -> Vec<Vec<Value>> {
    car_store::value::tuples(db, "SELECT * FROM sample ORDER BY id", &[]).unwrap()
}

#[test]
fn the_same_fault_on_a_loan_and_inside_a_state_write() {
    use Fault::*;
    let (_home, plug) = fixture("classes");
    let shared = plug.runtime().clone();
    let guarded = Guarded::new(Box::new(plug));
    let row = from_str(r#"{"interruption_id":"a"}"#).unwrap();
    let mut loan = Loan(Connection::open_in_memory().unwrap());
    let setup =
        "CREATE TABLE sample(id INTEGER PRIMARY KEY, x); INSERT INTO sample VALUES(1,3.0),(2,NULL)";
    loan.0.execute_batch(setup).unwrap();
    let state = shared.enter(|r| r.state.clone());
    state.writing(|db| Ok(db.execute_batch(setup)?)).unwrap();
    let original = vec![
        vec![1_i64.into(), Value::Float(3.0)],
        vec![2_i64.into(), Value::Null],
    ];
    for (index, (fault, class, message, word, sqlite)) in [
        (State, "StateError", "unavailable", None, false),
        (Stale, "StaleGeneration", "stale generation", None, false),
        (Refused, "Refused", "refused", Some("option_invalid"), false),
        (Steer, "SteerRefused", "expired", Some("expired"), false),
        (Type, "TypeError", "wrong value", None, false),
        (
            Constraint,
            "IntegrityError",
            "UNIQUE constraint failed: sample.id",
            None,
            true,
        ),
        (
            Missing,
            "OperationalError",
            "no such table: missing",
            None,
            true,
        ),
        (
            Bind,
            "ProgrammingError",
            "Wrong number of parameters passed to query. Got 0, needed 1",
            None,
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let raw = fault.fail(&loan.0);
        assert_eq!(
            std::error::Error::source(&raw)
                .and_then(|e| e.downcast_ref::<rusqlite::Error>())
                .map(ToString::to_string),
            sqlite.then(|| message.to_owned()),
            "{fault:?}"
        );
        assert_eq!(
            (
                raw.class(),
                raw.message().as_str(),
                raw.word(),
                raw.is_sqlite()
            ),
            (class, message, word, sqlite),
            "{fault:?}"
        );
        let wrapped = state
            .writing::<()>(|db| {
                assert_eq!(sample(db), original);
                db.execute("UPDATE sample SET x=4", [])?;
                Err(fault.fail(db))
            })
            .unwrap_err();
        let expected = if sqlite {
            ("StateError", "advanced state transaction failed", None)
        } else {
            (class, message, word)
        };
        assert_eq!(
            (wrapped.class(), wrapped.message().as_str(), wrapped.word()),
            expected
        );
        assert_eq!(wrapped.is_state(), !matches!(fault, Type));
        let port = StateFault::from(fault.fail(&loan.0));
        let family = match fault {
            State | Steer => Some(StateFault::State),
            Stale => Some(StateFault::Stale),
            Refused => Some(StateFault::Refused(Refusal::OptionInvalid)),
            _ => None,
        };
        if let Some(expected) = family {
            assert_eq!(port, expected);
        } else {
            let typed = port.clone().into_runtime().unwrap();
            let expected = match fault {
                Type => RuntimeFault::from(Diagnostic::of(class, message)),
                _ => {
                    let Error::Sqlite(source) = fault.fail(&loan.0) else {
                        unreachable!()
                    };
                    let cause = if matches!(fault, Constraint) {
                        DatabaseCause::Constraint
                    } else {
                        DatabaseCause::Other
                    };
                    RuntimeFault {
                        class,
                        diagnostic: Diagnostic::database(cause, source),
                    }
                }
            };
            assert_eq!(typed, expected);
            assert_eq!(
                typed
                    .diagnostic
                    .source()
                    .map(|e| e.downcast_ref::<rusqlite::Error>().unwrap()),
                expected
                    .diagnostic
                    .source()
                    .map(|e| e.downcast_ref::<rusqlite::Error>().unwrap())
            );
            assert_eq!(StateFault::from(typed), port);
            let escaped = car_machine::caught::catch(|| port.raise()).unwrap_err();
            assert_eq!(
                car_machine::caught::raised(&*escaped),
                Some(&car_machine::caught::Raised {
                    class,
                    message: message.to_owned()
                })
            );
        }
        assert_eq!(state.read(|db| Ok(sample(db.unwrap()))).unwrap(), original);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = calls.clone();
        with_replaced_claim(
            Rc::new(move |db, record, at, acted, verified, unvouched| {
                seen.borrow_mut().push((
                    record.clone(),
                    at,
                    acted.clone(),
                    verified.clone(),
                    unvouched,
                ));
                Err(fault.fail(db))
            }),
            || {
                assert_eq!(
                    shared.enter(|r| r.claim(&mut loan, &row, NOW, &[])),
                    Err(Raise(class))
                );
                assert_eq!(
                    guarded.claim_ledger_checked(&mut loan, &row, NOW + 1.0, &[Point::Text]),
                    (Answer::Defer, true)
                );
            },
        );
        assert_eq!(guarded.failures(), index as u64 + 1);
        let call = |at| {
            (
                row.clone(),
                at,
                Value::Object(Map::new()),
                Value::Array(vec![]),
                false,
            )
        };
        assert_eq!(*calls.borrow(), [call(NOW), call(NOW + 1.0)]);
    }
}

#[test]
fn ownership_depends_on_key_presence() {
    let (_home, plug) = fixture("keys");
    let mut loan = Loan(Connection::open_in_memory().unwrap());
    for (name, json, expected, asked) in [
        ("no phase", r#"{"record_id":"a"}"#, Ok(None), true),
        (
            "null phase",
            r#"{"record_id":"a","phase":null}"#,
            Ok(Some(Alternative::Hold)),
            false,
        ),
        (
            "null identity",
            r#"{"record_id":"a","phase":null,"interruption_id":null}"#,
            Ok(None),
            true,
        ),
        ("no record key", r#"{"phase":0}"#, Ok(None), true),
    ] {
        let row = from_str(json).unwrap();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = calls.clone();
        let answer = with_replaced_claim(
            Rc::new(move |_, record, _, _, _, _| {
                seen.borrow_mut().push(record.clone());
                Ok(Decision::Defer)
            }),
            || plug.runtime().enter(|r| r.claim(&mut loan, &row, NOW, &[])),
        );
        assert_eq!(answer, expected, "{name}");
        assert_eq!(
            *calls.borrow(),
            if asked { vec![row] } else { vec![] },
            "{name}"
        );
    }
}
fn journal(state: &AdvancedState) -> Vec<Vec<Value>> {
    state
        .read(|db| {
            Ok(car_store::value::tuples(
                db.unwrap(),
                "SELECT * FROM journal ORDER BY event_id",
                &[],
            )?)
        })
        .unwrap()
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Defer,
    Hold,
    ReturnError,
    Panic,
}

#[test]
fn only_the_paid_record_can_report_a_move() {
    use Action::*;
    let held = (Answer::Is(Alternative::Hold), false);
    let passed = (Answer::Defer, false);
    for (action, first, failures, notes) in [
        (Defer, passed.clone(), 0, true),
        (Hold, held.clone(), 0, false),
        (ReturnError, held.clone(), 0, false),
        (Panic, (Answer::Defer, true), 1, false),
    ] {
        let (_home, plug) = fixture(&format!("{action:?}"));
        let shared = plug.runtime().clone();
        let state = shared.enter(|r| r.state.clone());
        assert_eq!(arm(&state, ID), Ok((true, 1)));
        let guarded = Guarded::new(Box::new(plug));
        let a = from_str(r#"{"interruption_id":"a","thread_id":"one"}"#).unwrap();
        let b = from_str(r#"{"interruption_id":"b","thread_id":"two"}"#).unwrap();
        assert_eq!(guarded.partition(&[b.clone(), a.clone()]), 2, "{action:?}");
        let entry = |key: &str| {
            (
                key.to_owned(),
                vec![("concurrency".to_owned(), ID.to_owned(), None)],
            )
        };
        assert_eq!(
            shared.enter(|r| r.acted_entries()),
            [entry("sa"), entry("sb")]
        );
        let before = vec![vec![
            1_i64.into(),
            Value::Float(NOW),
            ID.into(),
            "armed".into(),
            Value::Null,
            "dashboard".into(),
            Value::Null,
            Value::Null,
        ]];
        assert_eq!(journal(&state), before);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = calls.clone();
        let owner = state.clone();
        let mut loan = Loan(Connection::open_in_memory().unwrap());
        with_replaced_claim(
            Rc::new(move |_, row, at, acted, verified, unvouched| {
                let initial = seen.borrow().is_empty();
                let outcome = if initial { action } else { Defer };
                owner.writing(|db| {
                    if matches!(outcome, ReturnError | Panic) {
                        db.execute("UPDATE journal SET reason='temporary'", [])?;
                        db.execute("INSERT INTO journal(at,code) VALUES(1,'temporary')", [])?;
                    }
                    seen.borrow_mut().push((
                        row.clone(),
                        at,
                        acted.clone(),
                        verified.clone(),
                        unvouched,
                    ));
                    match outcome {
                        Defer => Ok(Decision::Defer),
                        Hold => Ok(Decision::Hold),
                        ReturnError => Err(Error::type_error("claim")),
                        Panic => panic!("inside the write"),
                    }
                })
            }),
            || {
                let mut claim = |row, at| {
                    guarded.claim_ledger_checked(&mut loan, row, at, &[Point::Concurrency])
                };
                let call = |row: Value, at| {
                    (
                        row,
                        at,
                        from_str(r#"{"parallel_dispatch":[]}"#).unwrap(),
                        Value::Array(vec![]),
                        false,
                    )
                };
                assert_eq!(claim(&a, NOW), first, "{action:?}");
                assert_eq!(guarded.failures(), failures);
                assert_eq!(shared.enter(|r| r.acted_entries()), [entry("sb")]);
                assert_eq!(journal(&state), before);
                assert_eq!(claim(&a, NOW + 1.0), held);
                assert_eq!(*calls.borrow(), [call(a.clone(), NOW)]);
                assert_eq!(claim(&b, NOW + 2.0), passed);
                assert_eq!(
                    *calls.borrow(),
                    [call(a.clone(), NOW), call(b.clone(), NOW + 2.0)]
                );
                assert!(shared.enter(|r| r.acted_entries()).is_empty());
                assert_eq!(guarded.failures(), failures);
                assert_eq!(journal(&state), before);
            },
        );
        let mut expected = before;
        for (row, noted) in [(&a, notes), (&a, false), (&b, true), (&b, false)] {
            assert_eq!(shared.enter(|r| r.moved(row, "submitting")), Ok(()));
            if noted {
                expected.push(vec![
                    Value::from(expected.len() as i64 + 1),
                    Value::Float(NOW),
                    ID.into(),
                    "acted".into(),
                    Value::Null,
                    Value::Null,
                    "concurrency".into(),
                    "concurrency".into(),
                ]);
            }
            assert_eq!(journal(&state), expected, "{action:?}");
        }
    }
}

#[test]
fn a_committed_cloud_claim_is_settled_before_outgoing_inventory() {
    use car_adv_policy::cloud::{ID, Scope};
    use car_adv_store::state::cloud::{Admission, Occurrence, Stage};
    use car_watcher::handover::{Reader, prepare};

    let (home, plug) = fixture("handover");
    let paths = plug.paths.clone();
    let scope = Scope::new("viewer", "workspace").unwrap();
    let item = Occurrence {
        scope: &scope,
        thread: "11111111-1111-4111-8111-111111111111",
        turn: "cut",
        failed_at: 30,
        blocked_at: 20,
        reset_at: Some(50),
    };
    let state = AdvancedState::new(
        paths.clone(),
        Arc::new(registry::Registry::new(vec![car_adv_policy::cloud::definition()]).unwrap()),
        Box::new(|| NOW),
        Arc::new(Counter(Mutex::new(0))),
    );
    state.writing(|db| {
        db.execute("INSERT INTO arming(capability,state,since,actor,statement_revision) VALUES (?,'armed',1,'dashboard',1)",[ID])?;
        Ok(())
    }).unwrap();
    assert_eq!(
        state.observe_cloud(&item, 35).unwrap(),
        Admission::Added(item.id().unwrap())
    );
    state
        .writing(|db| {
            db.execute(
                "UPDATE records SET state='in_flight',claims=1,claimed_at=70 WHERE capability=?",
                [ID],
            )?;
            db.execute(
                "UPDATE sqliteCloud_recoveries SET stage='claimed',claimed_at=70",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    state.close();
    let root = home.0.to_str().unwrap();
    let plug = Arc::new(Guarded::new(Box::new(plug)));
    let check = || {
        prepare(
            paths.clone(),
            root,
            root,
            None,
            plug.clone(),
            Arc::new(car_control::host::SystemHost::new(root)),
            Reader::Older,
        )
    };
    assert!(check());
    let rows = state.cloud_rows(&scope).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, Stage::SubmissionUnknown);
    assert!(check());
    assert_eq!(state.cloud_rows(&scope).unwrap(), rows);
}
