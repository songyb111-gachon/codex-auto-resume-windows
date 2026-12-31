//! What a person asks for, and what the answer says of it: held against what is on disk afterwards, with a file that
//! cannot be read for a moment, a clock that was put back, or another surface acting in between.

mod answers;
mod twin_common;

#[path = "settings_and_commands/cancelled.rs"]
mod cancelled;
#[path = "settings_and_commands/clocks.rs"]
mod clocks;
#[path = "settings_and_commands/held_project.rs"]
mod held_project;
#[path = "settings_and_commands/home_look.rs"]
mod home_look;
#[path = "settings_and_commands/once_words.rs"]
mod once_words;
#[path = "settings_and_commands/postponed.rs"]
mod postponed;
#[path = "settings_and_commands/replies.rs"]
mod replies;
#[path = "settings_and_commands/restored.rs"]
mod restored;
#[path = "settings_and_commands/timeline.rs"]
mod timeline;
#[path = "settings_and_commands/unread_log.rs"]
mod unread_log;
#[path = "settings_and_commands/usage_request.rs"]
mod usage_request;

use car_machine::json::{Map, Value, from_str};
use twin_common::Made;

/// One request through the window's own door, its whole reply.
pub fn ask(made: &Made, command: &str, argument: &str) -> Map {
    let input = format!("{{\"id\":0,\"command\":\"{command}\",\"argument\":{argument}}}\n");
    let mut out = Vec::new();
    car_control::bridge::serve(&made.control, &mut input.as_bytes(), &mut out);
    let line = String::from_utf8(out).unwrap();
    let mut whole = from_str(line.trim_end()).unwrap().into_object().unwrap();
    whole.swap_remove("reply").unwrap().into_object().unwrap()
}

/// The answer a request got, and it was no refusal.
pub fn done(made: &Made, command: &str, argument: &str) -> Map {
    let reply = ask(made, command, argument);
    assert_eq!(reply.get("ok"), Some(&Value::Bool(true)), "{reply:?}");
    match reply.get("result").or(reply.get("settings")) {
        Some(Value::Object(found)) => found.clone(),
        _ => panic!("{reply:?}"),
    }
}

/// The code a refused request got.
pub fn refused(made: &Made, command: &str, argument: &str) -> String {
    let reply = ask(made, command, argument);
    assert_eq!(reply.get("ok"), Some(&Value::Bool(false)), "{reply:?}");
    word(&reply, "error_code")
}

pub fn word(map: &Map, name: &str) -> String {
    match map.get(name) {
        Some(Value::Str(text)) => text.as_str().unwrap().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

pub fn row(n: usize) -> String {
    format!(
        "{{\"interruption_id\":\"{}\",\"thread_id\":\"{}\"}}",
        answers::key(n),
        answers::thread(n)
    )
}

/// One cell of the `n`th record.
pub fn cell(made: &Made, n: usize, column: &str) -> rusqlite::types::Value {
    answers::open(made)
        .query_row(
            &format!("SELECT {column} FROM interruptions WHERE interruption_id = ?1"),
            [answers::key(n)],
            |row| row.get(0),
        )
        .unwrap()
}

/// The file held by another program that lets nobody read beside it.
pub fn locked(path: &str) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// What the MCP server says to one tool: the sentence, and the data beside it.
pub fn told(made: &Made, tool: &str, arguments: &str) -> (String, Map) {
    let message = from_str(&format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{tool}\",\"arguments\":{arguments}}}}}"
    ))
    .unwrap()
    .into_object()
    .unwrap();
    let mut server = car_control::mcp::server::Server::new(&made.control);
    let mut reply = server.handle(&message).unwrap().into_object().unwrap();
    let mut result = reply.swap_remove("result").unwrap().into_object().unwrap();
    let Some(Value::Array(content)) = result.get("content") else {
        panic!("{result:?}")
    };
    let Value::Object(said) = &content[0] else {
        panic!("{content:?}")
    };
    let said = word(said, "text");
    let data = result.swap_remove("structuredContent");
    (said, data.unwrap().into_object().unwrap())
}
