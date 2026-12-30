#[path = "cloud_store/arming.rs"]
mod arming;

use car_adv_policy::cloud::{ID, Scope};
use car_adv_store::state::{AdvancedState, cloud::*, schema, seam::Tokens};
use car_machine::json::Value;
use rusqlite::Connection;
use std::{path::PathBuf, sync::Arc};
const AT: i64 = 1_800_000_000;
const THREAD: &str = "11111111-1111-4111-8111-111111111111";
#[derive(Debug)]
struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, n: usize) -> String {
        "0".repeat(2 * n)
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}
impl Home {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("car-cloud-{label}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn open(&self) -> AdvancedState {
        let path = self.0.to_str().unwrap();
        let paths = car_config::Paths::new(
            Some(path),
            path,
            &|_| None,
            car_config::Os::here(false, Arc::new(Fixed)),
        )
        .unwrap();
        AdvancedState::new(
            paths,
            Arc::new(car_adv_policy::registry::product(false).unwrap()),
            Box::new(|| AT as f64),
            Arc::new(Fixed),
        )
    }
}
fn occurrence(scope: &Scope) -> Occurrence<'_> {
    Occurrence {
        scope,
        thread: THREAD,
        turn: "turn-42",
        failed_at: AT - 30,
        blocked_at: AT - 40,
        reset_at: Some(AT + 30),
    }
}
fn scope() -> Scope {
    Scope::new("viewer", "workspace").unwrap()
}
fn core(state: &AdvancedState) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,submitted_at,last_claim_at,attempt_count)").unwrap();
    assert!(state.attach(&db).unwrap());
    db
}
#[test]
fn format_nine_creation_and_migration() {
    for fresh in [true, false] {
        let home = Home::new(if fresh { "new" } else { "upgrade" });
        let state = home.open();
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
    let state = home.open();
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
    let state = home.open();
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
    let state = home.open();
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
fn writers_and_interrupted_claim() {
    let home = Home::new("claim");
    let state = home.open();
    let other = home.open();
    let scope = scope();
    let item = occurrence(&scope);
    let id = item.id().unwrap();
    state.observe_cloud(&item, AT).unwrap();
    let mut a = core(&state);
    let mut b = core(&other);
    let tx = a.transaction().unwrap();
    assert!(!state.claim_cloud(&tx, &item, AT + 50).unwrap());
    tx.rollback().unwrap();
    state
        .writing(|db| {
            db.execute(
                "INSERT INTO arming(capability,state,since,actor,statement_revision)
             VALUES (?,'armed',1,'dashboard',1)",
                [ID],
            )?;
            Ok(())
        })
        .unwrap();
    let tx = a.transaction().unwrap();
    assert!(
        !state
            .claim_record(&tx, &Value::from(id.as_str()), &Value::from(AT + 50), true)
            .unwrap()
    );
    assert!(!state.claim_cloud(&tx, &item, AT + 44).unwrap());
    assert!(state.claim_cloud(&tx, &item, AT + 50).unwrap());
    b.busy_timeout(std::time::Duration::ZERO).unwrap();
    let competing = b.transaction().unwrap();
    assert!(
        matches!(other.claim_cloud(&competing,&item,AT+50), Err(car_adv_store::state::Error::Sqlite(error)) if error.sqlite_error_code()==Some(rusqlite::ErrorCode::DatabaseBusy))
    );
    competing.rollback().unwrap();
    tx.rollback().unwrap();
    let tx = b.transaction().unwrap();
    assert!(other.claim_cloud(&tx, &item, AT + 50).unwrap());
    tx.commit().unwrap();
    let tx = a.transaction().unwrap();
    assert!(!state.claim_cloud(&tx, &item, AT + 1000).unwrap());
    tx.rollback().unwrap();
    assert!(!state.cancel_cloud(&id, AT + 51).unwrap());
    assert!(
        !state
            .move_record(
                &Value::from(id.as_str()),
                &Value::lit("waiting"),
                &Value::from(AT + 60)
            )
            .unwrap()
    );
    state.close();
    assert_eq!(state.recover_cloud(AT + 60).unwrap(), 1);
    assert_eq!(state.recover_cloud(AT + 61).unwrap(), 0);
    assert_eq!(
        state.observe_cloud(&item, AT + 62).unwrap(),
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
            state: Stage::SubmissionUnknown,
            claimed_at: Some(AT + 50),
            ended_at: Some(AT + 60)
        }]
    );
    assert_eq!(
        a.query_row(
            "SELECT claims,state,(SELECT count(*) FROM advanced.spend) FROM advanced.records",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?
            ))
        )
        .unwrap(),
        (1, "finished".into(), 1)
    );
}
