use car_harness::{leaves, object, policy};
use car_machine::json::{Options, Value, from_str, to_string};

fn check(batch: fn(&Value) -> Value, cases: &[(&str, &str)]) {
    for (case, expected) in cases {
        let input = from_str(&format!("[{case}]")).unwrap();
        let output = to_string(&batch(&input), &Options::wire()).unwrap();
        assert_eq!(output, format!("[{expected}]"), "{case}");
    }
}

#[test]
fn ordinary_arguments_and_odd_ones_share_the_wire() {
    check(
        leaves::batch,
        &[
            (
                r#"["states.may_be_queued","queued",null]"#,
                r#"{"ok": true}"#,
            ),
            (
                r#"["states.may_be_queued","submission_unknown",0]"#,
                r#"{"ok": true}"#,
            ),
            (
                r#"["states.may_be_queued","submission_unknown"]"#,
                r#"{"ok": false}"#,
            ),
            (r#"["states.plain_move_allowed",true,1]"#, r#"{"ok": true}"#),
            (r#"["states.plain_move_allowed",[],[]]"#, r#"{"ok": true}"#),
            (
                r#"["states.plain_move_allowed",[],{}]"#,
                r#"{"error": "TypeError"}"#,
            ),
            (r#"["states.epoch",3,true,4]"#, r#"{"error": "TypeError"}"#),
            (
                r#"["states.epoch",3,9223372036854775808,4]"#,
                r#"{"error": "OverflowError"}"#,
            ),
            (
                r#"["public.public_code",false]"#,
                r#"{"error": "AttributeError"}"#,
            ),
            (
                r#"["pytext.float_hex"," -1_2.5 "]"#,
                r#"{"ok": "-0x1.9000000000000p+3"}"#,
            ),
            (r#"["brand._number",true]"#, r#"{"ok": "1"}"#),
            (r#"["brand._number","1"]"#, r#"{"error": "TypeError"}"#),
            (r#"["shape.design_smoothing"]"#, r#"{"ok": 0.6}"#),
            (
                r#"["shape.design_smoothing",null]"#,
                r#"{"error": "ValueError"}"#,
            ),
            (
                r#"["failures.is_recoverable","usage_limit"]"#,
                r#"{"ok": true}"#,
            ),
            (r#"["failures.is_recoverable",false]"#, r#"{"ok": false}"#),
            (
                r#"["failures.is_recoverable",{}]"#,
                r#"{"error": "TypeError"}"#,
            ),
            (
                r#"["codex.item_is_ours",{"type":"userMessage","clientId":"abc"},"abc"]"#,
                r#"{"ok": true}"#,
            ),
            (r#"["codex.item_is_ours",null,"abc"]"#, r#"{"ok": false}"#),
        ],
    );
}

#[test]
fn choices_and_tagged_collections_keep_their_defaults_and_kinds() {
    check(
        policy::batch,
        &[
            (
                r#"["settings.theme_preference",{"theme":"dark"}]"#,
                r#"{"ok": "dark"}"#,
            ),
            (
                r#"["settings.theme_preference",{"theme":false}]"#,
                r#"{"ok": "system"}"#,
            ),
            (
                r#"["settings.design_preference",{"design":"plain"}]"#,
                r#"{"ok": "plain"}"#,
            ),
            (r#"["settings.design_preference",[]]"#, r#"{"ok": "soft"}"#),
            (
                r#"["plug.kinds_of",["tuple",["ide","cli","ide"]]]"#,
                r#"{"ok": ["cli", "ide"]}"#,
            ),
            (
                r#"["plug.kinds_of",["list",["ide","cli"]]]"#,
                r#"{"ok": []}"#,
            ),
            (r#"["plug.kinds_of",["tuple",["cli",{}]]]"#, r#"{"ok": []}"#),
            (
                r#"["plug.widening_of",["tuple",["every_desktop"]]]"#,
                r#"{"ok": ["every_desktop"]}"#,
            ),
            (r#"["plug.widening_of",["every_desktop"]]"#, r#"{"ok": []}"#),
        ],
    );
}

#[test]
fn the_settings_proxy_reads_the_same_typed_choices() {
    let args = from_str(r#"[{"design":"plain","theme":"dark"}]"#).unwrap();
    for (name, answer) in [
        ("settings.theme_preference", "dark"),
        ("settings.design_preference", "plain"),
    ] {
        let request = object([("name", Value::from(name)), ("args", args.clone())]);
        let request = request.into_object().unwrap();
        assert_eq!(
            car_harness::coreproxy("coreproxy.settings.call", &request),
            Value::from(answer)
        );
    }
}
