//! Core takes eight records a look: more than that take turns, whatever keeps the first of them from going.
use super::saved_home::{On, drive};
use super::*;
#[path = "rotation.rs"]
mod rotation;
use car_adv_codex::codex::inuse;
use car_policy::plug::hands::RECORDS_LIMIT;

#[test]
fn a_ninth_conversation_has_its_turn_though_eight_before_it_cannot_go() {
    scratch("turns", &["prompt_queue"], |runtime| {
        drive(runtime, "First");
        for each in 1..=RECORDS_LIMIT + 1 {
            done(&ask(
                runtime,
                "advanced-prompt-add",
                fields([
                    (
                        "thread_id",
                        text(&format!("{}{each}", &THREAD[..THREAD.len() - 1])),
                    ),
                    ("words", text(&each.to_string())),
                    ("trigger", text("after_turn")),
                    ("generation", generation(runtime)),
                ]),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..=RECORDS_LIMIT {
            let Ok(rows) = runtime.records(&On) else {
                panic!("a look raised")
            };
            for record in rows.iter().take(RECORDS_LIMIT) {
                seen.insert(format!("{:?}", field(record, "words")));
            }
        }
        assert_eq!(seen.len(), RECORDS_LIMIT + 1, "{seen:?}");
        inuse::forget(&runtime.paths.home);
    });
}
