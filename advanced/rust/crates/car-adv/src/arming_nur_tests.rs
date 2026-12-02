//! Seat nur (a reproducing review of nu-a, nu-b and nu-c before beta.2): what NU9 (seat nu-b, `standing_beta` with
//! `Reacknowledge::Checked`) does with a capability on and NOT kept on when Codex is updated and the automatic check of
//! the new version did NOT come back clean for what that capability rests on.
//!
//! The owner's Q7 (DECISIONS.md "The no-upkeep plan's questions"): it stays on "when the automatic check finds nothing
//! tripping"; the new English of `page.confirm.version`: "it stays on ... unless an automatic check of the new version
//! finds a problem or cannot be made; then it turns off". Each test below states what the person was told and fails
//! where the code keeps the capability on.

use super::*;
use crate::vocabulary::{AutoResult, Measurement};
use car_machine::json::Map;

const OLD: &str = "codex-cli 0.170.0";
const NEW: &str = "codex-cli 0.171.0";

fn object(pairs: &[(&str, Value)]) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(key, value)| ((*key).into(), value.clone()))
            .collect(),
    )
}

fn definition() -> CapabilityDef {
    crate::registry::definitions()
        .into_iter()
        .find(|each| each.compat.is_some() && !rests_on_beta(each, false, false).is_empty())
        .expect("a capability with a compat id and measurements")
}

fn view(state: &str, reason: &str, definition: &CapabilityDef) -> Value {
    let mut capabilities = Map::new();
    if let Some(compat) = &definition.compat {
        capabilities.insert(
            compat.as_str().into(),
            object(&[
                ("state", Value::from(state)),
                ("reason", Value::from(reason)),
            ]),
        );
    }
    object(&[
        ("status", Value::from("ok")),
        (
            "engine",
            object(&[("found", Value::Bool(true)), ("version", Value::from(NEW))]),
        ),
        ("capabilities", Value::Object(capabilities)),
    ])
}

/// On, not kept on, acknowledged for the OLD version, with the warnings the person confirmed when turning it on there.
fn row(definition: &CapabilityDef, confirmed: Vec<ArmingWarning>) -> ArmRow {
    ArmRow {
        state: ArmingState::Armed,
        since: Some(1_790_000_000.0 - 3600.0),
        actor: Some(Actor::Dashboard),
        reason: None,
        statement_revision: Some(definition.revision),
        engine_version: Some(OLD.to_owned()),
        warnings: confirmed,
        keep_on: false,
        send_again: false,
    }
}

fn checked(
    definition: &CapabilityDef,
    view: &Value,
    table: &Table,
    results: &Results,
    row: &ArmRow,
) -> Standing {
    standing_beta(
        definition,
        Some(row),
        &crate::policy::none(),
        view,
        table,
        results,
        Reacknowledge::Checked,
    )
}

/// FINDING (BLOCKER for beta.2): a warning the person confirmed for the OLD Codex masks the same warning raised by the
/// NEW one. `standing_beta` trips only on `unconfirmed` warnings (`arming.rs` `standing_beta`, the `confirmed` filter
/// before TRIPPING), which was harmless in v0.6.26 because every version change turned a not-kept-on capability off;
/// with `Reacknowledge::Checked` it reaches the engine-change branch and stays ARMED although the automatic check of the
/// new version FAILED (or the new version's data says FAIL, or it failed here, or it is incompatible).
// Seat nufix: NUR-1 is fixed (`standing_beta` looks at the full warnings of the new version); this runs by default.
#[test]
fn a_warning_confirmed_for_the_old_codex_does_not_keep_it_on_when_the_new_one_trips_it() {
    let definition = definition();
    let measurement = rests_on_beta(&definition, false, false)[0];
    let gone: Results = [(measurement, AutoResult::Fail)].into_iter().collect();
    let failed: Table = [(measurement, (Verdict::Fail, NEW.to_owned()))]
        .into_iter()
        .collect();
    let compatible = view("COMPATIBLE", "local_checks_passed", &definition);
    let cases: Vec<(&str, Value, Table, Results, Vec<ArmingWarning>)> = vec![
        (
            "the automatic check of the new version found a call gone",
            compatible.clone(),
            Table::new(),
            gone,
            vec![ArmingWarning::AutoCheckFailed],
        ),
        (
            "the new version's measurement failed",
            compatible.clone(),
            failed,
            Results::new(),
            vec![ArmingWarning::MeasurementFailed],
        ),
        (
            "it failed here on the new version",
            view("FAILED_HERE", "x", &definition),
            Table::new(),
            Results::new(),
            vec![ArmingWarning::FailedHere],
        ),
        (
            "the new version is incompatible",
            view("INCOMPATIBLE", "x", &definition),
            Table::new(),
            Results::new(),
            vec![ArmingWarning::Incompatible],
        ),
    ];
    let mut wrong = Vec::new();
    for (name, found, table, results, confirmed) in cases {
        let row = row(&definition, confirmed);
        let standing = checked(&definition, &found, &table, &results, &row);
        if standing.state == ArmingState::Armed {
            wrong.push(format!("{name}: {standing:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "stays ON on the new Codex although what it rests on tripped there:\n{}",
        wrong.join("\n")
    );
}

/// FINDING (FIX): `reacknowledgement` answers `Checked` for the whole installation as soon as the record of the new
/// version holds ANY result (`arming.rs` `reacknowledgement`), and `Unmeasured` is not a tripping warning; so a
/// capability whose own measurements the check could not grade on the new version (`AutoResult::Unknown`) or did not
/// grade at all stays on - while `page.confirm.version` tells the person it turns off when the check "cannot be made".
#[test]
#[ignore = "NUR-4: fails today; run with --include-ignored"]
fn a_check_that_could_not_be_made_for_what_it_rests_on_does_not_keep_it_on() {
    let definition = definition();
    let rests = rests_on_beta(&definition, false, false);
    let measurement = rests[0];
    let compatible = view("COMPATIBLE", "local_checks_passed", &definition);
    let unknown: Results = rests
        .iter()
        .map(|each| (*each, AutoResult::Unknown))
        .collect();
    // A result for some other measurement only: the record is "this version with results" (Checked).
    let other = Measurement::ALL
        .iter()
        .copied()
        .find(|each| !rests.contains(each))
        .expect("a measurement the capability does not rest on");
    let elsewhere: Results = [(other, AutoResult::Pass)].into_iter().collect();
    let row = row(&definition, Vec::new());
    let mut wrong = Vec::new();
    for (name, results) in [
        ("graded unknown (could not be made)", unknown),
        ("not graded at all", elsewhere),
    ] {
        let standing = checked(&definition, &compatible, &Table::new(), &results, &row);
        if standing.state == ArmingState::Armed {
            wrong.push(format!("{name} ({measurement:?}): {standing:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "stays ON on the new Codex with nothing it rests on checked there:\n{}",
        wrong.join("\n")
    );
}

/// FINDING (NOTE): a record of the new version whose results hold no word the product reads (a damaged or a newer
/// file) is `Checked` too - nothing graded, kept on.
#[test]
#[ignore = "NUR-N3: fails today; run with --include-ignored"]
fn a_record_whose_results_say_nothing_readable_is_not_a_check() {
    let record = object(&[
        ("format", Value::from(crate::autocheck::FORMAT)),
        ("revision", Value::from(crate::autocheck::REVISION)),
        ("key", Value::Array(vec![Value::from("digest")])),
        ("tries", Value::from(1_i64)),
        ("tried_at", Value::Float(1_790_000_000.0 - 60.0)),
        ("engine", Value::from(NEW)),
        ("checked_at", Value::Float(1_790_000_000.0 - 30.0)),
        (
            "results",
            object(&[("no-such-measurement", Value::from("garbled"))]),
        ),
        ("gone", Value::Object(Map::new())),
    ]);
    assert_ne!(
        reacknowledgement(Some(&record), Some(NEW), 1_790_000_000.0),
        Reacknowledge::Checked
    );
}
