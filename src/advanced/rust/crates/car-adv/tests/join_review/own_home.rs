//! A chat message and a message at a reset go only in the Codex home they were written for, as a scheduled one does: a
//! copied home has the same conversation ids.
use super::saved_home::{On, drive};
use super::*;
use car_adv_codex::codex::inuse;
use car_adv_store::ledger::Answer;
#[path = "stop_origin.rs"]
mod stop_origin;

pub(super) fn chat(runtime: &Runtime, words: &str) {
    let sent = ask(
        runtime,
        "advanced-chat-send",
        fields([
            ("thread_id", text(THREAD)),
            ("words", text(words)),
            ("generation", generation(runtime)),
        ]),
    );
    done(&sent);
}

fn at_a_reset(runtime: &Runtime, words: &str) -> Value {
    let made = ask(
        runtime,
        "advanced-reset-add",
        fields([
            ("kind", text("message")),
            ("bucket", text("codex")),
            ("minutes", 300.into()),
            ("ordinal", 1.into()),
            ("thread_id", text(THREAD)),
            ("words", text(words)),
            ("generation", generation(runtime)),
        ]),
    );
    done(&made);
    let rule = field(&made, "rule");
    let due = vec![
        ("state".to_owned(), text("ready")),
        ("due_at".to_owned(), Value::Float(runtime.now())),
    ];
    let state = &runtime.state;
    assert!(state.change_rule(&rule, &Value::Null, &due).unwrap());
    rule
}

fn taken(runtime: &Runtime) -> Vec<Value> {
    let rows = core_takes(runtime, &On).unwrap();
    rows.iter().map(|row| field(row, "words")).collect()
}

#[test]
fn a_chat_message_goes_only_in_the_home_it_was_written_for() {
    scratch("own-chat", &["codex_chat"], |runtime| {
        drive(runtime, "First");
        chat(runtime, "for the first");
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(offered.len(), 1);
        drive(runtime, "Second");
        assert!(taken(runtime).is_empty());
        let row = offered[0].clone().into_object().unwrap();
        assert_eq!(core_answers(runtime, &row, "claim"), Answer::Hold);
        // The conversation of the same id here has a message of its own.
        chat(runtime, "for the second");
        assert_eq!(taken(runtime), [text("for the second")]);
        drive(runtime, "First");
        assert_eq!(core_takes(runtime, &On).unwrap(), offered);
        assert_eq!(core_answers(runtime, &row, "claim"), Answer::Defer);
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn a_message_at_a_reset_goes_only_in_the_home_it_was_written_for() {
    scratch("own-reset", &["reset_message"], |runtime| {
        drive(runtime, "First");
        at_a_reset(runtime, "after the reset");
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(offered.len(), 1);
        drive(runtime, "Second");
        assert!(taken(runtime).is_empty());
        let row = offered[0].clone().into_object().unwrap();
        assert_eq!(core_answers(runtime, &row, "claim"), Answer::Hold);
        let list = ask(runtime, "advanced-resets", Map::new());
        let Value::Array(ref rows) = field(&list, "rules") else {
            panic!("{list:?}")
        };
        assert_eq!(
            field(&rows[0], "reason_key"),
            text("homes.state.other_home")
        );
        drive(runtime, "First");
        assert_eq!(core_takes(runtime, &On).unwrap(), offered);
        inuse::forget(&runtime.paths.home);
    });
}

/// One an earlier version wrote names no home: it goes where the first look finds it, and nowhere else after that.
#[test]
fn an_older_chat_message_keeps_the_first_home_that_looked_at_it() {
    scratch("own-older", &["codex_chat"], |runtime| {
        let key = text(&"a".repeat(64));
        let state = &runtime.state;
        state
            .add_chat(&text(THREAD), &text("older"), &key, &Value::Null)
            .unwrap();
        drive(runtime, "First");
        assert_eq!(taken(runtime), [text("older")]);
        drive(runtime, "Second");
        assert!(taken(runtime).is_empty());
        inuse::forget(&runtime.paths.home);
    });
}

/// One on its way is not looked for among the other home's messages, and a day later its end is not known.
#[test]
fn one_in_flight_in_another_home_is_not_looked_for_here() {
    scratch("own-flight", &["codex_chat"], |runtime| {
        let at = 1_800_000_000.0;
        AT.set(Some(at));
        drive(runtime, "First");
        chat(runtime, "sent there");
        let offered = core_takes(runtime, &On).unwrap();
        let row = offered[0].clone().into_object().unwrap();
        core_asks(runtime, &row, &["claim", "launch"]);
        assert_eq!(core_takes(runtime, &On).unwrap().len(), 1, "watched");
        drive(runtime, "Second");
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        AT.set(Some(at + 86400.0));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let chats = runtime.state.chats(&Value::Null, &Value::Null, &50.into());
        assert_eq!(chats.unwrap()[0]["reason"], text("unknown"));
        inuse::forget(&runtime.paths.home);
    });
}
