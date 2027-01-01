use super::*;
use crate::state::{journal, seam::hooks};
use rusqlite::params;

#[test]
fn pruning_keeps_a_recent_charge_of_an_old_answer() {
    let home = scheduled("recent-charge");
    let state = &home.0;
    state.writing(|db|{
        db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<5000)
        INSERT INTO records(record_id,capability,thread_id,state,created_at,finished_at,claims)
        SELECT printf('%064x',i),'keep_going',?,'finished',?2+i,?2+i,0 FROM n",params!["22222222-2222-4222-8222-222222222222",NOW-100000.])?;
        db.execute("INSERT INTO records(record_id,capability,thread_id,state,created_at,claimed_at,finished_at,claims)
        VALUES(?,'keep_going',?,'finished',?3-200000,?3,?3,1)",params!["c".repeat(64),THREAD,NOW])?;
        journal::prune(db,NOW+60.)
    }).unwrap();
    assert_eq!(phase(state, "claim", NOW + 60.), Answer::Hold);
    assert_eq!(old_totals(state), (1, Some(NOW)));
}

#[test]
fn a_hook_continuation_takes_a_spacing_and_a_daily_place() {
    for daily in [false, true] {
        let home = scheduled(if daily { "hook-day" } else { "hook-spacing" });
        let state = &home.0;
        let mut core = db(state);
        let tx = core.transaction().unwrap();
        if daily {
            tx.execute("INSERT INTO interruptions(thread_id,state,attempt_count,submitted_at) VALUES(?,'recovered',4,?)",params![THREAD,NOW-3000.]).unwrap();
        }
        let ago = if daily { 1200. } else { 60. };
        tx.execute(
            "INSERT INTO advanced.spend(at,capability,thread_id,interruption_id) VALUES(?,?,?,?)",
            params![NOW - ago, hooks::HOOK_CAPABILITY, THREAD, "c".repeat(64)],
        )
        .unwrap();
        assert!(
            !state.claim_record(&tx, &key(), &NOW.into(), false).unwrap(),
            "{daily}"
        );
    }
}

#[test]
fn a_prompt_already_counts_against_the_hook() {
    let home = scheduled("other-order");
    let state = &home.0;
    assert_eq!(phase(state, "claim", NOW), Answer::Defer);
    moved(state, "unproven");
    assert!(holds(state, NOW + 60.));
}

#[test]
fn a_launch_still_requires_the_original_turn_in_the_original_home() {
    use crate::state::origin::Origin;
    let home = scratch("launch-origin");
    let state = &home.0;
    assert!(
        state
            .add_continuation(
                &key(),
                &string("keep_going"),
                &string("keep_going"),
                &string(THREAD),
                &string("continue"),
                Origin {
                    ordinal: &int(5),
                    home: "local".into(),
                    turn: "original".into()
                },
                &int(1),
                &Value::Null
            )
            .unwrap()
    );
    state.writing(|db| {
        db.execute("INSERT OR REPLACE INTO arming(capability,state,since,actor) VALUES('keep_going','armed',?,'person')",[NOW])?;
        Ok(())
    }).unwrap();
    let check = |phase: &str, path: &str, turn: &str| {
        let mut core = db(state);
        let tx = core.transaction().unwrap();
        let fields = Map::from_iter([
            ("record_id".into(), key()),
            ("thread_id".into(), string(THREAD)),
            ("phase".into(), string(phase)),
            ("turn_id".into(), string(turn)),
        ]);
        let answer = ClaimLedger { state }
            .record_in(&tx, &fields, NOW, || Some(path.into()))
            .unwrap();
        tx.commit().unwrap();
        answer
    };
    assert_eq!(check("claim", "copy", "original"), Answer::Hold);
    assert_eq!(check("claim", "local", "original"), Answer::Defer);
    for phase in ["launch", "confirm"] {
        assert_eq!(check(phase, "copy", "original"), Answer::Hold);
        assert_eq!(check(phase, "local", "other"), Answer::Hold);
        assert_eq!(check(phase, "local", "original"), Answer::Defer);
    }
}
