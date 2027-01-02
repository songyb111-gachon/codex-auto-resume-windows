use super::*;
use std::sync::atomic::AtomicUsize;

pub(super) fn consumes(shared: &Arc<world::Shared>) -> usize {
    let log = shared.take_log();
    car_machine::json::to_string(&log, &car_machine::json::Options::new())
        .unwrap()
        .matches("\"session.submit\"")
        .count()
}

#[test]
fn detailed_answer_controls_one_attempt() {
    let full = reply(100, RESET5, 2, false);
    for (case, detail) in [
        ("full", full.clone()),
        ("lower", reply(99, RESET5, 2, false)),
        ("empty", reply(100, RESET5, 0, false)),
        ("missing", full.replace("300,", "10080,")),
        ("unknown", r#"{"reply":{}}"#.to_owned()),
        ("past", reply(100, NOW as i64 - 3600, 2, false)),
    ] {
        let home = home(case);
        home.rule(0, false);
        let shared = world(&[full.clone(), detail, RESET.to_owned()]);
        let mut code = code(&home, &shared, None);
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let bound = home.bound();
        code.bind_to(usage::Bound::new(Arc::new(move |act| {
            count.fetch_add(1, Ordering::Relaxed);
            bound.with(act).is_some()
        })));
        let answer = look(&code, &shared);
        let output = Value::Array(vec![
            answer,
            shared.take_log(),
            Value::Array(home.spends()),
            Value::Array(home.reasons().into_iter().map(Value::from).collect()),
            Value::from(calls.load(Ordering::Relaxed) as i64),
        ]);
        let trace = car_machine::json::to_string(
            &output,
            &car_machine::json::Options::new().separators(",", ":"),
        )
        .unwrap();
        let expected = match case {
            "full" | "past" => {
                r#"[null,[["session.open","reset_credit"],["session.enter"],["session.call","account/rateLimits/read",{}],["session.call","account/rateLimits/read",{}],["session.submit","account/rateLimitResetCredit/consume",{"idempotencyKey":"00000000-0000-4000-8000-000000000001"}],["session.receive","account/rateLimitResetCredit/consume",1],["session.exit"]],[{"spend_id":1,"rule_id":1,"bucket":"codex","minutes":300,"occasion":1,"attempt_id":"00000000-0000-4000-8000-000000000001","created_at":1764000000.0,"tries":1,"outcome":"reset","finished_at":1764000000.0}],["spent"],35]"#
            }
            "lower" | "missing" => {
                r#"[null,[["session.open","reset_credit"],["session.enter"],["session.call","account/rateLimits/read",{}],["session.call","account/rateLimits/read",{}],["session.exit"]],[],["lapsed"],20]"#
            }
            "empty" => {
                r#"[null,[["session.open","reset_credit"],["session.enter"],["session.call","account/rateLimits/read",{}],["session.call","account/rateLimits/read",{}],["session.exit"]],[],["no_credit"],20]"#
            }
            "unknown" => {
                r#"[null,[["session.open","reset_credit"],["session.enter"],["session.call","account/rateLimits/read",{}],["session.call","account/rateLimits/read",{}],["session.exit"]],[],["count_unknown"],17]"#
            }
            _ => unreachable!(),
        };
        assert_eq!(trace, expected, "{case}");
    }
}

#[path = "homes.rs"]
mod homes;
