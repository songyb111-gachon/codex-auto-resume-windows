//! Settings saved, checked and restored with odd values, under an administrator's keys, and over files that cannot be
//! read; and what a front end is told when the machine refuses a call. Recorded before this layer's errors had kinds
//! of their own (tests/data/control_settings*.txt).

mod answers;
mod twin_common;

use answers::{Answers, open, record, thread};
use car_control::error::{ControlError, Failure};
use car_control::host::Raised;

const ODD: &[&str] = &[
    "null",
    "false",
    "true",
    "0",
    "-1",
    "1.5",
    "3",
    "1e400",
    "123456789012345678901234567890",
    "\"\"",
    "\"  \"",
    "\"\\ud800\"",
    "\"on\"",
    "[]",
    "[\"x\"]",
    "[null]",
    "{}",
    "{\"a\":1}",
];

fn file(made: &twin_common::Made) -> String {
    std::fs::read(made.control.settings_path()).map_or_else(
        |error| format!("{:?}", error.kind()),
        |bytes| String::from_utf8_lossy(&bytes).replace(['\r', '\n'], ""),
    )
}

#[test]
fn every_kind_of_odd_setting_is_taken_or_refused_as_before() {
    let made = twin_common::made("settings-odd");
    let mut answers = Answers::new(&made);
    let control = &made.control;
    record(&made, 1, &[]);
    for name in [
        "observe_only",
        "max_recovery_attempts",
        "custom_message",
        "custom_message_by_thread",
        "codex_homes",
        "notices_stay",
        "quiet_hours_start",
        "interface_language",
        "project_keys_always",
        "home_suggestions_dismissed",
        "nobody",
    ] {
        for odd in ODD {
            answers.ask(
                control,
                "check-setting",
                &format!("{{\"name\":\"{name}\",\"value\":{odd}}}"),
            );
            answers.ask(control, "update", &format!("{{\"{name}\":{odd}}}"));
        }
        answers.say(&file(&made));
        answers.ask(control, "defaults", "{}");
    }
    for name in ODD {
        answers.ask(
            control,
            "check-setting",
            &format!("{{\"name\":{name},\"value\":1}}"),
        );
    }
    answers.ask(control, "check-setting", "{}");
    answers.ask(control, "check-setting", "{\"name\":\"observe_only\"}");
    answers.held(
        "control_settings_odd",
        include_str!("data/control_settings_odd.txt"),
    );
}

#[test]
fn messages_and_lists_keep_their_order_and_their_limits() {
    let made = twin_common::made("settings-lists");
    let mut answers = Answers::new(&made);
    let control = &made.control;
    for odd in ODD {
        for argument in [
            format!("{{\"thread_id\":{odd},\"text\":\"go on\"}}"),
            format!("{{\"thread_id\":\"{}\",\"text\":{odd}}}", thread(1)),
        ] {
            answers.ask(control, "conversation-message", &argument);
        }
    }
    for n in 1..=51 {
        let argument = format!("{{\"thread_id\":\"{}\",\"text\":\"go on {n}\"}}", thread(n));
        answers.ask(control, "conversation-message", &argument);
    }
    let argument = format!("{{\"thread_id\":\"{}\",\"text\":null}}", thread(3));
    answers.ask(control, "conversation-message", &argument);
    answers.say(&file(&made));
    let folder = made.folder.to_string_lossy().replace('\\', "\\\\");
    std::fs::create_dir(made.folder.join("one")).unwrap();
    std::fs::create_dir(made.folder.join("two")).unwrap();
    let home = |name: &str| format!("{{\"alias\":\"{name}\",\"path\":\"{folder}\\\\{name}\"}}");
    for list in [
        format!("[{},{}]", home("one"), home("two")),
        format!("[{}]", home("two")),
        format!("[{},{}]", home("two"), home("two")),
        format!("[{}]", home("gone")),
        format!("[{},5]", home("one")),
        "[{\"alias\":\"x\"}]".to_owned(),
        "[]".into(),
    ] {
        answers.ask(control, "update", &format!("{{\"codex_homes\":{list}}}"));
        answers.ask(control, "status", "{}");
    }
    // A kind of notice only a newer version knows stays in the file.
    std::fs::write(
        control.settings_path(),
        "{\"notices_stay\":[\"from_later\",\"needs_you\",\"needs_you\",5]}",
    )
    .unwrap();
    answers.ask(control, "update", "{\"notices_stay\":[]}");
    answers.ask(control, "update", "{\"notices_stay\":[\"needs_you\"]}");
    answers.say(&file(&made));
    answers.held(
        "control_settings_lists",
        include_str!("data/control_settings_lists.txt"),
    );
}

#[test]
fn a_file_or_a_state_that_cannot_be_read_or_written_is_told_as_before() {
    let mut answers: Option<Answers> = None;
    for (name, text) in [
        ("absent", None),
        ("empty", Some("")),
        ("cut", Some("{\"observe_only\":true")),
        ("list", Some("[1]")),
        ("null", Some("null")),
        (
            "newer",
            Some("{\"settings_version\":999,\"observe_only\":true,\"later\":1}"),
        ),
        (
            "odd",
            Some("{\"observe_only\":\"yes\",\"max_recovery_attempts\":\"many\",\"codex_homes\":7}"),
        ),
        ("folder", Some("folder")),
    ] {
        for (state, damage) in [
            ("whole", ""),
            ("newer state", "PRAGMA user_version=99"),
            ("no settings row", "DELETE FROM settings"),
            ("no records", "DROP TABLE interruptions"),
        ] {
            for managed in [false, true] {
                let made = twin_common::made(&format!(
                    "settings-files-{name}-{}-{managed}",
                    state.replace(' ', "-")
                ));
                record(&made, 1, &[]);
                if !damage.is_empty() {
                    open(&made).execute_batch(damage).unwrap();
                }
                match text {
                    Some("folder") => std::fs::create_dir(made.control.settings_path()).unwrap(),
                    Some(text) => std::fs::write(made.control.settings_path(), text).unwrap(),
                    None => {}
                }
                if managed {
                    let mut held = made.host.policy.lock().unwrap();
                    held.force_observe_only = true;
                    held.max_recovery_attempts = Some(2);
                }
                let mut found = Answers::new(&made);
                found.head(&format!("{name}, {state}, managed {managed}"));
                for (command, argument) in [
                    ("settings", "{}"),
                    ("settings", "{\"editing\":true}"),
                    ("describe", "{}"),
                    ("update", "{\"observe_only\":true}"),
                    ("update", "{\"observe_only\":false}"),
                    ("update", "{\"max_recovery_attempts\":9}"),
                    ("update", "{\"observe_only\":3,\"nobody\":1}"),
                    ("status", "{}"),
                    ("status", "{\"editing\":true}"),
                    ("defaults", "{}"),
                    ("settings", "{}"),
                    ("compatibility", "{}"),
                    ("compat-import", "{\"path\":\"x\"}"),
                    ("compat-refresh", "{}"),
                    ("detection-check", "{}"),
                    ("start-watcher", "{}"),
                    ("stop-watcher", "{}"),
                    ("demo", "{}"),
                    ("startup", "{\"enabled\":true}"),
                    ("startup", "{\"enabled\":null}"),
                    ("plugin-copy", "{}"),
                    ("host-app", "{}"),
                ] {
                    // The schema is long and says nothing of the file: once is enough.
                    if command == "describe" && !(state == "whole" && name == "absent") {
                        continue;
                    }
                    found.ask(&made.control, command, argument);
                }
                found.say(&file(&made));
                match &mut answers {
                    Some(all) => all.append(found),
                    None => answers = Some(found),
                }
            }
        }
    }
    answers.unwrap().held(
        "control_settings_files",
        include_str!("data/control_settings_files.txt"),
    );
}

#[test]
fn a_refusal_carried_through_the_machine_comes_back_whole() {
    let made = twin_common::made("settings-carried");
    let mut answers = Answers::new(&made);
    for (message, code) in [
        ("busy", "state_busy"),
        ("", ""),
        ("two\u{1f}parts", "newer_state"),
        ("line\nbreak", "never registered"),
    ] {
        let first = ControlError::new(message, code);
        let carried = Raised::control(&first);
        assert_eq!(carried.as_control().as_ref(), Some(&first));
        answers.say(&format!("{message:?} {code:?} => {first:?}"));
    }
    for (class, message) in [
        ("ControlError", "no mark in it"),
        ("OSError", "state_busy\u{1f}not a refusal"),
        ("", ""),
        ("SomethingOfItsOwn", "x"),
    ] {
        let raised = Raised::new(class, message);
        assert_eq!(raised.as_control(), None);
        answers.say(&format!("{} {}", raised.class, raised.message));
    }
    // A failure leaves the rescan under the name it had.
    match made.control.rescan("gui", true) {
        Err(Failure::Other(class)) => answers.say(&class),
        other => panic!("{other:?}"),
    }
    answers.held(
        "control_settings_carried",
        include_str!("data/control_settings_carried.txt"),
    );
}
