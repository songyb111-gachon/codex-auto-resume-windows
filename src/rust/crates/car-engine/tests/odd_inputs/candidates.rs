use super::byvalue::{ByValue, Loose, Values};
use super::world::{Script, object};
use car_machine::json::Value;
use car_policy::plug::*;
use std::sync::{Arc, Mutex};

struct Empty;
impl View for Empty {}
struct Legacy(Value, Arc<Mutex<Vec<usize>>>);
impl Values for Legacy {
    fn records(&self, _: &dyn View) -> Hook<Vec<Value>> {
        Ok(Answer::Is(vec![self.0.clone()]))
    }
    fn partition(&self, records: &[Value]) -> Hook<Value> {
        self.1.lock().unwrap().push(records.len());
        Ok(Answer::Is(self.0.clone()))
    }
}

#[test]
fn workers_require_an_integer_and_are_asked_before_engine_suppression() {
    for (answer, workers) in [
        (Value::Null, 1),
        (true.into(), 1),
        (Value::Float(2.0), 1),
        (1.into(), 1),
        (2.into(), 2),
        (8.into(), 8),
        (9.into(), 1),
    ] {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let plug = Guarded::new(Box::new(Loose(Legacy(answer, seen.clone()))));
        assert_eq!(plug.partition(&[object(vec![])]), workers);
        assert_eq!(plug.failures(), 0);
        assert_eq!(*seen.lock().unwrap(), [1]);
    }
    let store = Script::default();
    store.set(
        "settings",
        Ok(object(vec![
            ("enabled", true.into()),
            ("armed_at", Value::Float(super::world::NOW)),
        ])),
    );
    let mut engine = store.engine();
    let seen = Arc::new(Mutex::new(Vec::new()));
    engine.plug = Arc::new(Guarded::new(Box::new(Loose(Legacy(
        8.into(),
        seen.clone(),
    )))));
    assert!(!engine.open_store);
    engine.tick().unwrap();
    assert_eq!(*seen.lock().unwrap(), [0], "{:?}", store.said);
}

fn overflow() -> Value {
    let id = "a".repeat(64);
    let marker = car_machine::domain::ids::short_marker(&id);
    object(vec![
        ("record_id", id.as_str().into()),
        ("marker", marker.as_str().into()),
        ("state", "in_flight".into()),
        ("words", Value::Null),
        (
            "sent_at",
            car_machine::json::from_str(&"9".repeat(400)).unwrap(),
        ),
        ("thread_id", "01234567-89ab-cdef-0123-456789abcdef".into()),
    ])
}

#[test]
fn candidate_validation_errors_are_outside_hook_failure_accounting() {
    let plug = Guarded::new(Box::new(Loose(Legacy(overflow(), Arc::default()))));
    assert_eq!(plug.records(&Empty), Err("OverflowError"));
    assert_eq!(plug.failures(), 0);
}

struct Typed;
impl Plug for Typed {
    fn record_candidates(&self, _: RecordQuery<'_>) -> Hook<RecordCandidates> {
        Ok(Answer::Is(RecordCandidates::new(vec![overflow()])))
    }
    fn partition_question(&self, q: PartitionQuestion<'_>) -> Hook<WorkerCount> {
        assert_eq!(q.records.len(), 1);
        Ok(Answer::Is(WorkerCount::new(8).unwrap()))
    }
}
#[test]
fn checked_workers_and_candidates_reach_the_engine_entry_points() {
    let plug = Guarded::new(Box::new(Typed));
    assert_eq!(plug.partition(&[object(vec![])]), 8);
    assert_eq!(plug.records(&Empty), Err("OverflowError"));
    assert_eq!(plug.failures(), 0);
}
