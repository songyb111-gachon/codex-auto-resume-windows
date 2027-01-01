use super::*;
use car_policy::plug::{ClaimDecision, Hook, HookFailed, Plug};

struct Unavailable;
impl Plug for Unavailable {
    fn claim_question(&self, _: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        Err(HookFailed)
    }
}
impl Links for Unavailable {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

#[test]
fn only_a_usage_claim_needs_an_answer_even_without_a_carried_choice() {
    let db = Connection::open_in_memory().unwrap();
    let plug = Guarded::new(Box::new(Unavailable));
    for (category, expected) in [
        (car_policy::classify::failures::USAGE_LIMIT, true),
        ("network", false),
    ] {
        let mut row = car_machine::json::Map::new();
        row.insert("category".into(), category.into());
        let record = car_machine::domain::record::Record::from_row(row);
        assert_eq!(
            ledger_holds(&db, &plug, &Unavailable, record.as_ref(), 1.0, &[]).unwrap(),
            expected
        );
    }
}
