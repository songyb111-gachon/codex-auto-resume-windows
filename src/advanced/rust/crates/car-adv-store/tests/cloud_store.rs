#[path = "cloud_store/arming.rs"]
mod arming;

#[path = "cloud_store/support.rs"]
mod support;

#[path = "cloud_store/stopped.rs"]
mod stopped;

#[path = "cloud_store/course.rs"]
mod course;
use car_adv_policy::cloud::{ID, Scope};
use car_adv_store::state::{AdvancedState, arming::Move, seam::Tokens};
use car_adv_store::state::{cloud::*, schema};
use car_machine::json::Value;
use rusqlite::Connection;
use support::*;
#[test]
fn format_nine_creation_and_migration() {
    for fresh in [true, false] {
        let home = Home::new(if fresh { "new" } else { "upgrade" });
        let state = home.offered();
        let scope = scope();
        let item = occurrence(&scope);
        if !fresh {
            state
                .writing(|db| {
                    db.execute("UPDATE meta SET global_hourly=7", [])?;
                    Ok(())
                })
                .unwrap();
            state.close();
        }
        arm(&state);
        assert_eq!(
            state.observe_cloud(&item, AT).unwrap(),
            Admission::Added(item.id().unwrap())
        );
        state.close();
        let db = Connection::open(&state.path).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            9
        );
        let mut names=db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name").unwrap();
        let mut expected: Vec<_> = schema::TABLES.iter().map(|(n, _)| *n).collect();
        expected.sort();
        assert_eq!(
            names
                .query_map([], |r| r.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
            expected
        );
        if !fresh {
            assert_eq!(
                db.query_row("SELECT global_hourly FROM meta", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                7
            );
        }
        assert_eq!(
            state.observe_cloud(&item, AT).unwrap(),
            Admission::Duplicate
        );
        state.close();
        db.execute_batch("PRAGMA user_version=10; PRAGMA application_id=0")
            .unwrap();
        assert!(state.cloud_rows(&scope).is_err());
    }
}
#[test]
fn identity_cancel_bounds_and_invalid_metadata() {
    let home = Home::new("bounds");
    let state = home.offered();
    arm(&state);
    let scope = scope();
    let item = occurrence(&scope);
    let id = item.id().unwrap();
    assert_eq!(id.len(), 64);
    assert_eq!(
        item.id(),
        Occurrence {
            reset_at: None,
            ..item
        }
        .id()
    );
    assert_ne!(
        item.id(),
        Occurrence {
            scope: &Scope::new("viewer", "other").unwrap(),
            ..item
        }
        .id()
    );
    for turn in ["", "turn with title", &"t".repeat(129)] {
        assert_eq!(
            state
                .observe_cloud(&Occurrence { turn, ..item }, AT)
                .unwrap(),
            Admission::Invalid
        );
    }
    assert_eq!(
        state
            .observe_cloud(
                &Occurrence {
                    thread: "not-a-uuid",
                    ..item
                },
                AT
            )
            .unwrap(),
        Admission::Invalid
    );
    assert_eq!(
        state.observe_cloud(&item, AT).unwrap(),
        Admission::Added(id.clone())
    );
    assert!(state.cancel_cloud(&id, AT).unwrap());
    assert!(!state.cancel_cloud(&id, AT).unwrap());
    assert_eq!(
        state.observe_cloud(&item, AT).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(
        state.cloud_rows(&scope).unwrap(),
        [Recovery {
            id,
            thread: THREAD.into(),
            failed_at: AT - 30,
            blocked_at: AT - 40,
            reset_at: Some(AT + 30),
            state: Stage::Cancelled,
            claimed_at: None,
            ended_at: Some(AT)
        }]
    );
    for n in 0..256 {
        let turn = n.to_string();
        let next = Occurrence {
            turn: &turn,
            ..item
        };
        assert_eq!(
            state.observe_cloud(&next, AT).unwrap(),
            Admission::Added(next.id().unwrap())
        );
    }
    assert_eq!(
        state
            .observe_cloud(
                &Occurrence {
                    turn: "extra",
                    ..item
                },
                AT
            )
            .unwrap(),
        Admission::CoverageLimited
    );
    assert_eq!(
        state.observe_cloud(&item, AT + 31 * 86400).unwrap(),
        Admission::Invalid
    );
}

#[test]
fn terminal_space_is_reserved_and_protected_until_expiry() {
    let home = Home::new("terminal");
    let state = home.offered();
    arm(&state);
    let scope = scope();
    let item = occurrence(&scope);
    let id = item.id().unwrap();
    assert_eq!(
        state.observe_cloud(&item, AT).unwrap(),
        Admission::Added(id.clone())
    );
    assert!(state.cancel_cloud(&id, AT).unwrap());
    state.writing(|db|{
        // Generic history may be pruned independently by an older installation.
        db.execute("DELETE FROM records WHERE record_id=?",[&id])?;
        db.execute(
            "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<4095)
             INSERT INTO sqliteCloud_recoveries(record_id,scope,thread_id,turn_id,failed_at,blocked_at,revision,stage,ended_at)
             SELECT printf('%064x',i),scope,thread_id,printf('test%d',i),failed_at,blocked_at,revision,'cancelled',ended_at
             FROM n CROSS JOIN sqliteCloud_recoveries WHERE record_id=?",[&id])?;
        Ok(())
    }).unwrap();
    assert_eq!(
        state.observe_cloud(&item, AT).unwrap(),
        Admission::Duplicate
    );
    let next = Occurrence {
        turn: "next",
        ..item
    };
    assert_eq!(
        state.observe_cloud(&next, AT).unwrap(),
        Admission::CoverageLimited
    );
    let now = AT + 31 * 86400;
    let fresh = Occurrence {
        failed_at: now,
        blocked_at: now,
        reset_at: None,
        ..next
    };
    assert_eq!(
        state.observe_cloud(&fresh, now).unwrap(),
        Admission::Added(fresh.id().unwrap())
    );
    assert_eq!(state.observe_cloud(&item, now).unwrap(), Admission::Invalid);
    assert_eq!(
        state.cloud_rows(&scope).unwrap(),
        [Recovery {
            id: fresh.id().unwrap(),
            thread: THREAD.into(),
            failed_at: now,
            blocked_at: now,
            reset_at: None,
            state: Stage::LimitSeen,
            claimed_at: None,
            ended_at: None
        }]
    );
}

#[test]
fn malformed_ledger_is_not_replaced() {
    let home = Home::new("malformed");
    let state = home.offered();
    arm(&state);
    state
        .writing(|db| {
            db.execute("CREATE TABLE sqliteCloud_recoveries(record_id TEXT)", [])?;
            Ok(())
        })
        .unwrap();
    state.close();
    assert!(state.observe_cloud(&occurrence(&scope()), AT).is_err());
    assert!(state.cloud_rows(&scope()).is_err());
}

#[test]
fn off_cannot_observe() {
    let home = Home::new("off");
    let state = home.offered();
    assert_eq!(
        state.observe_cloud(&occurrence(&scope()), AT).unwrap(),
        Admission::Invalid
    );
    assert!(!state.exists());
    state.writing(|_| Ok(())).unwrap();
    assert_eq!(
        state.observe_cloud(&occurrence(&scope()), AT).unwrap(),
        Admission::Invalid
    );
    arm(&state);
    let scope = scope();
    let earlier = Occurrence {
        failed_at: AT - 61,
        ..occurrence(&scope)
    };
    assert_eq!(
        state.observe_cloud(&earlier, AT).unwrap(),
        Admission::Invalid
    );
    assert!(state.cloud_rows(&scope).unwrap().is_empty());
}

fn disarm(all: bool) {
    let home = Home::new(if all { "all" } else { "one" });
    let state = home.offered();
    arm(&state);
    let scope = scope();
    let item = occurrence(&scope);
    for row in [
        item,
        Occurrence {
            turn: "second",
            reset_at: None,
            ..item
        },
    ] {
        assert_eq!(
            state.observe_cloud(&row, AT).unwrap(),
            Admission::Added(row.id().unwrap())
        );
    }
    let hidden = home.open();
    if all {
        hidden
            .all_off(
                &Value::lit("dashboard"),
                &Value::lit("all_off"),
                &(AT + 1).into(),
            )
            .unwrap();
    } else {
        hidden
            .move_capability(
                &Value::lit(ID),
                &Value::lit("off"),
                &car_adv_store::state::arming::Move {
                    actor: Value::lit("dashboard"),
                    at: (AT + 1).into(),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let rows = state.cloud_rows(&scope).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|row| row.state == Stage::Cancelled && row.ended_at == Some(AT + 1))
    );
    let count = state
        .read(|db| {
            let sql = "SELECT count(*) FROM records
                   WHERE state='cancelled' AND claims=0 AND finished_at=?";
            Ok(db
                .unwrap()
                .query_row(sql, [AT + 1], |row| row.get::<_, i64>(0))?)
        })
        .unwrap();
    assert_eq!(count, 2);
    arm(&state);
    assert_eq!(
        state.observe_cloud(&item, AT + 2).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(state.cloud_rows(&scope).unwrap(), rows);
}

#[test]
fn individual_off_closes_both_waits() {
    disarm(false)
}
#[test]
fn all_off_closes_both_waits() {
    disarm(true)
}
