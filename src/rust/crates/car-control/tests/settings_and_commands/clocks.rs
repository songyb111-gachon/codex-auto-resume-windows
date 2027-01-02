use super::*;
use crate::answers::{NOW, record};

const HOUR: f64 = 3600.0;

/// Both clocks go on; the PC's is put `moved` further, or back.
fn pass(made: &Made, seconds: f64, moved: f64) {
    *made.host.elapsed.lock().unwrap() += seconds;
    *made.host.moved.lock().unwrap() += seconds + moved;
}

fn marks(at: f64) -> Map {
    let mut marks = Map::new();
    marks.insert("failed_at".into(), Value::Float(at));
    marks
}

#[test]
fn a_clock_put_back_hides_no_failure_after_it() {
    for back in [HOUR, 240.0] {
        let made = twin_common::made("clock-back-failure");
        let control = &made.control;
        // The start of a watcher that found no file, and the same start handed in at every tick after it.
        control.baseline_at(NOW).unwrap();
        assert_eq!(control.failure_seen_at(), Ok(Some(NOW)));
        pass(&made, 10.0, -back);
        for _ in 0..3 {
            control.baseline_at(NOW).unwrap();
            pass(&made, 10.0, 0.0);
        }
        let failed = NOW - back + 30.0;
        assert_eq!(control.failure_unseen(Some(&marks(failed))), Ok(true));
        // Seen by the person, it stays seen, and one from before the correction does too.
        for at in [failed, NOW - 1.0] {
            control.acknowledge_through(at).unwrap();
            pass(&made, 10.0, 0.0);
            control.baseline_at(NOW).unwrap();
            assert_eq!(control.failure_unseen(Some(&marks(at))), Ok(false), "{at}");
        }
    }
}

#[test]
fn a_clock_put_back_makes_no_stalled_watcher_tick() {
    let made = twin_common::made("clock-back-tick");
    *made.host.running.lock().unwrap() = Some(true);
    record(&made, 1, &[]);
    let beat = |at: f64| {
        crate::answers::open(&made)
            .execute(
                "INSERT INTO watcher_status (singleton, pid, session_id, started_at, last_tick_at, last_tick_ok, \
                 engine_state, code_version) VALUES (1, 7, 's', 1.0, ?1, 1, 'verified', '0') \
                 ON CONFLICT(singleton) DO UPDATE SET last_tick_at = excluded.last_tick_at",
                [at],
            )
            .unwrap();
    };
    let shown = |control: &car_control::Control| {
        let status = control.get_status().unwrap().into_object().unwrap();
        status["watcher"].clone().into_object().unwrap()["ticking"].clone()
    };
    let now = || NOW + *made.host.moved.lock().unwrap();
    beat(now());
    assert_eq!(shown(&made.control), Value::Bool(true));
    // It stalls, and the clock is put back: young by that clock for an hour yet.
    pass(&made, 100.0, -HOUR);
    assert_eq!(shown(&made.control), Value::Bool(true), "it may still tick");
    pass(&made, 100.0, 0.0);
    assert_eq!(shown(&made.control), Value::Bool(false));
    // A window opened now has not seen when that beat was written.
    let again = car_control::Control::new(
        made.control.paths.clone(),
        made.host.clone(),
        std::sync::Arc::new(car_policy::plug::Guarded::null()),
    );
    assert_eq!(shown(&again), Value::Bool(false));
    // Its next tick is one.
    beat(now());
    assert_eq!(shown(&again), Value::Bool(true));
    assert_eq!(shown(&made.control), Value::Bool(true));
    pass(&made, 60.0, 0.0);
    beat(now());
    assert_eq!(shown(&made.control), Value::Bool(true));
    pass(&made, 181.0, 0.0);
    assert_eq!(shown(&made.control), Value::Bool(false));
}
