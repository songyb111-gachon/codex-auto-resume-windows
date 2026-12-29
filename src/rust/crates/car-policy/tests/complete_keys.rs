use car_machine::compat;
use car_machine::json::{Map, Options, Value, to_string};
use car_machine::lax::Decode;
use car_policy::settings::{
    self, Settings,
    keys::{self, Theme},
    os::Os,
};
use std::path::Path;

struct Plain;
impl Os for Plain {
    fn is_symlink(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn is_junction(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn abspath(&self, _: &[u16]) -> Vec<u16> {
        unreachable!()
    }
    fn resolve(&self, _: &[u16]) -> Result<Vec<u16>, &'static str> {
        unreachable!()
    }
}

fn wire(map: Map) -> String {
    to_string(&Value::Object(map), &Options::wire()).unwrap()
}

#[test]
fn choices_and_borrowed_fields_preserve_the_complete_answer() {
    for input in [
        "{}",
        r#"{"theme":"dark","codex_exe":"  \u00e9  ","custom_message":"Here","custom_message_by_thread":{"019a0000-0000-7000-8000-000000000001":"keep"},"codex_homes":[{"alias":"Work","path":"C:/sample"}],"notices_stay":["interruption"],"retry_wait_2":"m45"}"#,
        r#"{"theme":"Dark","codex_exe":"\ud800","custom_message":null,"custom_message_by_thread":{"bad":true},"codex_homes":[{"path":"C:/sample"}],"notices_stay":[false],"continuation_style":"careful"}"#,
    ] {
        let raw = compat::loads(input).unwrap();
        let expected = settings::coerce(&Plain, &raw);
        let settings = Settings::read(&Plain, &raw);
        let mut result = settings.to_map();
        assert_eq!(keys::theme().default_value(), Theme::System);
        let color: Theme = settings.read_key(keys::theme()).typed().copied().unwrap();
        result.insert("theme".into(), color.encode());
        result.insert(
            "codex_exe".into(),
            settings
                .borrow(keys::codex_exe())
                .unwrap()
                .cloned()
                .map_or(Value::Null, Value::Str),
        );
        result.insert(
            "retry_wait_2".into(),
            Value::Str(settings.borrow(keys::retry_wait_2()).unwrap().clone()),
        );
        result.insert(
            "custom_message_by_thread".into(),
            settings
                .borrow(keys::custom_message_by_thread())
                .unwrap()
                .cloned()
                .map_or(Value::Null, Value::Object),
        );
        result.insert(
            "codex_homes".into(),
            Value::Array(settings.borrow(keys::codex_homes()).unwrap().to_vec()),
        );
        assert_eq!(wire(result), wire(expected));
    }
}

#[test]
fn switch_routes_and_unknown_raw_entries() {
    let raw = compat::loads(
        r#"{"notify_starting":false,"notify_interruption":false,"notify_unknown":0,"notify_needs_you_auth":false,"recover_timeout":false,"recover_unknown":false}"#,
    ).unwrap();
    let typed = Settings::read(&Plain, &raw);
    let events = [
        "starting",
        "objection",
        "after_sleep",
        "interruption",
        "needs_you",
        "needs_you_auth",
        "unknown",
        "result",
    ];
    assert_eq!(
        events.map(|e| typed.notification_enabled(e)),
        [false, false, false, false, false, false, true, true]
    );
    assert_eq!(
        events.map(|e| settings::notification_enabled(&raw, e).unwrap()),
        [false, false, false, false, false, false, false, true]
    );
    assert!(settings::category_enabled(&raw, "unknown").unwrap());
    assert!(!settings::category_enabled(&raw, "timeout").unwrap());
    assert_eq!(
        settings::category_enabled(&Value::from(1), "unknown"),
        Ok(true)
    );
    assert_eq!(
        settings::category_enabled(&Value::from(1), "timeout"),
        Err("AttributeError")
    );
}

#[test]
fn all_remaining_keys_round_trip_in_order() {
    for input in [
        "null",
        "false",
        "true",
        "0",
        "-0.0",
        "1",
        "4.0",
        "0.25",
        "18446744073709551616",
        "NaN",
        "Infinity",
        "-Infinity",
        r#""""#,
        r#""\ud800""#,
        "[]",
        "{}",
        r#"{"\u0000bytes":"00"}"#,
        r#"[{"alias":"Work","path":"C:/sample"}]"#,
        r#"{"bad":"hello","019a0000-0000-7000-8000-000000000001":"keep"}"#,
    ] {
        let value = compat::loads(input).unwrap();
        let raw = Value::Object(
            settings::FIELDS
                .iter()
                .map(|field| (field.name.into(), value.clone()))
                .collect(),
        );
        let typed = Settings::read(&Plain, &raw);
        let mut result = typed.to_map();
        let mut defaults = settings::defaults();
        macro_rules! field {
            ($name:ident, $default:expr, $answer:expr) => {{
                let key = keys::$name();
                assert_eq!(key.name(), stringify!($name));
                let default: Value = $default(key.default_value());
                defaults.insert(key.name().into(), default);
                result.insert(key.name().into(), $answer);
            }};
        }
        macro_rules! check {
            (Choice $($name:ident),*) => {$(field!($name, |v| Decode::encode(&v), typed.read_key(keys::$name()).to_value());)*};
            (Text $($name:ident),*) => {$(field!($name, |v: &car_machine::json::Str| Value::Str(v.clone()),Value::Str(typed.borrow(keys::$name()).unwrap().clone()));)*};
            (Optional $($name:ident),*) => {$(field!($name, optional, optional(typed.borrow(keys::$name()).unwrap()));)*};
            (List $($name:ident),*) => {$(field!($name, |v: &[Value]| Value::Array(v.to_vec()),Value::Array(typed.borrow(keys::$name()).unwrap().to_vec()));)*};
        }
        fn optional(text: Option<&car_machine::json::Str>) -> Value {
            text.cloned().map_or(Value::Null, Value::Str)
        }
        fn messages(map: Option<&Map>) -> Value {
            map.cloned().map_or(Value::Null, Value::Object)
        }
        field!(
            custom_message_by_thread,
            messages,
            messages(typed.borrow(keys::custom_message_by_thread()).unwrap())
        );
        check!(Choice retry_timing, theme, panel_theme, design, interface_language, continuation_language, continuation_style, custom_message_mode, default_tier, new_conversation_policy, project_policy, task_changed_guard, keep_awake, memory_guard, notice_click);
        check!(Text stall_after, quiet_hours_start, quiet_hours_end, quiet_hours_days, project_keys_always, project_keys_never, retry_wait_1, retry_wait_2, retry_wait_3, retry_wait_4, retry_wait_5, chain_time_ceiling, context_guard, ask_after_sleep_minutes, keep_awake_hours, memory_guard_limit);
        check!(Optional codex_exe, custom_message, custom_message_usage_limit, custom_message_rate_limit_transient, custom_message_network_transient, custom_message_timeout, custom_message_server_5xx, custom_message_stream_interrupted);
        check!(List codex_homes, home_suggestions_dismissed, notices_stay);
        assert_eq!(wire(defaults), wire(settings::defaults()));
        assert_eq!(wire(result), wire(settings::coerce(&Plain, &raw)));
    }
}

#[test]
fn text_and_lists_borrow_the_original_storage() {
    let raw =
        compat::loads(r#"{"codex_exe":"  \u00e9  ","notices_stay":["interruption"]}"#).unwrap();
    let settings = Settings::read(&Plain, &raw);
    let text = settings.borrow(keys::codex_exe()).unwrap().unwrap();
    let items = settings.borrow(keys::notices_stay()).unwrap();
    let Value::Str(original) = &settings.as_map()["codex_exe"] else {
        unreachable!()
    };
    let Value::Array(list) = &settings.as_map()["notices_stay"] else {
        unreachable!()
    };
    assert!(std::ptr::eq(text, original));
    assert!(!items.is_empty());
    assert!(std::ptr::eq(items, list.as_slice()));
    assert_eq!(
        wire(settings.into_map()),
        wire(settings::coerce(&Plain, &raw))
    );
}
