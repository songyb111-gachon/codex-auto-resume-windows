//! Diagnostics' `local_proof` (v0.6.27 beta.6, seat localproof; NARROW-TRY-DESIGN section 3: "Diagnostics: one
//! `local_proof` row per capability; the export carries the counts"): the rows the status carries to the Dashboard's
//! Diagnostics page (src/advanced/gui/AdvancedLocalProof.cs) and the export carries to a report, made from the local evidence
//! store (`engine::localproof`) without adding to it. Kept apart from the store and from `surfaces.rs`, whose lengths
//! may only shrink (I15).

use car_machine::json::{Map, Str, Value};

use super::localproof::{
    Outcome, Proofs, RECORDING, ROUTES, Record, Route, RouteDef, decide, standing,
};
use crate::jsonx::{int, maybe_text, object, text};
use crate::measured::Table;
use crate::runtime::Runtime;

/// What Diagnostics adds to the status and the export in the v0.6.27 betas, in this order: goal continuation's tries
/// (`goal_tries`, `Arming::goal_tries_view`: only where a try was ever made, or the record is refused) and what this PC
/// proved of each narrowed capability (`local_proof`, `Arming::local_proof_view`: only where something was ever seen, or
/// the record cannot be read). Every other world's status and export stay v0.6.26's.
pub fn beta_rows(runtime: &Runtime) -> Map {
    let mut shown = Map::new();
    if let Some(tries) = runtime.arming().goal_tries_view() {
        shown.insert(Str::new("goal_tries"), tries);
    }
    if let Some(proved) = runtime.arming().local_proof_view() {
        shown.insert(Str::new("local_proof"), proved);
    }
    shown
}

/// Diagnostics' `local_proof` (v0.6.27 beta.6, seat localproof; NARROW-TRY-DESIGN section 3: "Diagnostics: one
/// `local_proof` row per capability; the export carries the counts"): what this PC proved of each narrowed capability on
/// the Codex in force, as the status carries it to the Dashboard's Diagnostics page and the export carries it to a
/// report - `{"engine", "readable", "capabilities": [{"capability", "route", "measurement", "standing", "wide", "because",
/// "verified", "contradicted", "unknown", "last", "last_at"}]}`, one entry per recording capability in [`ROUTES`]' order.
///
/// * None where nothing was ever seen - a readable file with no record on any engine - so the status and the export
///   of an installation that never took one of these routes are v0.6.26's key for key (and every reference world,
///   which keeps no evidence, never asks).
/// * `proofs` None (the file is there but cannot be read): `readable` false and no entries - nothing it holds can be
///   told, and every evidence-gated route is narrow.
/// * A capability `offered` does not let out (hidden in this build) has no entry: Diagnostics never names a capability
///   the Advanced page does not list.
/// * Goal continuation's Goal channel keeps its tries in `goaltries.json`, which has a card of its own on Diagnostics
///   (`goal_tries`); it has an entry here only if this file ever holds a record of it on the engine in force.
/// * A route nothing records ([`RECORDING`] does not name it: the account switch, parallel workers) has no entry: its
///   counts would say "none yet" however often it worked (seat b6fix, "hide what cannot work").
/// * Every recording capability has its entry whether or not it was used on this engine: its counts nought and `last`
///   null are "none yet", which a live check reads as plainly as a count.
///
/// Content-free, as the statement's field: an engine's version, capability and route names, counts, words and a time.
pub fn diagnostics_field(
    engine: Option<&str>,
    table: &Table,
    proofs: Option<&Proofs>,
    offered: &dyn Fn(&str) -> bool,
) -> Option<Value> {
    if proofs.is_some_and(|proofs| proofs.records.is_empty()) {
        return None;
    }
    let shown_routes: Vec<&RouteDef> = ROUTES
        .iter()
        .filter(|def| {
            offered(def.capability)
                && (RECORDING.contains(&def.route) || def.route == Route::GoalChannel)
        })
        .collect();
    if shown_routes.is_empty() {
        return None;
    }
    let record_of = |route: Route| {
        engine.and_then(|engine| proofs.and_then(|proofs| proofs.record(route, engine)))
    };
    let entries: Vec<Value> = match proofs {
        None => Vec::new(),
        Some(_) => shown_routes
            .iter()
            .filter(|def| def.route != Route::GoalChannel || record_of(def.route).is_some())
            .map(|def| {
                let standing = standing(def.measurement, engine, table);
                let record = record_of(def.route);
                let decision = decide(def.route, standing, engine, record, true);
                let count = |pick: fn(&Record) -> i64| int(record.map_or(0, pick));
                object([
                    ("capability", text(def.capability)),
                    ("route", text(def.name)),
                    ("measurement", text(def.measurement.as_str())),
                    ("standing", text(standing.as_str())),
                    ("wide", Value::Bool(decision.wide)),
                    ("because", text(decision.because.as_str())),
                    ("verified", count(|record| record.verified)),
                    ("contradicted", count(|record| record.contradicted)),
                    ("unknown", count(|record| record.unknown)),
                    (
                        "last",
                        maybe_text(record.and_then(|record| record.last.map(Outcome::as_str))),
                    ),
                    (
                        "last_at",
                        record
                            .and_then(|record| record.last_at)
                            .map_or(Value::Null, Value::Float),
                    ),
                ])
            })
            .collect(),
    };
    Some(object([
        ("engine", maybe_text(engine)),
        ("readable", Value::Bool(proofs.is_some())),
        ("capabilities", Value::Array(entries)),
    ]))
}

#[cfg(test)]
#[path = "localproof_diag_tests.rs"]
mod tests;
