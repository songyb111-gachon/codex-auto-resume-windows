use super::saved_home::{On, drive};
use super::*;
use car_adv_codex::codex::inuse;
use car_adv_store::state::origin::Origin;
use car_machine::domain::record::RecordRef;
use car_policy::plug::{Answer, ClaimDecision, ClaimQuestion, Ledger};

struct Core(rusqlite::Connection);
impl Ledger for Core {
    fn lend(&mut self, with: &mut dyn FnMut(&dyn std::any::Any)) -> bool {
        with(&self.0);
        true
    }
}

fn held(runtime: &Runtime, previous: i64) -> bool {
    let mut db = Core(rusqlite::Connection::open_in_memory().unwrap());
    db.0.execute_batch(
        "CREATE TABLE interruptions(thread_id,attempt_count,submitted_at,last_claim_at)",
    )
    .unwrap();
    if previous > 0 {
        db.0.execute(
            "INSERT INTO interruptions VALUES (?1,?2,NULL,?3)",
            rusqlite::params![THREAD, previous, runtime.now() - 3600.],
        )
        .unwrap();
    }
    let row = Value::Object(fields([
        ("thread_id", text(THREAD)),
        ("interruption_id", text(&"e".repeat(64))),
    ]));
    let q = ClaimQuestion::new(
        &mut db,
        RecordRef::from_value(&row).unwrap(),
        runtime.now(),
        &[],
    );
    matches!(
        runtime.claim_question(q).unwrap(),
        Answer::Is(ClaimDecision::Hold)
    )
}

#[test]
fn only_the_launching_home_waits_for_its_answer() {
    scratch(
        "answer-pace",
        &["usage_meter", "usage_wrap_up", "codex_chat"],
        |runtime| {
            let at = 1_800_000_000.;
            AT.set(Some(at));
            drive(runtime, "First");
            let (_, home) = inuse::told(Some(&runtime.paths.home)).unwrap();
            let turn = "22222222-2222-4222-8222-222222222222";
            let key = text(&"a".repeat(64));
            let state = &runtime.state;
            state
                .set_mark("usage_wrap_up", "wrap_after_reset", Some(1))
                .unwrap();
            assert!(
                state
                    .add_continuation(
                        &key,
                        &text("usage_wrap_up"),
                        &text("after_reset"),
                        &text(THREAD),
                        &text("Continue."),
                        Origin {
                            ordinal: &42.into(),
                            home,
                            turn: turn.into()
                        },
                        &300.into(),
                        &Value::Null
                    )
                    .unwrap()
            );
            let mut row = core_takes(runtime, &On)
                .unwrap()
                .remove(0)
                .into_object()
                .unwrap();
            row.insert("turn_id".into(), text(turn));
            core_asks(runtime, &row, &["claim", "launch"]);
            assert!(held(runtime, 0));
            drive(runtime, "Second");
            assert!(core_takes(runtime, &On).unwrap().is_empty());
            assert!(!held(runtime, 0), "no spacing or in-flight block");
            AT.set(Some(at + 3600.));
            assert!(!held(runtime, 4), "no charge to the second conversation");
            AT.set(Some(at + 180000.));
            assert!(!held(runtime, 0));
            super::own_home::chat(runtime, "new work");
            let rows = core_takes(runtime, &On).unwrap();
            assert_eq!(rows.len(), 1);
            let other = rows[0].clone().into_object().unwrap();
            core_asks(runtime, &other, &["claim"]);
            drive(runtime, "First");
            let watched = core_takes(runtime, &On).unwrap();
            assert!(watched.iter().any(|r| field(r,"record_id")==key && field(r,"state")==text("in_flight")));
            state
                .continuation_moved(&key, &"unproven".into(), &Value::Null, &Value::Null)
                .unwrap()
                .unwrap();
            assert!(
                core_takes(runtime, &On)
                    .unwrap()
                    .iter()
                    .all(|r| field(r, "record_id") != key)
            );
            inuse::forget(&runtime.paths.home);
        },
    );
}
