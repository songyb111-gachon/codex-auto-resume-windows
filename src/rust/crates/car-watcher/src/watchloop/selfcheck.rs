//! The loop's self-check between ticks and the layout it says (`_self_check`, `_layout_said`).

use super::*;

/// `_self_check(store, engine, started)`: one tick of the watcher's judge of its own looks, and what it says written
/// beside the heartbeat, only when that changed.
pub(super) fn self_check(
    world: &mut dyn World,
    state: &mut Loop,
    store: &Store,
    mut engine: Option<&mut Box<dyn TickEngine>>,
    started: f64,
) {
    let mut judge = state.judge.take().unwrap_or_default();
    let now = world.now();
    let looked = guarded(|| {
        let missing = engine.is_none() && world.settings_good();
        let unreadable = engine
            .as_deref()
            .is_some_and(|engine| engine.detection_failed() == Some(true));
        let runs = if missing || unreadable {
            world.app_runs() == Some(true)
        } else {
            false
        };
        let mut facts = BTreeMap::new();
        facts.insert("engine_missing", missing);
        facts.insert("history_unreadable", unreadable);
        judge.tick(runs, &facts);
        match &mut engine {
            None => judge.look(now, false, &BTreeMap::new()),
            Some(engine) => {
                if now - state.judged_at >= impossible::LOOK_EVERY_SECONDS || now < state.judged_at
                {
                    state.judged_at = now;
                    let (runs, facts) = world.recovery_facts(store, &mut ***engine)?;
                    judge.look(now, runs == Some(true), &facts);
                    state.unknown_error = unknown_errors(&mut ***engine, now, &state.unknown_error);
                    state.unknown_label = unknown_labels(&mut ***engine, now, &state.unknown_label);
                }
            }
        }
        Ok(())
    });
    if let Err(failed) = looked {
        world.record_failure("the self-check", &failed);
        judge.look(now, false, &BTreeMap::new());
    }
    let (untested, updated, engine_word) = match guarded(|| layout_said(world)) {
        Ok(found) => found,
        Err(failed) => {
            world.record_failure("the self-check", &failed);
            (Value::Null, Value::Null, Value::Null)
        }
    };
    let word = judge.word(now).map_or(Value::Null, Value::from);
    state.judge = Some(judge);
    let label = labelled(
        &state.unknown_label,
        &engine_word,
        world.edition_badge().is_some(),
    );
    told_label(world, state, &label);
    let Ok(written) = car_machine::domain::public::self_check_note_with_label(
        &Value::Float(started),
        &word,
        &state.unknown_error,
        &untested,
        &updated,
        &label,
    ) else {
        return;
    };
    if state
        .self_check_written
        .as_ref()
        .is_some_and(|before| car_machine::pyval::eq(before, &written))
    {
        return;
    }
    match world.write_self_check(&written) {
        Ok(()) => {
            state.self_check_written = Some(written.clone());
            if let Value::Object(map) = &written
                && let Some(blocked) = map.get("blocked")
                && !matches!(blocked, Value::Null)
            {
                world.info(&format!(
                    "self-check: {}",
                    car_machine::pytext::py_str(blocked)
                ));
            }
        }
        Err(failed) => world.record_failure("writing the self-check", &failed),
    }
}

/// `_layout_said()`: (Codex's version where the app runs in a layout this version has not been tested on, the
/// version of this product it was updated from where no look since has paired a server), each None; and, v0.6.27
/// beta.2, the Codex engine's version as the same look says it (the engine a label was seen on), or null.
fn layout_said(world: &mut dyn World) -> Res<(Value, Value, Value)> {
    let kept = world.layout()?;
    let Value::Object(kept) = kept else {
        return Ok((Value::Null, Value::Null, Value::Null));
    };
    let engine = car_machine::domain::public::version_word(
        kept.get("engine_version").unwrap_or(&Value::Null),
    )
    .map_or(Value::Null, Value::from);
    let found = match kept.get("layout") {
        Some(Value::Object(found)) => found.clone(),
        _ => Map::new(),
    };
    // `type(found.get(name)) is int and found[name] > 0`: a bool is not an int here.
    let app_open = ["mains", "helpers"]
        .iter()
        .any(|name| match found.get(*name) {
            Some(count @ Value::Int(_)) => {
                car_machine::pyval::greater(count, &Value::from(0)).unwrap_or(false)
            }
            _ => false,
        });
    let untested = if app_open && matches!(kept.get("catalogued"), Some(Value::Bool(false))) {
        car_machine::domain::public::version_word(kept.get("app_version").unwrap_or(&Value::Null))
            .or_else(|| {
                car_machine::domain::public::version_word(
                    kept.get("engine_version").unwrap_or(&Value::Null),
                )
            })
            .map_or(Value::Null, Value::from)
    } else {
        Value::Null
    };
    let updated = if matches!(kept.get("unpaired_after_update"), Some(Value::Bool(true))) {
        kept.get("updated_from").cloned().unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let text = |value: Value| match value {
        Value::Str(_) => value,
        _ => Value::Null,
    };
    Ok((text(untested), text(updated), engine))
}

/// NU5 (v0.6.27 beta.2): `_unknown_labels(engine, now)`: the newest label of Codex's (a `thread_source` or an
/// originator) that no list of this version knows, among the conversations passed over for their kind in the last day,
/// with how many conversations carry it - `{kind, word, count}` - or null. A look that fails keeps what was kept.
fn unknown_labels(engine: &mut dyn TickEngine, now: f64, kept: &Value) -> Value {
    let Ok(rows) = guarded(|| engine.passed_over((now - 86_400.0).max(0.0))) else {
        return kept.clone();
    };
    car_codex::unknown::newest(&rows)
        .map_or(Value::Null, |counted| car_codex::unknown::cell(&counted))
}

/// NU5: the note's `unknown_label` - the count's `{kind, word, count}` with the Codex version it was seen on and whether
/// the edition has a way to take such a conversation up - or null.
fn labelled(counted: &Value, engine: &Value, pointer: bool) -> Value {
    let Value::Object(cell) = counted else {
        return Value::Null;
    };
    let mut label = cell.clone();
    label.insert("engine".into(), engine.clone());
    label.insert("pointer".into(), Value::Bool(pointer));
    Value::Object(label)
}

/// How many labels' notices a watcher remembers (the plug's notices are held to 64 as well).
const TOLD_LABELS: usize = 64;

/// NU5: one notice per Codex version and label, in this watcher's life: told the first time the label is seen on that
/// engine, never again while it lasts however its count moves.
fn told_label(world: &mut dyn World, state: &mut Loop, label: &Value) {
    let Value::Object(cell) = label else {
        return;
    };
    let word = |name: &str| match cell.get(name) {
        Some(Value::Str(text)) => text.as_str().unwrap_or_default().to_owned(),
        _ => String::new(),
    };
    let key = format!("{}|{}|{}", word("engine"), word("kind"), word("word"));
    if state.told_labels.contains(&key) {
        return;
    }
    state.told_labels.push(key);
    while state.told_labels.len() > TOLD_LABELS {
        state.told_labels.remove(0);
    }
    if let Err(failed) = world.watcher_notice("unknown_label", cell.clone(), false) {
        world.record_failure("the unknown-label notice", &failed);
    }
}

/// `_unknown_errors(engine, now)`: the newest error code Codex reported in the last day that this version does not
/// know, with how many of the latest turns failed with it, or None.
fn unknown_errors(engine: &mut dyn TickEngine, now: f64, kept: &Value) -> Value {
    let Ok(read) = guarded(|| engine.latest_failures((now - 86_400.0).max(0.0))) else {
        return kept.clone();
    };
    let mut found: Vec<(Value, Value)> = Vec::new();
    for entry in &read {
        let Ok(code) = car_policy::classify::failures::unknown_code(entry) else {
            continue;
        };
        if matches!(code, Value::Null) {
            continue;
        }
        let at = match entry {
            Value::Object(map) => map.get("completed_at").cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let at = if car_machine::pyval::truthy(&at) {
            at
        } else {
            Value::from(0)
        };
        found.push((at, code));
    }
    if found.is_empty() {
        return Value::Null;
    }
    // max(found): by time, then by code.
    let mut newest = 0;
    for (index, each) in found.iter().enumerate().skip(1) {
        let best = &found[newest];
        let later = car_machine::pyval::greater(&each.0, &best.0).unwrap_or(false)
            || (car_machine::pyval::eq(&each.0, &best.0)
                && car_machine::pyval::greater(&each.1, &best.1).unwrap_or(false));
        if later {
            newest = index;
        }
    }
    let code = found[newest].1.clone();
    let count = found
        .iter()
        .filter(|(_, each)| car_machine::pyval::eq(each, &code))
        .count();
    let mut map = Map::new();
    map.insert("code".into(), code);
    map.insert("count".into(), Value::from(count as i64));
    Value::Object(map)
}

#[cfg(test)]
mod nu5_tests {
    use super::*;

    fn counted() -> Value {
        let mut cell = Map::new();
        cell.insert("kind".into(), Value::from("thread_source"));
        cell.insert("word".into(), Value::from("brand_new"));
        cell.insert("count".into(), Value::from(3_i64));
        Value::Object(cell)
    }

    #[test]
    fn nu5_a_counted_label_carries_its_engine_and_the_editions_pointer() {
        let said = labelled(&counted(), &Value::from("26.1.2"), true);
        let Value::Object(cell) = said else {
            panic!("a counted label is an object");
        };
        assert_eq!(cell.get("kind"), Some(&Value::from("thread_source")));
        assert_eq!(cell.get("word"), Some(&Value::from("brand_new")));
        assert_eq!(cell.get("count"), Some(&Value::from(3_i64)));
        assert_eq!(cell.get("engine"), Some(&Value::from("26.1.2")));
        assert_eq!(cell.get("pointer"), Some(&Value::Bool(true)));
        let plain = labelled(&counted(), &Value::Null, false);
        let Value::Object(cell) = plain else {
            panic!("a counted label is an object");
        };
        assert_eq!(cell.get("engine"), Some(&Value::Null));
        assert_eq!(cell.get("pointer"), Some(&Value::Bool(false)));
    }

    #[test]
    fn nu5_nothing_counted_is_no_label() {
        assert_eq!(
            labelled(&Value::Null, &Value::from("26.1.2"), true),
            Value::Null
        );
    }
}
