use super::*;
use car_engine::caught::Caught;
use car_machine::domain::usage::UsageRequests;

#[test]
fn watcher_diagnostics_cross_the_engine_and_old_callers_keep_the_class() {
    let home = Home::new("engine-typed");
    let mut db = Store::open(&home.0, Arc::new(Links)).unwrap();
    db.close();
    let store: Caught<dyn car_engine::Store> = Caught(Box::new(EngineStore(Rc::new(db), None)));
    let id = "a".repeat(64);
    let closed = Fault::of("StoreError", "Store is closed");
    assert!(store.try_record_facts("bad", THREAD).is_none());
    assert!(store.try_record_facts(&id, "bad").is_none());
    assert_eq!(
        store.try_record_facts(&id, THREAD),
        Some(Err(closed.clone()))
    );
    assert_eq!(store.record_facts(&id, THREAD), Some(Err(closed.class())));
    macro_rules! refused {
        ($($old:ident, $typed:ident($($arg:expr),*);)+) => {$(
            assert_eq!(store.$typed($($arg),*), Err(closed.clone()), stringify!($typed));
            assert_eq!(store.$old($($arg),*), Err(closed.class()));
        )+};
    }
    refused! {
        session, try_session();
        claimed_on_thread, try_claimed_on_thread(THREAD);
        chain_parent, try_chain_parent(THREAD, THREAD, None);
        thread_tier, try_thread_tier(THREAD);
        recent_claims, try_recent_claims(THREAD, NOW);
        recent_claim_count, try_recent_claim_count(THREAD, NOW);
        others_in_flight, try_others_in_flight(THREAD, &id);
        watcher_status, try_watcher_status();
        usage_answered, try_usage_answered(&id, NOW, NOW, "ok");
    }
}

#[test]
fn unavailable_service_distinguishes_absent_snapshots_from_failed_calls() {
    let store = crate::reading::NoStore;
    let unavailable = Fault::from_class("AttributeError");
    assert!(store.try_record_facts("id", THREAD).is_none());
    assert_eq!(store.try_session(), Err(unavailable.clone()));
    assert_eq!(
        store.try_get_usage_request("id", NOW),
        Err(unavailable.clone())
    );
    assert_eq!(
        store.try_claimed_on_thread(THREAD),
        Err(unavailable.clone())
    );
    assert_eq!(
        store.try_chain_parent(THREAD, THREAD, None),
        Err(unavailable.clone())
    );
    assert_eq!(
        store.try_usage_answered("id", NOW, NOW, "ok"),
        Err(unavailable)
    );
    assert_eq!(store.try_usage_snapshot(NOW), UsageRequests::default());
    assert!(!store.try_usage_check_done("id", NOW, NOW));
    assert_eq!(store.try_queue_digest("id", None), Ok(None));
    assert_eq!(store.try_entered_before("id", "state"), Ok(false));
}
