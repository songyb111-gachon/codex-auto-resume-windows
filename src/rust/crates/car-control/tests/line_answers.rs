//! Exact output at both line boundaries, including which refusal wins.
mod twin_common;
use car_control::{bridge, mcp::Server};

#[test]
fn a_window_can_send_encoded_arguments_and_remove_a_message() {
    let made = twin_common::made("wire-window");
    let input = concat!(
        r#"{"command":"conversation-message","argument":{"thread_id":"bad"}}"#,
        "\n",
        r#"{"id":1,"command":"conversation-message","argument":"{\"thread_id\":\"bad\",\"text\":null}"}"#,
        "\n",
        r#"{"id":2,"command":"project-rule","argument":{"thread_id":"bad","always":null}}"#,
        "\n",
        r#"{"id":3,"command":"other","argument":false}"#,
        "\n",
        r#"{"id":4,"command":"logs","argument":{"extra":false}}"#,
        "\n",
    );
    let mut out = Vec::new();
    let exit = bridge::serve(&made.control, &mut input.as_bytes(), &mut out);
    let expected = concat!(
        "{\"id\": null, \"reply\": {\"ok\": false, \"error\": \"a custom message has to be text\", \"error_code\": \"request_failed\"}}\n",
        "{\"id\": 1, \"reply\": {\"ok\": false, \"error\": \"thread id must be a canonical UUID\", \"error_code\": \"invalid_thread_id\"}}\n",
        "{\"id\": 2, \"reply\": {\"ok\": false, \"error\": \"always must be true or false\", \"error_code\": \"invalid_enabled\"}}\n",
        "{\"id\": 3, \"reply\": {\"ok\": false, \"error\": \"unknown command\", \"error_code\": \"request_failed\"}}\n",
        "{\"id\": 4, \"reply\": {\"ok\": true, \"result\": {\"lines\": [], \"matched\": 0, \"total\": 0, \"query\": \"\"}}}\n",
    );
    assert_eq!(
        (exit, String::from_utf8(out).unwrap()),
        (0, expected.to_owned())
    );
}

#[test]
fn a_batch_replies_in_order_and_notifications_do_not_validate_arguments() {
    let made = twin_common::made("wire-tools");
    let mut server = Server::new(&made.control);
    let input = concat!(
        "[",
        r#"{"jsonrpc":"2.0","method":"tools/call","params":null},"#,
        r#"{"jsonrpc":"2.0","id":null,"method":"tools/call","params":{"name":"bad","arguments":null}},"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"postpone_recovery","arguments":{"other":0}}},"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"postpone_recovery"}},"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_pending","arguments":{"include_finished":null}}},"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"list_pending","arguments":{"include_finished":null,"include_finished":false}}},"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"preview_recovery_message","arguments":{"category":1,"changes":false}}},"#,
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"bad"}}"#,
        "]\r\n{bad\r",
        r#"{"jsonrpc":"2.0","id":8,"method":"ping"}"#,
    );
    let mut out = Vec::new();
    let exit = server.serve(&mut input.as_bytes(), &mut out);
    let mut expected = String::new();
    for (id, message) in [
        ("null", "arguments must be an object"),
        ("2", "unrecognized tool arguments"),
        ("3", "missing required tool arguments"),
        ("4", "include_finished must be true or false"),
    ] {
        expected.push_str(&tool_error(id, message));
    }
    expected.push_str("{\"jsonrpc\": \"2.0\", \"id\": 5, \"result\": {\"content\": [{\"type\": \"text\", \"text\": \"0 recoveries listed.\"}], \"structuredContent\": {\"pending\": []}}}\n");
    expected.push_str(&tool_error("6", "changes must be an object"));
    expected.push_str(concat!(
        "{\"jsonrpc\": \"2.0\", \"id\": 7, \"error\": {\"code\": -32602, \"message\": \"unknown tool\"}}\n",
        "{\"jsonrpc\": \"2.0\", \"id\": null, \"error\": {\"code\": -32700, \"message\": \"invalid JSON\"}}\n",
        "{\"jsonrpc\": \"2.0\", \"id\": 8, \"result\": {}}\n",
    ));
    assert_eq!((exit, String::from_utf8(out).unwrap()), (0, expected));
}

fn tool_error(id: &str, message: &str) -> String {
    format!(
        "{{\"jsonrpc\": \"2.0\", \"id\": {id}, \"result\": {{\"isError\": true, \"content\": [{{\"type\": \"text\", \"text\": \"{message}\"}}], \"structuredContent\": {{\"error_code\": \"request_failed\"}}}}}}\n"
    )
}

/// Each built-in must be found before argument validation. In particular, an
/// unadvertised tool and a known one with an extra key fail at different levels.
#[test]
fn every_declared_tool_refuses_an_extra_key_before_checking_required_keys() {
    use car_control::mcp::tools;
    use car_machine::json::Value;

    let made = twin_common::made("wire-catalogue");
    let mut server = Server::new(&made.control);
    let mut input = String::new();
    let mut expected = String::new();
    let tools = tools::tools();
    assert_eq!(tools.len(), 20);
    for (index, tool) in tools.iter().enumerate() {
        let Value::Object(tool) = tool else {
            panic!("tool")
        };
        let Some(Value::Str(name)) = tool.get("name") else {
            panic!("name")
        };
        let name = name.as_str().unwrap();
        input.push_str(&format!(r#"{{"jsonrpc":"2.0","id":{index},"method":"tools/call","params":{{"name":"{name}","arguments":{{"extra":true}}}}}}"#));
        input.push('\n');
        expected.push_str(&tool_error(
            &index.to_string(),
            "unrecognized tool arguments",
        ));
    }
    let mut out = Vec::new();
    let code = server.serve(&mut input.as_bytes(), &mut out);
    assert_eq!((code, String::from_utf8(out).unwrap()), (0, expected));
}

#[test]
fn every_window_command_checks_the_id_before_the_argument() {
    let made = twin_common::made("wire-ids");
    for command in bridge::Command::ALL {
        let name = command.name();
        let input = format!(
            r#"{{"id":false,"command":"{name}","argument":1}}
{{"id":0,"command":"{name}","argument":1}}"#
        );
        let expected = concat!(
            "{\"id\": false, \"reply\": {\"ok\": false, \"error\": \"id must be an integer\", \"error_code\": \"request_failed\"}}\n",
            "{\"id\": 0, \"reply\": {\"ok\": false, \"error\": \"argument must be a JSON object\", \"error_code\": \"request_failed\"}}\n",
        );
        let mut out = Vec::new();
        let code = bridge::serve(&made.control, &mut input.as_bytes(), &mut out);
        assert_eq!((code, out.as_slice()), (0, expected.as_bytes()), "{name}");

        let mut out = Vec::new();
        let code = bridge::one_shot(
            &made.control,
            &[name.to_string(), "[".to_string()],
            &mut &b""[..],
            &mut out,
        );
        let expected=b"{\"ok\": false, \"error\": \"argument must be JSON\", \"error_code\": \"request_failed\"}\n";
        assert_eq!((code, out.as_slice()), (1, expected.as_slice()), "{name}");
    }
}
