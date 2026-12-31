//! Each method of the state that can fail, asked alone, and what a raw failure of one leaves owed.
use super::*;

type Method = (&'static str, fn(&dyn StatePort) -> StateResult<()>);

/// Every method of the state that can fail, asked alone.
const METHODS: [Method; 33] = [
    ("arming", |s| s.arming().map(drop)),
    ("meta", |s| s.meta().map(drop)),
    ("ever_moved", |s| s.ever_moved(ID).map(drop)),
    ("spends_since", |s| s.spends_since(ID, NOW).map(drop)),
    ("open_overrides", |s| {
        s.open_overrides(OverrideKind::ForceOnce).map(drop)
    }),
    ("resent", |s| s.resent("row").map(drop)),
    ("payers", |s| s.payers("row", None).map(drop)),
    ("reset_rules", |s| s.reset_rules().map(drop)),
    ("reading_has_credits", |s| s.reading_has_credits().map(drop)),
    ("continuations_pending", |s| {
        s.continuations_pending().map(drop)
    }),
    ("options", |s| s.options(ID).map(drop)),
    ("wordings", |s| s.wordings(ID).map(drop)),
    ("move_to", |s| moved_to(s).map(drop)),
    ("move_set", |s| {
        s.move_set(&[], Actor::Dashboard, 1, NOW, &[]).map(drop)
    }),
    ("all_off", |s| {
        s.all_off(Actor::Dashboard, OffReason::AllOff, NOW)
            .map(drop)
    }),
    ("set_keep_on", |s| {
        s.set_keep_on(ID, true, false, Actor::Dashboard, None, NOW)
            .map(drop)
    }),
    ("send_again_off", |s| {
        s.send_again_off(ID, OffReason::DuplicateSeen, NOW)
            .map(drop)
    }),
    ("note_kept", |s| {
        s.note_kept(ID, OffReason::RequirementOff, NOW).map(drop)
    }),
    ("set_global_hourly", |s| {
        s.set_global_hourly(1, 1, Actor::Dashboard, NOW).map(drop)
    }),
    ("use_override", |s| s.use_override("row", ID, NOW)),
    ("end_rule", |s| {
        s.end_rule(&NULL, RuleState::Cancelled, RuleReason::TurnedOff, NOW)
    }),
    ("clear_reading", |s| s.clear_reading()),
    ("end_prompts", |s| {
        s.end_prompts(PromptReason::TurnedOff, NOW)
    }),
    ("end_requested_steers", |s| {
        s.end_requested_steers(SteerReason::TurnedOff, NOW)
    }),
    ("end_continuations", |s| {
        s.end_continuations(ContinuationReason::TurnedOff, ID, NOW)
    }),
    ("set_option", |s| {
        s.set_option(ID, &NULL, &NULL, &NULL, Actor::Dashboard, NOW)
            .map(drop)
    }),
    ("set_wording", |s| {
        s.set_wording(ID, &NULL, &NULL, &NULL, Actor::Dashboard, NOW)
            .map(drop)
    }),
    ("add_rule", |s| {
        s.add_rule(&NULL, &NULL, &NULL, &NULL, &NULL, Actor::Dashboard, NOW)
            .map(drop)
    }),
    ("remove_rule", |s| {
        s.remove_rule(&NULL, &NULL, Actor::Dashboard, NOW).map(drop)
    }),
    ("rules", |s| s.rules().map(drop)),
    ("rule_hits", |s| s.rule_hits(NOW).map(drop)),
    ("failure_samples", |s| s.failure_samples(NOW).map(drop)),
    ("aggregated", |s| s.aggregated(&[]).map(drop)),
];

const NULL: Value = Value::Null;

fn moved_to(state: &dyn StatePort) -> StateResult<(bool, i64)> {
    let (off, by) = (ArmingState::Off, Actor::Dashboard);
    state.move_to(ID, off, by, None, None, None, None, None, NOW)
}

#[test]
fn every_method_hands_on_the_raw_error_and_only_a_named_one_refuses() {
    for (target, call) in METHODS {
        for (column, class) in [(4, "TypeError"), (5, "OperationalError")] {
            let script = Script {
                target,
                column,
                calls: Default::default(),
            };
            let faults = Arc::new(Faults::default());
            let port = Faulted {
                inner: &script,
                faults: faults.clone(),
            };
            let raw = Err(StateFault::from(Fault::of(class, target)));
            assert_eq!(call(&port), raw, "{target}");
            // A planted refusal comes first, except where nothing was ever refused.
            script.calls.borrow_mut().clear();
            faults.set(target, true);
            let named = target != "aggregated";
            let expected = if named { Err(StateFault::State) } else { raw };
            assert_eq!(call(&port), expected, "{target}");
            assert_eq!(script.calls.borrow().is_empty(), named, "{target}");
            faults.set("tag_is_valid", true);
            assert!(port.tag_is_valid("tag"));
        }
    }
}

/// One replacement serves the whole program: every move of `ID` fails outside the state's refusals.
pub(in crate::runtime::r8) fn replace_moves(faults: &Faults) {
    crate::state::faults::install_replaced(Box::new(|method, given| {
        assert_eq!((method, given[0].0), ("move", "capability"));
        assert_eq!(given.last().unwrap(), &("at", NOW.into()));
        match &given[0].1 {
            Value::Str(name) if name.as_str() == Some(ID) => {
                Err(Fault::of("OperationalError", "moved").into())
            }
            Value::Str(name) if name.as_str() == Some("odd") => Ok(NULL),
            _ => Ok(Value::Array(vec![true.into(), 7_i64.into()])),
        }
    }));
    faults.replace_call("move_to", true);
}

#[test]
fn a_replaced_move_returns_what_its_replacement_gave() {
    let script = Script {
        target: "move_to",
        column: 4,
        calls: Default::default(),
    };
    let faults = Arc::new(Faults::default());
    replace_moves(&faults);
    let port = Faulted {
        inner: &script,
        faults,
    };
    let moved = |capability| {
        let (off, by) = (ArmingState::Off, Actor::Dashboard);
        port.move_to(capability, off, by, None, None, None, None, None, NOW)
    };
    let raw = Fault::of("OperationalError", "moved").into();
    assert_eq!(moved(ID), Err(raw));
    assert_eq!(moved("odd"), Err(StateFault::State));
    assert_eq!(moved("other"), Ok((true, 7)));
    assert!(script.calls.borrow().is_empty());
}

/// An uncertain send whose settling failed is owed until a later pass settles it.
#[test]
fn a_raw_failure_leaves_the_uncertain_send_owed() {
    let registry = registry::shipped(false).unwrap();
    let (catalogs, memo) = (catalogs(), Memo::default());
    let moved = |target, column, memo: &Memo, id: &str| {
        let script = Script {
            target,
            column,
            calls: Default::default(),
        };
        let lent = Lent {
            view: None,
            policy: &|| Ok(crate::policy::none()),
            measured: None,
            clock: &|| NOW,
            live: None,
        };
        let row = format!(r#"{{"interruption_id":"{id}","state":"submission_unknown"}}"#);
        let row = car_machine::json::from_str(&row).unwrap();
        let answer = Arming::over(&script, &NoEdges, &registry, &catalogs, lent, memo)
            .moved(&row, "submission_unknown");
        (answer, script.calls.into_inner().contains("move_to"))
    };
    let raw = |method| Err(RuntimeFault::from(Fault::of("TypeError", method)));
    assert_eq!(
        moved("spends_since", 4, &memo, "row"),
        (raw("spends_since"), false)
    );
    assert_eq!(
        moved("", 7, &Memo::default(), "another"),
        (Ok(false), false)
    );
    assert_eq!(moved("", 7, &memo, "another"), (Ok(true), true));
    assert_eq!(moved("", 7, &memo, "another"), (Ok(false), false));
}
