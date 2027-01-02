//! typed_settings covers broad typed/coerced parity. diffs_settings_values.py holds the
//! reference's field vocabulary and coercers, and diffs_settings_files.py holds the
//! reference's file operations. These cases follow an odd field through an unrelated edit.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use car_machine::compat;
use car_machine::json::{Map, Options, Str, Value, to_string};
use car_machine::lax::Lax;
use car_policy::settings::{self, Settings, SettingsError, os::Os};

const DEFAULTS_AFTER_EDIT: &str = r#"{
  "allow_agent_created_threads": false,
  "ask_after_sleep_minutes": "off",
  "chain_time_ceiling": "off",
  "codex_exe": null,
  "codex_homes": [],
  "config_version": 2,
  "context_guard": "off",
  "continuation_language": "follow",
  "continuation_style": "standard",
  "custom_message": null,
  "custom_message_by_thread": null,
  "custom_message_mode": "global",
  "custom_message_network_transient": null,
  "custom_message_rate_limit_transient": null,
  "custom_message_server_5xx": null,
  "custom_message_stream_interrupted": null,
  "custom_message_timeout": null,
  "custom_message_usage_limit": null,
  "default_tier": "automatic",
  "design": "soft",
  "detection_lookback_hours": 6.0,
  "home_suggestions": true,
  "home_suggestions_dismissed": [],
  "interface_language": "system",
  "keep_awake": "off",
  "keep_awake_hours": "h6",
  "max_chain_continuations": 6,
  "max_no_progress": 3,
  "max_recovery_attempts": 4,
  "memory_guard": "off",
  "memory_guard_limit": "mb1024",
  "needs_you_sound": false,
  "new_conversation_policy": "resume",
  "notice_click": "page",
  "notices_stay": [],
  "notification_card": true,
  "notifications": true,
  "notify_interruption": true,
  "notify_needs_you": false,
  "notify_needs_you_auth": true,
  "notify_needs_you_failure": true,
  "notify_needs_you_invalid": true,
  "notify_needs_you_policy": true,
  "notify_result": true,
  "notify_starting": true,
  "notify_stopped": true,
  "objection_minutes": 5,
  "observe_only": true,
  "panel_theme": "same",
  "project_keys_always": "",
  "project_keys_never": "",
  "project_policy": "every",
  "quiet_hours_days": "every_day",
  "quiet_hours_end": "07:00",
  "quiet_hours_start": "off",
  "recover_network_transient": true,
  "recover_rate_limit_transient": true,
  "recover_server_5xx": true,
  "recover_stream_interrupted": true,
  "recover_timeout": true,
  "recover_usage_limit": true,
  "reduce_motion": false,
  "retry_jitter": false,
  "retry_timing": "normal",
  "retry_wait_1": "s5",
  "retry_wait_2": "m15",
  "retry_wait_3": "m15",
  "retry_wait_4": "m15",
  "retry_wait_5": "m15",
  "show_tray": true,
  "stall_after": "off",
  "start_with_codex": false,
  "status_file": false,
  "task_changed_guard": "off",
  "theme": "system",
  "wait_for_network": false
}"#;

#[derive(Default)]
struct Paths(RefCell<Vec<String>>);

impl Paths {
    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

impl Os for Paths {
    fn is_symlink(&self, path: &Path) -> bool {
        assert_eq!(path.file_name().unwrap(), "settings.json");
        self.0.borrow_mut().push("is_symlink".into());
        false
    }

    fn is_junction(&self, _: &Path) -> bool {
        panic!("unexpected junction lookup");
    }

    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        self.0
            .borrow_mut()
            .push(format!("normcase {}", String::from_utf16(text).unwrap()));
        text.to_vec()
    }

    fn abspath(&self, _: &[u16]) -> Vec<u16> {
        panic!("unexpected absolute path lookup");
    }

    fn resolve(&self, _: &[u16]) -> Result<Vec<u16>, &'static str> {
        panic!("unexpected resolve");
    }

    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        assert_eq!(from.parent(), to.parent());
        assert_eq!(to.file_name().unwrap(), "settings.json");
        self.0.borrow_mut().push("replace".into());
        car_machine::files::replace(from, to)
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("car-odd-settings-{name}-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn settings(&self) -> PathBuf {
        self.0.join("settings.json")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn parse(raw: &str) -> Value {
    compat::loads(raw).unwrap()
}

fn field(map: &Map, name: &str) -> String {
    to_string(&map[name], &Options::wire()).unwrap()
}

fn refused(message: &str) -> SettingsError {
    SettingsError::Refused(Str::new(message))
}

fn edit_other() -> Value {
    parse(r#"{"observe_only":true}"#)
}

#[test]
fn ordinary_default_read_and_first_edit() {
    let scratch = Scratch::new("ordinary");
    let path = scratch.settings();
    let os = Paths::default();
    let (values, stamp) = settings::read_stamped(&os, &path).unwrap();
    assert_eq!(stamp, None);
    assert_eq!(os.take(), Vec::<String>::new());
    let typed = Settings::read(&os, &Value::Object(values));
    assert_eq!(typed.allow_agent_created_threads(), Lax::Typed(false));
    assert_eq!(typed.observe_only(), Lax::Typed(false));
    assert_eq!(typed.notifications(), Lax::Typed(true));
    assert_eq!(typed.detection_lookback_hours(), Lax::Typed(6.0));
    assert_eq!(typed.codex_exe(), Lax::Odd(Value::Null));

    settings::update(&os, &path, &edit_other()).unwrap();
    assert_eq!(os.take(), ["replace"]);
    let bytes = fs::read(&path).unwrap();
    assert!(
        bytes == DEFAULTS_AFTER_EDIT.as_bytes(),
        "first save bytes:\n{}",
        String::from_utf8_lossy(&bytes)
    );
    let (saved, stamp) = settings::read_stamped(&os, &path).unwrap();
    assert_eq!(field(&saved, "observe_only"), "true");
    assert_eq!(stamp.unwrap().1, bytes.len() as u64);
    assert_eq!(os.take(), ["is_symlink"]);
}

struct Field {
    name: &'static str,
    default: &'static str,
    cases: &'static [Case],
}

struct Case {
    name: &'static str,
    input: &'static str,
    read: &'static str,
    edit: Edit,
    // When the sorted multiline file spelling differs from the one-line read.
    saved: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Edit {
    Accept,
    Refuse,
    Encoding,
}

use Edit::{Accept, Encoding, Refuse};

const COMMON: &[(&str, Option<&str>)] = &[
    ("absent", None),
    ("null", Some("null")),
    ("false", Some("false")),
    ("integer zero", Some("0")),
    ("negative float zero", Some("-0.0")),
    ("empty text", Some(r#""""#)),
    ("empty list", Some("[]")),
    ("empty object", Some("{}")),
    ("lone surrogate", Some(r#""\ud800""#)),
    ("blob marker", Some(r#"{"\u0000bytes":"00"}"#)),
    ("huge integer", Some("18446744073709551616")),
    ("NaN", Some("NaN")),
    ("positive infinity", Some("Infinity")),
    ("negative infinity", Some("-Infinity")),
];

const FIELDS: &[Field] = &[
    Field {
        name: "notifications",
        default: "true",
        cases: &[Case {
            name: "false",
            input: "false",
            read: "false",
            edit: Accept,
            saved: None,
        }],
    },
    Field {
        name: "max_recovery_attempts",
        default: "4",
        cases: &[
            Case {
                name: "minimum integer",
                input: "1",
                read: "1",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "same value as a float",
                input: "4.0",
                read: "4",
                edit: Refuse,
                saved: None,
            },
        ],
    },
    Field {
        name: "detection_lookback_hours",
        default: "6.0",
        cases: &[
            Case {
                name: "integer zero",
                input: "0",
                read: "0.0",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "negative float zero",
                input: "-0.0",
                read: "-0.0",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "fraction",
                input: "0.25",
                read: "0.25",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "NaN",
                input: "NaN",
                read: "6.0",
                edit: Refuse,
                saved: None,
            },
            Case {
                name: "positive infinity",
                input: "Infinity",
                read: "6.0",
                edit: Refuse,
                saved: None,
            },
            Case {
                name: "negative infinity",
                input: "-Infinity",
                read: "6.0",
                edit: Refuse,
                saved: None,
            },
        ],
    },
    Field {
        name: "theme",
        default: r#""system""#,
        cases: &[
            Case {
                name: "valid choice",
                input: r#""dark""#,
                read: r#""dark""#,
                edit: Accept,
                saved: None,
            },
            Case {
                name: "wrong case",
                input: r#""Dark""#,
                read: r#""system""#,
                edit: Refuse,
                saved: None,
            },
            Case {
                name: "lone surrogate",
                input: r#""\ud800""#,
                read: r#""system""#,
                edit: Encoding,
                saved: None,
            },
        ],
    },
    Field {
        name: "codex_exe",
        default: "null",
        cases: &[
            Case {
                name: "null",
                input: "null",
                read: "null",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "nonblank text",
                input: r#""  é  ""#,
                read: r#""  é  ""#,
                edit: Accept,
                saved: None,
            },
            Case {
                name: "lone surrogate",
                input: r#""\ud800""#,
                read: "null",
                edit: Encoding,
                saved: None,
            },
        ],
    },
    Field {
        name: "codex_homes",
        default: "[]",
        cases: &[
            Case {
                name: "empty list",
                input: "[]",
                read: "[]",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "entry without an alias",
                input: r#"[{"path":"C:/sample"}]"#,
                read: "[]",
                edit: Refuse,
                saved: None,
            },
            Case {
                name: "entry with a null alias",
                input: r#"[{"path":"C:/sample","alias":null}]"#,
                read: "[]",
                edit: Refuse,
                saved: None,
            },
            Case {
                name: "whole entry",
                input: r#"[{"alias":"Work","path":"C:/sample"}]"#,
                read: r#"[{"path": "C:/sample", "alias": "Work"}]"#,
                edit: Accept,
                saved: Some(
                    "[\n    {\n      \"alias\": \"Work\",\n      \"path\": \"C:/sample\"\n    }\n  ]",
                ),
            },
            Case {
                name: "surrogate alias",
                input: r#"[{"path":"C:/sample","alias":"\ud800"}]"#,
                read: "[]",
                edit: Encoding,
                saved: None,
            },
        ],
    },
    Field {
        name: "custom_message_by_thread",
        default: "null",
        cases: &[
            Case {
                name: "null",
                input: "null",
                read: "null",
                edit: Accept,
                saved: None,
            },
            Case {
                name: "drop only the malformed key",
                input: r#"{"bad":"hello","019a0000-0000-7000-8000-000000000001":"keep"}"#,
                read: r#"{"019a0000-0000-7000-8000-000000000001": "keep"}"#,
                edit: Refuse,
                saved: Some("{\n    \"019a0000-0000-7000-8000-000000000001\": \"keep\"\n  }"),
            },
            Case {
                name: "only surrogate text in a nested entry",
                input: r#"{"019a0000-0000-7000-8000-000000000001":"\ud800"}"#,
                read: "null",
                edit: Encoding,
                saved: Some("null"),
            },
        ],
    },
];

#[test]
fn odd_fields_are_read_then_saved_by_an_unrelated_edit() {
    let scratch = Scratch::new("matrix");
    let path = scratch.settings();
    let os = Paths::default();
    for spec in FIELDS {
        let common = COMMON.iter().map(|&(case, input)| {
            let special = spec.cases.iter().find(|each| each.name == case);
            (case, input, special)
        });
        let extra = spec.cases.iter().filter_map(|case| {
            (!COMMON.iter().any(|&(name, _)| name == case.name)).then_some((
                case.name,
                Some(case.input),
                Some(case),
            ))
        });
        for (case, input, special) in common.chain(extra) {
            let name = spec.name;
            let label = format!("{name}, {case}");
            let source = input.map_or_else(
                || r#"{"config_version":2}"#.to_owned(),
                |raw| format!(r#"{{"config_version":2,"{name}":{raw}}}"#),
            );
            let read = special.map_or(spec.default, |each| each.read);
            let edit = special.map_or(if input.is_none() { Accept } else { Refuse }, |each| {
                each.edit
            });
            let saved = special.and_then(|each| each.saved).unwrap_or(read);
            fs::write(&path, &source).unwrap();
            assert_eq!(
                field(&settings::read(&os, &path).unwrap(), name),
                read,
                "{label}"
            );
            os.take();
            let changes =
                input.map_or_else(|| "{}".to_owned(), |raw| format!(r#"{{"{name}":{raw}}}"#));
            let changes = parse(&changes);
            match edit {
                Accept => {
                    let clean = settings::validate_update(&os, &changes).unwrap();
                    assert_eq!(clean.len(), usize::from(input.is_some()), "{label}");
                    if input.is_some() {
                        assert_eq!(field(&clean, name), read, "{label}");
                    }
                }
                Refuse | Encoding => {
                    let detail = if matches!(edit, Encoding) {
                        ": it holds half of a character pair, which cannot be stored"
                    } else {
                        ""
                    };
                    let result = settings::update(&os, &path, &changes);
                    assert_eq!(
                        result,
                        Err(refused(&format!("invalid value for {name}{detail}"))),
                        "{label}"
                    );
                    let calls = os.take();
                    assert!(
                        !calls
                            .iter()
                            .any(|call| matches!(call.as_str(), "is_symlink" | "replace")),
                        "{label}: {calls:?}"
                    );
                    assert_eq!(fs::read(&path).unwrap(), source.as_bytes(), "{label}");
                }
            }
            let found = settings::update(&os, &path, &edit_other()).unwrap();
            assert_eq!(field(&found, "observe_only"), "true", "{label}");
            let line = format!("  \"{name}\": {}", spec.default);
            assert_eq!(DEFAULTS_AFTER_EDIT.matches(&line).count(), 1, "{label}");
            let expected =
                DEFAULTS_AFTER_EDIT.replacen(&line, &format!("  \"{name}\": {saved}"), 1);
            assert_eq!(fs::read(&path).unwrap(), expected.as_bytes(), "{label}");
            let reread = settings::read(&os, &path).unwrap();
            let expected = to_string(&parse(saved), &Options::wire().sort_keys(true)).unwrap();
            for values in [&reread, &found] {
                assert_eq!(
                    to_string(&values[name], &Options::wire().sort_keys(true)).unwrap(),
                    expected,
                    "{label}"
                );
            }
            os.take();
        }
    }
}

#[test]
fn strict_edits_stop_at_the_first_refusal() {
    let scratch = Scratch::new("order");
    let path = scratch.settings();
    let original = br#"{"theme":"dark"}"#;
    fs::write(&path, original).unwrap();
    let os = Paths::default();
    for (case, input, message, calls) in [
        (
            "non-finite decimal",
            r#"{"detection_lookback_hours":Infinity}"#,
            "invalid value for detection_lookback_hours",
            &[][..],
        ),
        (
            "bad field before home lookup",
            r#"{"theme":null,"codex_homes":[{"path":"C:/sample","alias":"Work"}]}"#,
            "invalid value for theme",
            &[][..],
        ),
        (
            "bad field after home lookup",
            r#"{"codex_homes":[{"path":"C:/sample","alias":"Work"}],"theme":null}"#,
            "invalid value for theme",
            &["normcase C:\\sample"][..],
        ),
        (
            "unknown keys before any field validation",
            r#"{"codex_homes":[{"path":"C:/sample","alias":"Work"}],"theme":null,"zzz":1,"aaa":2}"#,
            "unknown setting: aaa, zzz",
            &[][..],
        ),
        (
            "missing nested key stops the list",
            r#"{"codex_homes":[{"path":"C:/first","alias":"First"},{"path":"C:/bad"},{"path":"C:/third","alias":"Third"}]}"#,
            "invalid value for codex_homes",
            &["normcase C:\\first"][..],
        ),
        (
            "malformed nested key stops the list",
            r#"{"codex_homes":[{"path":"C:/first","alias":"First"},{"path":"C:/bad","alias":false},{"path":"C:/third","alias":"Third"}]}"#,
            "invalid value for codex_homes",
            &["normcase C:\\first"][..],
        ),
    ] {
        let error = settings::update(&os, &path, &parse(input)).unwrap_err();
        assert_eq!(error.class(), "SettingsError", "{case}");
        assert_eq!(error.message(), Str::lit(message), "{case}");
        assert_eq!(os.take(), calls, "{case}");
        assert_eq!(fs::read(&path).unwrap(), original, "{case}");
    }

    let clean = settings::validate_update(&os, &parse(r#"{"theme":"dark","notifications":false}"#))
        .unwrap();
    assert_eq!(
        to_string(&Value::Object(clean), &Options::wire()).unwrap(),
        r#"{"theme": "dark", "notifications": false}"#,
    );
    assert_eq!(os.take(), Vec::<String>::new());
}

#[test]
fn unrelated_edit_stops_after_reading_an_unusable_file() {
    let scratch = Scratch::new("unusable");
    let path = scratch.settings();
    let os = Paths::default();
    let huge_digits = format!(r#"{{"detection_lookback_hours":{}}}"#, "9".repeat(4301));
    for (case, input, expected) in [
        (
            "malformed JSON",
            r#"{"theme":}"#,
            SettingsError::Unreadable {
                reason: "JSONDecodeError".into(),
                transient: false,
            },
        ),
        (
            "too many integer digits",
            &huge_digits,
            SettingsError::Unreadable {
                reason: "ValueError".into(),
                transient: false,
            },
        ),
        (
            "future version",
            r#"{"config_version":99,"theme":"dark"}"#,
            refused("the settings file is from a newer version"),
        ),
    ] {
        fs::write(&path, input).unwrap();
        if case == "future version" {
            assert_eq!(
                field(&settings::read(&os, &path).unwrap(), "theme"),
                r#""dark""#
            );
        } else {
            assert_eq!(settings::read(&os, &path), Err(expected.clone()), "{case}");
        }
        assert_eq!(os.take(), ["is_symlink"], "{case}");
        assert_eq!(
            settings::update(&os, &path, &edit_other()),
            Err(expected),
            "{case}"
        );
        assert_eq!(os.take(), ["is_symlink"], "{case}");
        assert_eq!(fs::read(&path).unwrap(), input.as_bytes(), "{case}");
    }
}

#[test]
fn damaged_settings_never_supply_action_defaults() {
    let scratch = Scratch::new("shape");
    let path = scratch.settings();
    let os = Paths::default();
    assert_eq!(settings::read(&os, &path).unwrap(), settings::defaults());
    for input in [
        "[]",
        "null",
        "7",
        r#"{"config_version":18446744073709551616,"theme":"dark"}"#,
    ] {
        fs::write(&path, input).unwrap();
        assert!(
            matches!(
                settings::read(&os, &path),
                Err(SettingsError::Unreadable {
                    transient: false,
                    ..
                })
            ),
            "{input}"
        );
        assert!(settings::update(&os, &path, &edit_other()).is_err());
        assert_eq!(fs::read(&path).unwrap(), input.as_bytes());
    }
}
