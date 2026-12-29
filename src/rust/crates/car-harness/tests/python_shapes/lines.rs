use super::*;

fn check(text: &str, expected: Counts) {
    let kept = shipped_tokens(&tokenize(text), Path::new("src/lib.rs"), &mut Vec::new());
    assert_eq!(count(&kept, text.lines().count()), expected, "{text}");
}

#[test]
fn alternatives_count_each_literal_line_once() {
    check(
        r#"match
    name {
        "first"
        | /* comment */ "middle"
        | "last" | "alias"
        => "result",
        _ => "fallback",
    }"#,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0],
    );
    check(
        r#"match other { "first"
        | "last" => match name {
            _ => match other { "inner" => "result" }
        }
    }"#,
        [0; 14],
    );
}

#[test]
fn guards_count_patterns_only() {
    check(
        r#"match name {
            "block" => {}
            "next"
            | "last" => "value",
            _ => "fallback",
        }"#,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0],
    );
    check(
        r#"match method {
        | "first"
        | "last"
        if enabled && key ==
           "guard" => "result",
        "single" if enabled => {},
        _ => {}
    }"#,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0],
    );
    check(
        r#"match name {
        _ if key ==
         "guard" => "body",
        _ => { let _ = "a"
            | "b"; }
    }"#,
        [0; 14],
    );
}

#[test]
fn split_operands_preserve_call_and_argument_positions() {
    check(
        r#"x.
        get
        (
            &
            "key"
        );
        x.get_mut(
            "key");
        x.contains_key(
            "key");
        x.get_key_value(
            "key");
        x.call(
            "method");
        option_or(
            pair(a,b),
            "key");
        x.need(
            pair(a,b),
            "key");
        x.opt(
            index,
            "key");
        x.or(
            index,
            "key");"#,
        [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 4, 2, 0, 3],
    );
    check(
        r#"x.get(
            index, "other");
        get_mut(
            "key");
        x.contains_key(
            key);
        x.get_key_value(
            key);
        x.call(
            index, "method");
        option_or(
            "key", index);
        x.need(
            "key", index);
        x.opt(
            "key", index);
        x.or(
            "key", index);"#,
        [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
}

#[test]
fn split_tokens_and_error_lines_keep_their_columns() {
    check(
        "Value\nMap\ntruthy\n(x);\nPy\n<Value>;\nRaised\npy\n::pytext();\n\"TypeError\nKeyError\"",
        [2, 1, 0, 1, 1, 1, 1, 2, 1, 1, 0, 0, 0, 0],
    );
    check(
        "Values\nMaps\ntruthy\n;\nPy\n;\nRaisedFlag\npy\n;\npytextual();\n\"TypeErrorCode\nKeyErrors\"",
        [0; 14],
    );
}
