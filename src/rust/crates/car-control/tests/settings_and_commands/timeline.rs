use super::*;
use crate::answers::record;

#[test]
fn a_postponement_and_a_hold_keep_the_reason_before_them() {
    let made = twin_common::made("timeline-reason");
    record(&made, 1, &[]);
    // What a continuation whose program never started leaves.
    let failed = "queue_process_not_started";
    let database = crate::answers::open(&made);
    database
        .execute_batch(&format!(
            "UPDATE interruptions SET state='waiting_retry', last_error='{failed}';
             INSERT INTO events (at, interruption_id, chain_origin_id, code, from_state, to_state, reason, actor)
             SELECT 1789999990.0, interruption_id, chain_origin_id, 'release_claim', 'submitting', 'waiting_retry',
                    '{failed}', 'engine' FROM interruptions"
        ))
        .unwrap();
    drop(database);
    let store = car_store::Store::open(
        std::path::Path::new(&made.control.paths.state_dir),
        made.control.host.links(),
    )
    .unwrap();
    let mut asked = row(1);
    asked.insert_str(asked.len() - 1, ",\"minutes\":30");
    done(&made, "postpone", &asked);
    done(&made, "unpostpone", &row(1));
    store
        .hold_waiting(
            &[crate::answers::key(1)],
            "notify_only",
            crate::answers::NOW,
            "gui",
        )
        .unwrap();
    done(&made, "release-hold", &row(1));

    let line = done(&made, "timeline", &row(1));
    let Some(Value::Array(events)) = line.get("events") else {
        panic!("{line:?}")
    };
    let told: Vec<(String, String)> = events
        .iter()
        .map(|each| each.clone().into_object().unwrap())
        .map(|each| (word(&each, "code"), word(&each, "to_code")))
        .collect();
    let pending = made.control.list_pending(false, None).unwrap();
    let pending = word(&pending[0].clone().into_object().unwrap(), "code");
    assert_eq!(pending, "failed_retryable");
    for code in [
        "release_claim",
        "postponed",
        "unpostponed",
        "held",
        "hold_released",
    ] {
        let found = told.iter().find(|(each, _)| each == code);
        assert_eq!(found.map(|(_, to)| to), Some(&pending), "{code}: {told:?}");
    }
}
