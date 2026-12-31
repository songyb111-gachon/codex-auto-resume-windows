//! `control/prompts.py` (seat S7.3a): the Dashboard's prompt queue (v0.6.15-beta) - the queued prompts read, one
//! added, one cancelled, one held let go on, one still waiting edited, and the completed ones a person was shown
//! deleted from the list - with each prompt's pictures (v0.6.20, `images.rs`) and the steers History lists.

use std::path::Path;

use car_machine::domain::ids;
use car_machine::json::{Map, Str, Value};
use car_machine::pyval;

use super::context::Context;
use super::kit::{among, get, int, is, is_int, length, object, shown, text, with};
use super::resets::{
    LONG, Result, SHORT_LIMIT, arg, generation, on, refusal, refused, refused_here, stale,
    standing, state, switched_off, verdict,
};
use crate::images::{self, ImageError, MOST_BYTES, MOST_IMAGES};
use crate::state::Error;
use crate::state::prompts::{COMPLETED, PENDING, PER_CONVERSATION, PROMPTS_LIMIT, When};
use crate::state::sql::{Row, get as input};
use crate::vocabulary::{Measurement, PromptReason, PromptState, Refusal};

pub const CAPABILITY: &str = "prompt_queue";
pub const SHOWN: &[&str] = &[
    "prompt_id",
    "thread_id",
    "trigger",
    "at",
    "every",
    "occurrences",
    "sent_count",
    "until",
    "depends",
    "position",
    "state",
    "reason",
    "gate",
    "gate_reason",
    "created_at",
    "due_at",
    "sent_at",
    "finished_at",
    "while_running",
];

fn folder(runtime: &dyn Context) -> &Path {
    Path::new(&runtime.paths().advanced_dir)
}

/// `images.place(runtime.paths, prompt, chosen)` - a test's replacement of it where the advanced proxy installed one.
fn place(
    runtime: &dyn Context,
    prompt: &Value,
    chosen: &[String],
) -> std::result::Result<(), images::ImageError> {
    car_adv_store::proxy_only! {
        if let Some(result) = images::replaced_place(prompt, chosen) {
            return result;
        }
    }
    images::place(folder(runtime), &key(prompt), chosen)
}

fn placed(runtime: &dyn Context, prompt: &Value) -> bool {
    matches!(
        state(runtime, "placed_prompt").and_then(|s| s.placed_prompt(prompt)),
        Ok(true)
    )
}

/// A prompt id as `images.py` writes it (`%d`).
fn key(prompt: &Value) -> String {
    match prompt {
        Value::Int(number) => number.to_string(),
        other => crate::state::py::py_str(other),
    }
}

/// A text's own value, or "".
fn own_text(value: &Value) -> String {
    match value {
        Value::Str(text) => text.as_str().unwrap_or_default().to_owned(),
        _ => String::new(),
    }
}

fn pending(runtime: &dyn Context) -> Result<Vec<Row>> {
    state(runtime, "prompts")?.prompts(&Value::Null, &Value::Bool(true))
}

/// `counts(runtime)`: how many prompts are still to go, and the steers waiting for the watcher - counts only.
pub fn counts(runtime: &dyn Context) -> Map {
    let mut found = Map::new();
    let Ok(rows) = pending(runtime) else {
        return found;
    };
    if !rows.is_empty() {
        found.insert(Str::new("prompts"), int(rows.len() as i64));
        let due = rows.iter().filter(|row| due_message(row)).count();
        if due > 0 {
            found.insert("due_prompts".into(), int(due as i64));
        }
        // Pending refreshes on a changed badge. Keep the text and paths out of it.
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        use std::hash::{Hash, Hasher};
        for row in &rows {
            for field in SHOWN.iter().copied().chain(["record_state", "withdraw"]) {
                format!("{:?}", input(row, field)).hash(&mut hash);
            }
            if let Some(at) = crate::state::prompts::retry_at(row) {
                at.to_bits().hash(&mut hash);
            }
        }
        found.insert(
            Str::new("prompt_revision"),
            int((hash.finish() & 0x7fff_ffff) as i64),
        );
    }
    let steers = super::steer::waiting(runtime);
    if steers != 0 {
        found.insert(Str::new("steers_waiting"), int(steers));
    }
    found
}

/// `words_limit(runtime)`.
pub fn words_limit(runtime: &dyn Context) -> Result<usize> {
    Ok(if on(runtime, LONG)? {
        car_policy::classify::continuation::prompt_limit()
    } else {
        SHORT_LIMIT
    })
}

/// `copies.of(paths, prompt)` as the list shows it.
fn copies_of(runtime: &dyn Context, prompt: &Value) -> Value {
    Value::Array(
        images::of(folder(runtime), &key(prompt))
            .into_iter()
            .map(|(id, path)| object(vec![("id", text(&id)), ("path", text(&path))]))
            .collect(),
    )
}

/// `view(runtime)`: advanced-prompts.
pub fn view(runtime: &dyn Context) -> Result<Value> {
    let read = || -> Result<(Vec<Row>, Value)> {
        let rows = state(runtime, "prompts")?.prompts(&Value::Null, &Value::Null)?;
        Ok((rows, generation(runtime)?))
    };
    let Ok((rows, generation)) = read() else {
        return Ok(refusal(Refusal::StateUnavailable));
    };
    let now = runtime.now();
    let mut shown_rows = Vec::new();
    for row in &rows {
        let state = get(row, "state");
        let pending = among(
            &state,
            &[
                PromptState::Waiting.as_str(),
                PromptState::Ready.as_str(),
                PromptState::Held.as_str(),
            ],
        );
        if !pending
            && super::kit::or_zero(&get(row, "finished_at"))
                .is_some_and(|at| at < now - 30.0 * 86400.0)
        {
            continue;
        }
        let mut item = prompt_fields(row);
        if pending
            && !crate::state::prompts::matches_home(row, || super::resets::codex_home(runtime).ok())
        {
            item.insert("gate_reason".into(), text("other_home"));
            // What Cancel could not take back is said before where it is.
            if !is(&get(row, "reason"), PromptReason::WithdrawRefused.as_str()) {
                item.insert("reason".into(), text("other_home"));
            }
            item.insert("reason_key".into(), text("homes.state.other_home"));
            // No try is made from here, whatever time the last one left.
            item.shift_remove("retry_at");
        }
        item.insert(Str::new("words"), get(row, "words"));
        let in_flight = is(&get(row, "record_state"), "in_flight");
        let sent = !matches!(get(row, "sent_at"), Value::Null);
        item.insert(Str::new("in_codex"), Value::Bool(in_flight && sent));
        item.insert(Str::new("being_sent"), Value::Bool(in_flight && !sent));
        item.insert(
            Str::new("completed"),
            Value::Bool(
                is(&state, PromptState::Done.as_str()) && among(&get(row, "reason"), COMPLETED),
            ),
        );
        if among(&state, PENDING) {
            item.insert(
                Str::new("images"),
                copies_of(runtime, input(row, "prompt_id")),
            );
        }
        shown_rows.push(Value::Object(item));
    }
    let (unproven, after_turn_failed, local) = after_turn(runtime);
    let steers = super::steer::rows(runtime);
    let limit = words_limit(runtime)?;
    let unavailable = images_failed(runtime);
    let pending_ids: Vec<String> = rows
        .iter()
        .filter(|row| among(&get(row, "state"), PENDING))
        .map(|row| key(input(row, "prompt_id")))
        .collect();
    let (count, size) = images::kept(folder(runtime), &pending_ids);
    let mut pairs = vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("generation", generation),
        ("prompts", Value::Array(shown_rows)),
        ("after_turn_unproven", Value::Bool(unproven)),
        ("after_turn_failed", Value::Bool(after_turn_failed)),
    ];
    // beta.2 (seat nt-c): what this PC has seen of After this turn on the Codex in force, only where it has seen any.
    if let Some(local) = local {
        pairs.push(("after_turn_local", local));
    }
    pairs.extend([
        ("steers", Value::Array(steers)),
        (
            "limits",
            object(vec![
                ("prompts", int(PROMPTS_LIMIT as i64)),
                ("per_conversation", int(PER_CONVERSATION as i64)),
                ("words", int(limit as i64)),
                ("occurrences", int(30)),
                ("days", int(30)),
                ("images", int(MOST_IMAGES as i64)),
                ("image_bytes", int(MOST_BYTES as i64)),
            ]),
        ),
        ("images_unavailable", Value::Bool(unavailable)),
        (
            "images_kept",
            object(vec![("count", int(count)), ("bytes", int(size as i64))]),
        ),
    ]);
    Ok(object(pairs))
}

/// The card's After this turn mark: (unproven, failed, what this PC has seen). v0.6.26's words from `verdict(MT)` - a
/// FAIL made on any Codex is "failed" - in every world that keeps no local evidence and where the evidence cannot be
/// read. Where it is kept (v0.6.27 beta.2, seat nt-c; NARROW-TRY-DESIGN 2.3 "PQ", Q-B): only a FAIL made on the Codex
/// in force is "failed", and on a Codex MT has not settled, `{"engine", "worked", "unknown"}` of the messages that went
/// by Codex's queue there, once any has ended either way.
fn after_turn(runtime: &dyn Context) -> (bool, bool, Option<Value>) {
    use crate::proof::{Route, Standing};
    if let Some(here) = runtime.arming().local_standing(Measurement::Mt)
        && here.seen.is_some()
    {
        let failed = here.standing == Standing::FailHere;
        let unproven = here.standing != Standing::Pass;
        let local = here
            .record(Route::PromptQueueAfterTurn)
            .filter(|_| unproven && !failed)
            .filter(|record| record.verified + record.unknown > 0)
            .map(|record| {
                object(vec![
                    ("engine", text(&record.engine)),
                    ("worked", int(record.verified)),
                    ("unknown", int(record.unknown)),
                ])
            });
        return (unproven, failed, local);
    }
    match runtime.arming().verdict(Measurement::Mt.as_str()) {
        Ok(found) => (found != Some("pass"), found == Some("fail"), None),
        Err(_) => (true, false, None),
    }
}

/// `_images_failed(runtime)`: MIMG failed on the Codex in force.
fn images_failed(runtime: &dyn Context) -> bool {
    verdict(runtime, Measurement::Mimg) == Some("fail")
}

/// `sweep(runtime)`: every copy whose prompt is no longer still to go removed.
pub fn sweep(runtime: &dyn Context) {
    let Ok(rows) = pending(runtime) else {
        return;
    };
    let pending: Vec<String> = rows
        .iter()
        .map(|row| key(input(row, "prompt_id")))
        .collect();
    runtime.state().sweep_images(&pending);
}

/// What `_staged` made: the opaque ids chosen and the copies this made, or the refusal's word.
type Staged = std::result::Result<(Vec<String>, Vec<String>), String>;

/// `_staged(runtime, images, prompt=None)`: the opaque ids of the pictures `images` names, each new file read and
/// copied as a save's copy, each kept one checked to be `prompt`'s; or the refusal, every copy this made removed.
fn staged(runtime: &dyn Context, asked: &Value, prompt: Option<&Value>) -> Result<Staged> {
    let Value::Array(asked) = asked else {
        return Ok(Err(Refusal::InvalidRequest.as_str().into()));
    };
    if asked.len() > MOST_IMAGES {
        return Ok(Err(Refusal::ImagesFull.as_str().into()));
    }
    if !asked.is_empty() && images_failed(runtime) {
        return Ok(Err(Refusal::ImagesUnavailable.as_str().into()));
    }
    let own: Vec<String> = match prompt {
        Some(prompt) => images::of(folder(runtime), &key(prompt))
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        None => Vec::new(),
    };
    let (mut made, mut chosen): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for image in asked {
        let Value::Object(map) = image else {
            images::drop_staged(folder(runtime), &made);
            return Ok(Err(Refusal::InvalidRequest.as_str().into()));
        };
        if map.len() != 1 || !(map.contains_key("id") || map.contains_key("path")) {
            images::drop_staged(folder(runtime), &made);
            return Ok(Err(Refusal::InvalidRequest.as_str().into()));
        }
        if let Some(id) = map.get("id") {
            // The audit's F20 (seat fixb): an id that is a list or a dict is refused as any other wrong id is
            // (invalid_request, the copies made so far removed); the reference's `in` raised TypeError (unhashable)
            // out of the bridge and left the copies behind.
            if matches!(id, Value::Array(_) | Value::Object(_)) {
                images::drop_staged(folder(runtime), &made);
                return Ok(Err(Refusal::InvalidRequest.as_str().into()));
            }
            let named = own_text(id);
            let known = matches!(id, Value::Str(_)) && own.iter().any(|own| own == &named);
            let again = matches!(id, Value::Str(_)) && chosen.iter().any(|seen| seen == &named);
            if !known || again {
                images::drop_staged(folder(runtime), &made);
                return Ok(Err(Refusal::InvalidRequest.as_str().into()));
            }
            chosen.push(named);
            continue;
        }
        let read = match input(map, "path") {
            Value::Str(path) => match path.as_str() {
                Some(path) => images::read(path),
                None => Err(ImageError::Refused("image_refused")),
            },
            _ => Err(ImageError::Refused("image_refused")),
        };
        let copied = read.and_then(|(data, ext)| {
            images::stage(folder(runtime), runtime.state().tokens.as_ref(), &data, ext)
        });
        match copied {
            Ok(copy) => {
                made.push(copy.clone());
                chosen.push(copy);
            }
            Err(ImageError::Refused(word)) => {
                images::drop_staged(folder(runtime), &made);
                return Ok(Err(word.into()));
            }
            Err(ImageError::Os(_)) => {
                images::drop_staged(folder(runtime), &made);
                return Ok(Err(Refusal::StateUnavailable.as_str().into()));
            }
        }
    }
    Ok(Ok((chosen, made)))
}

fn schedule(argument: &Map) -> When {
    let while_running = input(argument, "while_running");
    When {
        at: arg(argument, "at"),
        every: arg(argument, "every"),
        occurrences: argument.get("occurrences").cloned().unwrap_or(int(1)),
        depends: Value::Bool(matches!(input(argument, "depends"), Value::Bool(true))),
        while_running: if pyval::truthy(while_running) {
            while_running.clone()
        } else {
            text("queue")
        },
        ..When::default()
    }
}

/// `except Refused as refused: ... except Exception: ...`, after `copies.drop(paths, made)`.
fn write_refusal(runtime: &dyn Context, error: Error) -> Value {
    if error.class() == "Refused" {
        refused(error.word().unwrap_or_default(), Some(runtime))
    } else {
        refused_here(super::kit::unwritten(&error), runtime)
    }
}

/// `add(runtime, argument)`: advanced-prompt-add.
pub fn add(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    if stale(runtime, input(argument, "generation")) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let (thread, words) = (input(argument, "thread_id"), input(argument, "words"));
    if !ids::is_uuid(thread) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    if !standing(runtime, CAPABILITY)? {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    if switched_off(runtime, thread) {
        return Ok(refused_here(Refusal::ConversationOff, runtime));
    }
    if car_policy::classify::continuation::validate_prompt(words).is_err()
        || length(words) > words_limit(runtime)?
    {
        return Ok(refused_here(Refusal::PromptRefused, runtime));
    }
    let home = super::resets::codex_home(runtime)?;
    let empty = Value::Array(Vec::new());
    let asked = argument.get("images").unwrap_or(&empty);
    let (chosen, made) = match staged(runtime, asked, None)? {
        Ok(found) => found,
        Err(word) => return Ok(refused(&word, Some(runtime))),
    };
    let when = When {
        home: text(&home),
        held: Value::Bool(!chosen.is_empty()),
        request: arg(argument, "request_id"),
        pictures: Value::Array(chosen.iter().map(|id| text(id)).collect()),
        ..schedule(argument)
    };
    let prompt = match state(runtime, "add_prompt")
        .and_then(|s| s.add_prompt(thread, words, input(argument, "trigger"), &when))
    {
        Ok(prompt) => int(prompt),
        Err(error) => {
            images::drop_staged(folder(runtime), &made);
            return Ok(write_refusal(runtime, error));
        }
    };
    if !chosen.is_empty() {
        if place(runtime, &prompt, &chosen).is_err() {
            let at = Value::Float(runtime.now());
            let _ = cancel_at(runtime, &prompt, &at);
            images::drop_staged(folder(runtime), &made);
            sweep(runtime);
            return Ok(refused_here(Refusal::StateUnavailable, runtime));
        }
        if !placed(runtime, &prompt) {
            return Ok(refused_here(Refusal::StateUnavailable, runtime));
        }
    }
    sweep(runtime);
    Ok(with(
        view(runtime)?,
        vec![("done", Value::Bool(true)), ("prompt", prompt)],
    ))
}

fn cancel_at(runtime: &dyn Context, prompt: &Value, at: &Value) -> Result<&'static str> {
    state(runtime, "cancel_prompt")?
        .cancel_prompt_in(prompt, at, || super::resets::codex_home(runtime).ok())
}

/// `cancel(runtime, prompt, generation)`: advanced-prompt-cancel.
pub fn cancel(runtime: &dyn Context, prompt: &Value, asked: &Value) -> Result<Value> {
    if stale(runtime, asked) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    if !is_int(prompt) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    let at = Value::Float(runtime.now());
    let how = match cancel_at(runtime, prompt, &at) {
        Ok(how) => text(how),
        Err(error) => return Ok(write_refusal(runtime, error)),
    };
    sweep(runtime);
    Ok(with(
        view(runtime)?,
        vec![("done", Value::Bool(true)), ("cancelled", how)],
    ))
}

/// `go_on(runtime, prompt, generation)`: advanced-prompt-go-on.
pub fn go_on(runtime: &dyn Context, prompt: &Value, asked: &Value) -> Result<Value> {
    if stale(runtime, asked) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    if !is_int(prompt) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    let at = Value::Float(runtime.now());
    match state(runtime, "go_on_prompt").and_then(|s| s.go_on_prompt(prompt, &at)) {
        Ok(true) => {}
        Ok(false) => return Ok(refused_here(Refusal::InvalidRequest, runtime)),
        Err(_) => return Ok(refused_here(Refusal::StateUnavailable, runtime)),
    }
    Ok(with(view(runtime)?, vec![("done", Value::Bool(true))]))
}

/// `edit(runtime, argument)`: advanced-prompt-edit.
pub fn edit(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    let asked_generation = input(argument, "generation");
    if stale(runtime, asked_generation) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let (prompt, words) = (input(argument, "prompt"), input(argument, "words"));
    if !is_int(prompt) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    if !standing(runtime, CAPABILITY)? {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    let row = match state(runtime, "prompt").and_then(|s| s.prompt(prompt)) {
        Ok(Some(row)) => row,
        Ok(None) => return Ok(refused_here(Refusal::InvalidRequest, runtime)),
        Err(_) => return Ok(refused_here(Refusal::StateUnavailable, runtime)),
    };
    if switched_off(runtime, input(&row, "thread_id")) {
        return Ok(refused_here(Refusal::ConversationOff, runtime));
    }
    if car_policy::classify::continuation::validate_prompt(words).is_err()
        || length(words) > words_limit(runtime)?
    {
        return Ok(refused_here(Refusal::PromptRefused, runtime));
    }
    let (mut chosen, mut made) = (None, Vec::new());
    // A message whose earlier save stopped before its pictures were in place has none to keep unsaid.
    if is(input(&row, "state"), PromptState::Held.as_str()) {
        chosen = Some(Vec::new());
    }
    if let Some(images) = argument.get("images") {
        match staged(runtime, images, Some(prompt))? {
            Ok((ids, copies)) => {
                chosen = Some(ids);
                made = copies;
            }
            Err(word) => return Ok(refused(&word, Some(runtime))),
        }
    }
    let mut when = schedule(argument);
    when.now = Value::Float(runtime.now());
    when.held = Value::Bool(chosen.is_some());
    when.revision = arg(argument, "revision");
    if let Some(ids) = &chosen {
        when.pictures = Value::Array(ids.iter().map(|id| text(id)).collect());
    }
    let name = key(prompt);
    let copies = images::of(folder(runtime), &name);
    let Ok(kept) = runtime.state().pictures_kept(prompt) else {
        images::drop_staged(folder(runtime), &made);
        return Ok(refused_here(Refusal::StateUnavailable, runtime));
    };
    let edited = state(runtime, "edit_prompt").and_then(|s| {
        s.edit_prompt(
            prompt,
            asked_generation,
            words,
            input(argument, "trigger"),
            &when,
        )
    });
    if let Err(error) = edited {
        images::drop_staged(folder(runtime), &made);
        return Ok(write_refusal(runtime, error));
    }
    if let Some(chosen) = chosen {
        let placed = place(runtime, prompt, &chosen).is_ok() && placed(runtime, prompt);
        if !placed {
            // Said to have failed: the message is the old one again, whole. Where it cannot be, it stays held, sent by
            // nobody, until it is edited once more or cancelled.
            images::drop_staged(folder(runtime), &made);
            if images::restore(folder(runtime), &name, &copies) {
                let _ = runtime.state().undo_edit(&row, &kept);
            }
            return Ok(refused_here(Refusal::StateUnavailable, runtime));
        }
    }
    Ok(with(
        view(runtime)?,
        vec![("done", Value::Bool(true)), ("prompt", prompt.clone())],
    ))
}

/// `clear_done(runtime, argument)`: advanced-prompts-clear-done.
pub fn clear_done(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    let asked_generation = input(argument, "generation");
    if stale(runtime, asked_generation) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let cleared = match state(runtime, "clear_done")
        .and_then(|s| s.clear_done(input(argument, "prompts"), asked_generation))
    {
        Ok(cleared) => cleared,
        Err(error) => return Ok(write_refusal(runtime, error)),
    };
    sweep(runtime);
    Ok(with(
        view(runtime)?,
        vec![
            ("done", Value::Bool(true)),
            ("deleted", get(&cleared, "deleted")),
            ("skipped", get(&cleared, "skipped")),
        ],
    ))
}

fn prompt_fields(row: &Row) -> Row {
    let mut fields = shown(row, SHOWN);
    if let Some(at) = crate::state::prompts::retry_at(row) {
        fields.insert("retry_at".into(), crate::state::sql::float(at));
    }
    fields
}

#[test]
fn due_message_older_reader_keeps_every_known_field() {
    let mut row = Row::from_iter([
        ("state".into(), text("ready")),
        ("prompt_id".into(), int(7)),
    ]);
    let legacy = prompt_fields(&row);
    assert!(!legacy.contains_key("retry_at"));
    row.insert("retry_at".into(), Value::Float(600.));
    let newer = prompt_fields(&row);
    assert_eq!(newer.get("retry_at"), Some(&Value::Float(600.)));
    assert_eq!(shown(&newer, SHOWN), legacy);
}

// The scheduler makes an occurrence ready when its trigger is met. An
// after-turn message can have an old due_at while the turn is still running.
fn due_message(row: &Row) -> bool {
    is(input(row, "state"), PromptState::Ready.as_str())
        && is(input(row, "record_state"), "waiting")
}

#[test]
fn due_message_excludes_future_held_and_in_flight() {
    for (state, record, expected) in [
        ("waiting", "", false),
        ("held", "waiting", false),
        ("ready", "in_flight", false),
        ("ready", "waiting", true),
    ] {
        assert_eq!(
            due_message(&Row::from_iter([
                ("state".into(), text(state)),
                ("record_state".into(), text(record))
            ])),
            expected
        );
    }
}
