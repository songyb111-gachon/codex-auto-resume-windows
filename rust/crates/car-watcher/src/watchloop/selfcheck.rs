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
