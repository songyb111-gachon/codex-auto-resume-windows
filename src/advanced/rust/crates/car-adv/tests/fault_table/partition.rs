use super::*;

#[test]
fn a_non_record_earns_nothing_and_a_valid_neighbour_is_still_seen() {
    let (_home, plug) = fixture("partition");
    let shared = plug.runtime().clone();
    let state = shared.enter(|r| r.state.clone());
    assert_eq!(arm(&state, ID), Ok((true, 1)));
    let guarded = Guarded::new(Box::new(plug));
    assert_eq!(guarded.partition(&[Value::Null]), 1);
    assert!(shared.enter(|r| r.acted_entries()).is_empty());
    let a = from_str(r#"{"interruption_id":"a","thread_id":"one"}"#).unwrap();
    assert_eq!(guarded.partition(&[Value::Null, a]), 2);
    assert_eq!(
        shared.enter(|r| r.acted_entries()),
        [(
            "sa".to_owned(),
            vec![("concurrency".to_owned(), ID.to_owned(), None)]
        )]
    );
    assert_eq!(guarded.failures(), 0);
}

#[test]
fn a_failed_loan_after_partition_holds_once_without_a_second_payment() {
    let (_home, plug) = fixture("loan-partition");
    let shared = plug.runtime().clone();
    let state = shared.enter(|r| r.state.clone());
    assert_eq!(arm(&state, ID), Ok((true, 1)));
    let guarded = Guarded::new(Box::new(plug));
    let row = from_str(r#"{"interruption_id":"a","thread_id":"one"}"#).unwrap();
    assert_eq!(guarded.partition(std::slice::from_ref(&row)), 2);
    let mut loan = Loan(Connection::open_in_memory().unwrap());
    let calls = Rc::new(std::cell::Cell::new(0));
    let n = calls.clone();
    with_replaced_claim(
        Rc::new(move |_, _, _, _, _, _| {
            n.set(n.get() + 1);
            Err(Error::type_error("claim"))
        }),
        || {
            for at in [NOW, NOW + 1.0] {
                assert_eq!(
                    guarded.claim_ledger_checked(&mut loan, &row, at, &[Point::Concurrency]),
                    (Answer::Is(Alternative::Hold), false)
                );
            }
            assert_eq!(calls.get(), 1);
            assert_eq!(guarded.failures(), 0);
            assert_eq!(
                guarded.claim_ledger_checked(&mut loan, &row, NOW + 2.0, &[]),
                (Answer::Defer, true)
            );
            assert_eq!(calls.get(), 2);
            assert_eq!(guarded.failures(), 1);
        },
    );
}
