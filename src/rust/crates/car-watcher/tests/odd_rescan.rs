//! Rescan's judge over cells nobody writes: every field of a waiting record, of the records of its conversation and of
//! what the readers answer, and each question refused. The verdicts and the questions asked were written down before
//! the fields got types (data/odd_rescan.txt).
use car_machine::json::{self, Map, Value};
use car_watcher::fail::{Fault, Res};
use car_watcher::rescan::{RescanEngine, judge, persons, proofs};

#[path = "support/odd_cells.rs"]
mod cells;
#[path = "support/written.rs"]
mod written;

fn compact(value: &Value) -> String {
    json::to_string(value, &json::Options::new().separators(",", ":")).unwrap()
}

struct Script {
    answers: Map,
    asked: Vec<String>,
}

impl Script {
    fn answer(&mut self, name: &str, about: &[&Value]) -> Res<Value> {
        let about: Vec<String> = about.iter().map(|each| compact(each)).collect();
        self.asked.push(format!("{name}({})", about.join(",")));
        // A second look at a turn is of the person's, where the script tells them apart.
        let second = format!("{name} again");
        let again = self
            .asked
            .iter()
            .filter(|each| each.starts_with(&format!("{name}(")))
            .count()
            > 1;
        let found = again
            .then(|| self.answers.get(second.as_str()))
            .flatten()
            .or_else(|| self.answers.get(name))
            .cloned()
            .unwrap_or(Value::Null);
        match &found {
            Value::Str(word) if word.as_str() == Some("refused") => {
                Err(Fault::named("OSError", "gone"))
            }
            Value::Str(word) if word.as_str() == Some("broken") => panic!("broken reader"),
            _ => Ok(found),
        }
    }
    fn yes(&mut self, name: &str, about: &[&Value]) -> Res<bool> {
        Ok(self.answer(name, about)? == Value::Bool(true))
    }
}

impl RescanEngine for Script {
    fn proof(&mut self, _: &Map) -> Res<Value> {
        self.answer("proof", &[])
    }
    fn turn_observation(&mut self, thread: &Value, turn: &Value, proof: &Value) -> Res<Value> {
        self.answer("seen", &[thread, turn, proof])
    }
    fn later_turns(
        &mut self,
        thread: &Value,
        ordinal: &Value,
        after: Option<&str>,
        proof: &Value,
    ) -> Res<Value> {
        let after = after.map_or(Value::Null, Value::from);
        self.answer("later", &[thread, ordinal, &after, proof])
    }
    fn persons_turns(&mut self, thread: &Value, turns: &Value) -> Res<Vec<Value>> {
        let found = self.answer("persons", &[thread, turns])?;
        Ok(found.into_array().unwrap_or_default())
    }
    fn foreign(&mut self, _: &Map, turn: &Value) -> Res<bool> {
        self.yes("foreign", &[turn])
    }
    fn turn_markers(&mut self, thread: &Value, turn: &Value, _: &[String]) -> Res<bool> {
        self.yes("markers", &[thread, turn])
    }
    fn clock(&mut self) -> f64 {
        50.0
    }
    fn fresh_throughout(&mut self, thread: &Value, _: f64) -> Res<bool> {
        self.yes("fresh", &[thread])
    }
    fn valid_interruption(&mut self, _: &Map) -> Res<bool> {
        self.yes("valid", &[])
    }
    fn rescan_evidence(&mut self, thread: &Value, turn: &Value) -> Res<Value> {
        self.answer("evidence", &[thread, turn])
    }
}

const WHOLE: &str = r#"{
"row":{"interruption_id":"i-1","thread_id":"t-1","turn_id":"u-1","ordinal":4},
"kin":[{"interruption_id":"i-1","marker":"m-1","recovery_client_id":"c-1"}],
"script":{"proof":"p-1","seen":{"found":true,"ordinal":4},"later":[{"turn_id":"u-2"}],
"persons":[{"turn_id":"u-2","reason":"later_turn_exists"}],"foreign":true,"markers":false,
"seen again":{"branded_user_messages":0,"foreign_user_messages":1},
"fresh":true,"valid":true,"evidence":"unknown"}}"#;

fn part(whole: &Value, name: &str) -> Map {
    match whole {
        Value::Object(map) => match map.get(name) {
            Some(Value::Object(found)) => found.clone(),
            _ => Map::new(),
        },
        _ => unreachable!(),
    }
}

fn verdict(whole: &Value) -> String {
    let kin: Vec<Map> = match whole {
        Value::Object(map) => match map.get("kin") {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(|row| match row {
                    Value::Object(row) => Some(row.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        },
        _ => unreachable!(),
    };
    let mut engine = Script {
        answers: part(whole, "script"),
        asked: Vec::new(),
    };
    let row = part(whole, "row");
    let said = match judge(&mut engine, &row, &kin, Some(5.0), 5.0) {
        Ok((outcome, reason)) => format!("{outcome} {}", reason.as_deref().unwrap_or("-")),
        Err(failed) => format!("raised {failed}"),
    };
    format!("{said} | {}", engine.asked.join(" "))
}

/// What `persons` itself lets out, which the judge says only as unreadable.
fn let_out(whole: &Value) -> String {
    let mut engine = Script {
        answers: part(whole, "script"),
        asked: Vec::new(),
    };
    match persons(&mut engine, &part(whole, "row"), &[]) {
        Ok((found, unprojected)) => format!("{} {unprojected}", compact(&Value::Array(found))),
        Err(failed) => format!("raised {failed}"),
    }
}

fn with(changes: &[(&str, &str)]) -> String {
    let mut whole = WHOLE.to_owned();
    for (was, is) in changes {
        assert!(whole.contains(was), "{was}");
        whole = whole.replacen(was, is, 1);
    }
    whole
}

#[test]
fn every_odd_cell_gets_the_verdict_it_got() {
    let mut said = vec![format!("whole => {}", verdict(&cells::json(WHOLE)))];
    for path in [
        "row/interruption_id",
        "row/thread_id",
        "row/turn_id",
        "row/ordinal",
        "kin/0/interruption_id",
        "kin/0/marker",
        "script/proof",
        "script/seen",
        "script/seen/found",
        "script/seen/ordinal",
        "script/later",
        "script/persons",
        "script/persons/0",
        "script/persons/0/turn_id",
        "script/persons/0/reason",
        "script/seen again",
    ] {
        said.extend(cells::each(WHOLE, path, verdict));
    }
    for path in [
        "row/thread_id",
        "row/turn_id",
        "row/ordinal",
        "script/seen",
        "script/persons/0",
        "script/persons/0/turn_id",
    ] {
        said.extend(
            cells::each(WHOLE, path, let_out)
                .into_iter()
                .map(|line| format!("persons {line}")),
        );
    }
    for cell in ["4.0", "true", "\"4\"", "4.5"] {
        let whole = with(&[(
            "\"found\":true,\"ordinal\":4",
            &format!("\"found\":true,\"ordinal\":{cell}"),
        )]);
        said.push(format!(
            "ordinal {cell} => {}",
            verdict(&cells::json(&whole))
        ));
    }
    // The person's turn as its own look answers: how many of its messages are ours, and how many are not.
    for name in ["branded_user_messages", "foreign_user_messages"] {
        for cell in cells::CELLS {
            let was = match name {
                "branded_user_messages" => "\"branded_user_messages\":0,",
                _ => ",\"foreign_user_messages\":1",
            };
            let is = match (*cell, name) {
                ("missing", _) => String::new(),
                (cell, "branded_user_messages") => format!("\"{name}\":{cell},"),
                (cell, _) => format!(",\"{name}\":{cell}"),
            };
            let whole = with(&[(was, &is)]);
            said.push(format!(
                "{name} {cell} => {}",
                verdict(&cells::json(&whole))
            ));
        }
    }
    let nobody = (
        "\"persons\":[{\"turn_id\":\"u-2\",\"reason\":\"later_turn_exists\"}]",
        "\"persons\":[]",
    );
    let stale = ("\"fresh\":true", "\"fresh\":false");
    for name in [
        "proof",
        "seen",
        "later",
        "persons",
        "foreign",
        "markers",
        "seen again",
    ] {
        for how in ["refused", "broken"] {
            let mut whole = cells::json(WHOLE);
            set(&mut whole, name, how);
            said.push(format!("{name} {how} => {}", verdict(&whole)));
        }
    }
    let quiet = with(&[nobody]);
    said.push(format!("nobody => {}", verdict(&cells::json(&quiet))));
    for name in ["fresh", "valid"] {
        for how in ["refused", "broken", "no"] {
            let mut whole = cells::json(&quiet);
            set(&mut whole, name, how);
            said.push(format!("{name} {how} => {}", verdict(&whole)));
        }
    }
    let old = with(&[nobody, stale]);
    said.extend(cells::each(&old, "script/evidence", verdict));
    said.extend(cells::each(&old, "row/turn_id", verdict));
    for word in [
        "later_message",
        "too_large",
        "unreadable",
        "rolled_back",
        "stale",
        "refused",
        "broken",
    ] {
        let mut whole = cells::json(&old);
        set(&mut whole, "evidence", word);
        said.push(format!("evidence {word} => {}", verdict(&whole)));
    }
    let own = car_machine::domain::ids::continuation_client_id("i-1");
    let free = with(&[nobody, stale, ("\"c-1\"", &format!("\"{own}\""))]);
    said.push(format!("marker free => {}", verdict(&cells::json(&free))));
    let found = |whole: &Value| {
        let Value::Object(map) = whole else {
            unreachable!()
        };
        let Some(Value::Array(rows)) = map.get("kin") else {
            unreachable!()
        };
        let Value::Object(row) = &rows[0] else {
            unreachable!()
        };
        let (found, free) = proofs(std::slice::from_ref(row));
        format!("{} {free}", found.join(","))
    };
    for path in [
        "kin/0/interruption_id",
        "kin/0/marker",
        "kin/0/recovery_client_id",
    ] {
        said.extend(
            cells::each(&free, path, found)
                .into_iter()
                .map(|line| format!("proofs {line}")),
        );
    }
    written::hold("odd-rescan", &said, include_str!("data/odd_rescan.txt"));
}

fn set(whole: &mut Value, name: &str, answer: &str) {
    if let Value::Object(map) = whole
        && let Some(Value::Object(script)) = map.get_mut("script")
    {
        script.insert(name.into(), Value::from(answer));
    }
}
