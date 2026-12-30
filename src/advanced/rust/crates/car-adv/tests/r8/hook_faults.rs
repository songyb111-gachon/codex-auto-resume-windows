//! A runtime operation returns what failed, with its diagnostic, its cause and its place. The plug and core still see
//! one failed hook.
use super::arming_r8_tests::tried::replace_moves;
use super::*;
use crate::runtime::{HookFault, Raise, caught};
use crate::state::Error;
use crate::vocabulary::ArmingState;
use car_adv_machine::raised::{CapabilityFault, RuntimeFault};
use car_machine::lax::{Fault, FaultContext};
use car_policy::plug::{Errand, Guarded, Guards, HookFailed};
use std::sync::atomic::{AtomicUsize, Ordering};

fn moved() -> RuntimeFault {
    Fault::of("OperationalError", "moved").into()
}

struct Counted(Arc<AtomicUsize>, bool);

impl Errand for Counted {
    fn run(&self, _: &dyn View, _: &mut Guards<'_>) -> Result<Value, HookFailed> {
        self.0.fetch_add(1, Ordering::SeqCst);
        if self.1 {
            Ok(Value::Null)
        } else {
            Err(crate::capabilities::errand_failed(Raised::here(
                "ValueError",
            )))
        }
    }
}

#[test]
fn an_errand_whose_capability_cannot_be_turned_off_ends_the_run_without_a_panic() {
    for (refused, answer, ran) in [(false, Ok(Value::Null), 1), (true, Err(HookFailed), 0)] {
        let home = Home::new("errand");
        let plug = home.plain();
        let (first, second) = (Arc::default(), Arc::default());
        let errands = plug.runtime().enter(|r| {
            if refused {
                replace_moves(&r.faults);
            }
            r.joined(vec![
                (ID.into(), Box::new(Counted(Arc::clone(&first), false))),
                (
                    "compact_continue".into(),
                    Box::new(Counted(Arc::clone(&second), true)),
                ),
            ])
            .unwrap()
        });
        let mut guards = |body: &mut dyn FnMut(bool) -> Value| Ok(body(false));
        assert_eq!(errands.run(&NoView, &mut guards), answer);
        let runs = [&first, &second].map(|each| each.load(Ordering::SeqCst));
        assert_eq!(runs, [1, ran]);
    }
}

#[test]
fn a_trip_that_fails_is_returned_and_only_a_decision_point_raises_it() {
    let home = Home::new("trip");
    home.plain().runtime().enter(|r| {
        replace_moves(&r.faults);
        let definition = r.registry.get(ID).unwrap();
        let raised = Raised::here("ValueError");
        assert_eq!(r.try_tripped(definition, None, &raised), Err(moved()));
        assert_eq!(r.states.borrow().get(ID), None);
        let escaped = car_machine::caught::catch(|| r.tripped(definition, None, &raised));
        assert_eq!(
            car_machine::caught::raised(&*escaped.unwrap_err()),
            Some(&car_machine::caught::Raised {
                class: "OperationalError",
                message: "moved".into()
            })
        );
        // A record of the edition's own that ended unproven: its capability's trip is the move's failure.
        let mut row = crate::state::sql::Row::new();
        row.insert("capability".into(), ID.into());
        row.insert("trip".into(), true.into());
        assert_eq!(r.follow_move(&row, "unproven"), Err(moved().into()));
        assert_eq!(r.at.get(), None, "nothing was read after it");
        row.insert("capability".into(), "compact_continue".into());
        assert_eq!(r.follow_move(&row, "unproven"), Ok(()));
        assert_eq!(r.at.get(), Some(NOW));
    });
}

#[test]
fn a_capability_that_cannot_be_made_says_its_cause_and_its_place() {
    let raised = Raised {
        class: "SourceError".into(),
        cause: Some("ValueError".into()),
        at: Some("made.rs:7".into()),
    };
    let home = Home::new("cause");
    let said = raised.clone();
    let plug = home.plug(Arc::new(move |_, _| {
        crate::runtime::make_raised(said.clone());
        None
    }));
    let shared = plug.runtime().clone();
    let on = || {
        shared.enter(|r| {
            r.at.set(Some(NOW));
            *r.states.borrow_mut() = crate::arming::States(vec![(ID.into(), ArmingState::Armed)]);
        })
    };
    on();
    let fault = shared.enter(|r| r.records(&NoView)).unwrap_err();
    assert_eq!(fault.class(), "SourceError");
    assert_eq!(
        fault,
        HookFault::Capability(CapabilityFault {
            diagnostic: FaultContext::from_external("SourceError", ""),
            cause: raised.cause.clone(),
            at: raised.at.clone(),
        })
    );
    // It ends the call and trips nothing.
    shared.enter(|r| assert_eq!(r.standing(ID), ArmingState::Armed));
    on();
    let guarded = Guarded::new(Box::new(plug));
    assert_eq!(guarded.records(&NoView), Ok(vec![]));
    assert_eq!(guarded.failures(), 1);
}

#[test]
fn a_read_that_fails_outside_the_refusals_leaves_with_its_message() {
    let home = Home::new("read");
    home.plain().runtime().enter(|r| {
        let failed = RuntimeFault::from(Fault::of("KeyError", "sent_at"));
        for (error, expected) in [
            (Error::python("KeyError", "sent_at"), Err(failed.into())),
            (Error::state("locked"), Ok(vec![])),
            (Error::stale(), Ok(vec![])),
            (Error::Sqlite(rusqlite::Error::InvalidQuery), Ok(vec![])),
        ] {
            let error = Mutex::new(Some(error));
            let read = move || Err(error.lock().unwrap().take().expect("asked once"));
            let method = "messages_in_flight";
            r.faults.replace(method, Some(Arc::new(read)));
            assert_eq!(r.records(&NoView), expected);
        }
    });
    let refused: Result<(), Error> = Err(Error::refused("invalid_request"));
    assert_eq!(caught(refused), Ok(None));
    assert_eq!(Raise("KeyError").class(), "KeyError");
}
