//! What the MCP tools say is what is so (v0.6.29): a power action whose file cannot be read is not called off. Over a
//! scratch installation (twin_common) through the server's own loop.

mod twin_common;

use std::os::windows::fs::OpenOptionsExt;

use car_control::mcp::server::Server;
use car_machine::json::{Map, Str, Value};
use twin_common::{Made, made};

const NOW: f64 = 1_790_000_000.0;

fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    match value {
        Value::Object(map) => map
            .get(name)
            .unwrap_or_else(|| panic!("no {name} in {value:?}")),
        other => panic!("not an object: {other:?}"),
    }
}

fn has(value: &Value, name: &str) -> bool {
    matches!(value, Value::Object(map) if map.contains_key(name))
}

/// The result of one tool call: its sentence, its data, and whether it was refused.
fn call(made: &Made, tool: &str, arguments: &str) -> (String, Value, bool) {
    let line = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{tool}\",\"arguments\":{arguments}}}}}\n"
    );
    let mut output = Vec::new();
    Server::new(&made.control).serve(&mut line.as_bytes(), &mut output);
    let answer = car_machine::json::from_str(&String::from_utf8(output).unwrap()).unwrap();
    let result = field(&answer, "result");
    let Value::Array(content) = field(result, "content") else {
        panic!("no content: {result:?}")
    };
    let Value::Str(text) = field(&content[0], "text") else {
        panic!("no text: {result:?}")
    };
    (
        text.as_str().unwrap().to_owned(),
        field(result, "structuredContent").clone(),
        has(result, "isError"),
    )
}

fn armed(made: &Made) -> std::path::PathBuf {
    let path = std::path::PathBuf::from(&made.control.paths.power_action_file);
    let text = format!(
        "{{\"format\": \"{}\", \"armed\": {{\"nonce\": \"{}\", \"action\": \"shut_down\", \"after\": \"all_recovered\", \
         \"repeat\": \"once\", \"grace_seconds\": 300, \"armed_at\": {NOW}, \"since\": {NOW}, \"carried\": [], \
         \"stop_at\": null}}, \"shown\": null, \"last\": null}}",
        car_policy::settings::poweraction::FORMAT,
        "a".repeat(car_machine::domain::ids::POWER_NONCE_LENGTH),
    );
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_power_action_that_cannot_be_read_is_not_called_off() {
    let made = made("power-unread");
    let path = armed(&made);
    let (why, _) = made.control.read_power_action().unwrap();
    assert_eq!(why, "ok", "the arming is one the product believes");
    // Another program - a backup, a scan - holds the file and lets nobody read beside it.
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let (said, data, refused) = call(&made, "turn_off_power_action", "{}");
    assert!(refused, "{said}");
    assert!(said.contains("could not be read"), "{said}");
    assert_eq!(field(&data, "error_code"), &Value::from("state_busy"));
    let nonce = Value::from("a".repeat(car_machine::domain::ids::POWER_NONCE_LENGTH));
    assert!(made.control.stop_power_countdown(&nonce, "toast").is_err());
    drop(held);
    // Asked again once it can be read, it is turned off; and then it is already off, as with no file or a wrong one.
    let (said, _, refused) = call(&made, "turn_off_power_action", "{}");
    assert!(!refused && said.starts_with("The power action is off"), "{said}");
    for file in [None, Some("not one")] {
        let (said, _, refused) = call(&made, "turn_off_power_action", "{}");
        assert!(!refused && said == "The power action was already off.", "{said}");
        match file {
            None => std::fs::write(&path, "not one").unwrap(),
            Some(_) => std::fs::remove_file(&path).unwrap(),
        }
    }
    let (said, _, _) = call(&made, "turn_off_power_action", "{}");
    assert_eq!(said, "The power action was already off.");
}
