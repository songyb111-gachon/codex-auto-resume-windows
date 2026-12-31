//! The checked claim distinguishes a bad answer from a broken call.
use car_machine::json::{Map, Value};
use car_policy::plug::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct Loan(usize);
impl Ledger for Loan {
    fn execute(
        &mut self,
        statement: &str,
        parameters: &[Value],
    ) -> Result<Vec<Vec<Value>>, ReadFailed> {
        self.0 += 1;
        assert_eq!(statement, "SELECT ?");
        assert_eq!(parameters, [Value::Null]);
        Err(ReadFailed("DatabaseError"))
    }
}

struct Caller(Arc<AtomicUsize>);
impl Plug for Caller {
    fn claim_ledger(
        &self,
        db: &mut dyn Ledger,
        row: &Value,
        now: f64,
        carried: &[Point],
    ) -> Hook<Alternative> {
        let step = self.0.fetch_add(1, Ordering::Relaxed);
        assert_eq!(carried, [Point::Text, Point::Gates, Point::Text]);
        assert_eq!(row == &Value::Null, step == 4);
        assert_eq!(now.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(
            db.execute("SELECT ?", &[Value::Null]),
            Err(ReadFailed("DatabaseError"))
        );
        match step {
            0 => Ok(Answer::Is(Alternative::Admit)),
            1 | 4 => Ok(Answer::Is(Alternative::Hold)),
            2 => Err(HookFailed),
            _ => Ok(Answer::Defer),
        }
    }
}

#[test]
fn invalid_is_defer_and_only_a_failure_marks_the_call_broken() {
    let calls = Arc::new(AtomicUsize::new(0));
    let guarded = Guarded::new(Box::new(Caller(calls.clone())));
    let row = Value::Object(Map::new());
    let mut loan = Loan::default();
    let hold = Answer::Is(Alternative::Hold);
    for (row, expected) in [
        (&row, (Answer::Defer, false)),
        (&row, (hold.clone(), false)),
        (&row, (Answer::Defer, true)),
        (&row, (Answer::Defer, false)),
        (&Value::Null, (hold, false)),
    ] {
        assert_eq!(
            guarded.claim_ledger_checked(
                &mut loan,
                row,
                -0.0,
                &[Point::Text, Point::Gates, Point::Text]
            ),
            expected
        );
    }
    assert_eq!(guarded.failures(), 1);
    assert_eq!(calls.load(Ordering::Relaxed), 5);
    assert_eq!(loan.0, 5);
}

struct Typed;
impl Plug for Typed {
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        assert!(q.record.owns_claim());
        assert_eq!(q.carried, [Point::Records]);
        let error = q
            .connection
            .execute_fault("SELECT ?", &[Value::Null])
            .unwrap_err();
        assert_eq!(error.kind(), Some(car_machine::lax::FaultKind::Database));
        Ok(Answer::Is(ClaimDecision::Hold))
    }
}

#[test]
fn old_and_new_checked_calls_reach_one_typed_provider() {
    use car_machine::domain::record::RecordRef;
    let row = Value::Object(Map::from([
        ("record_id".into(), Value::Null),
        ("phase".into(), Value::Null),
    ]));
    let mut loan = Loan::default();
    let guarded = Guarded::new(Box::new(Typed));
    let carried = [Point::Records];
    assert_eq!(
        guarded.claim_ledger(&mut loan, &row, 1.0, &carried),
        Answer::Is(Alternative::Hold)
    );
    let q = ClaimQuestion::new(
        &mut loan,
        RecordRef::from_value(&row).unwrap(),
        1.0,
        &carried,
    );
    assert_eq!(
        guarded.claim_question_checked(q),
        (Answer::Is(ClaimDecision::Hold), false)
    );
    assert_eq!(loan.0, 2);
    assert_eq!(guarded.failures(), 0);
}
