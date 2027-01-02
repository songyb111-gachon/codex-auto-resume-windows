use super::*;
use car_policy::plug::Alternative;
use rusqlite::Connection;

struct Loan(Connection);
impl Ledger for Loan {
    fn lend(&mut self, with: &mut dyn FnMut(&dyn std::any::Any)) -> bool {
        with(&self.0);
        true
    }
}

#[test]
fn an_unfinished_hold_precedes_even_the_first_claim_after_restart() {
    let home = Home::new("usage-hold");
    let waiting = |category: &str| {
        let mut row = Map::new();
        row.insert("interruption_id".into(), "row".into());
        row.insert("thread_id".into(), "thread".into());
        row.insert("category".into(), category.into());
        Value::Object(row)
    };
    let usage = waiting(car_policy::classify::failures::USAGE_LIMIT);
    for restart in [false, true] {
        let plug = home.plain();
        plug.runtime().enter(|r| {
            let mut db = Loan(Connection::open_in_memory().unwrap());
            if !restart {
                // The marker committed but core's waiting rows could not be changed.
                r.state
                    .set_mark("account_switch", "holds_pending", Some(1))
                    .unwrap();
            }
            assert_eq!(
                r.claim(&mut db, &waiting("network"), NOW, &[]).unwrap(),
                None
            );
            assert_eq!(
                r.claim(&mut db, &usage, NOW, &[]).unwrap(),
                Some(Alternative::Hold)
            );
            if restart {
                r.state
                    .set_mark("account_switch", "holds_pending", None)
                    .unwrap();
                assert_eq!(r.claim(&mut db, &usage, NOW, &[]).unwrap(), None);
            }
        });
    }
}

/// A damaged store costs the edition its own work, never the recoveries of core's.
#[test]
fn a_store_that_cannot_be_read_holds_no_recovery() {
    let home = Home::new("usage-damaged");
    let mut row = Map::new();
    row.insert("interruption_id".into(), "row".into());
    row.insert("thread_id".into(), "thread".into());
    row.insert(
        "category".into(),
        car_policy::classify::failures::USAGE_LIMIT.into(),
    );
    let plug = home.plain();
    plug.runtime().enter(|r| {
        let file = r.state.path.display().to_string();
        std::fs::create_dir_all(r.state.path.parent().unwrap()).unwrap();
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{file}{end}"));
        }
        std::fs::write(&file, [b'x'; 8192]).unwrap();
        assert!(r.state.mark("account_switch", "holds_pending").is_err());
        let mut db = Loan(Connection::open_in_memory().unwrap());
        let answer = r.claim(&mut db, &Value::Object(row.clone()), NOW, &[]);
        assert!(!matches!(answer, Ok(Some(Alternative::Hold))), "{answer:?}");
    });
}
