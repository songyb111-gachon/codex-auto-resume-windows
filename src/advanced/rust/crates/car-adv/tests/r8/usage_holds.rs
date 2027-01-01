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
