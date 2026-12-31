//! A conversation switched off while the edition's state could not be written, and on again before anything looked.
use super::saved_home::{On, drive};
use super::*;
use car_adv_codex::codex::inuse;

#[test]
fn what_waited_when_the_conversation_went_off_never_goes() {
    scratch("off-owed", &["prompt_queue", "codex_chat"], |runtime| {
        drive(runtime, "First");
        done(&ask(
            runtime,
            "advanced-prompt-add",
            fields([
                ("thread_id", text(THREAD)),
                ("words", text("scheduled")),
                ("trigger", text("after_turn")),
                ("generation", generation(runtime)),
            ]),
        ));
        let state = &runtime.state;
        let key = text(&"a".repeat(64));
        state
            .add_chat(&text(THREAD), &text("chat"), &key, &Value::Null)
            .unwrap();
        let other = rusqlite::Connection::open(&state.path).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        // The switch itself is core's and was written; this edition's part cannot be.
        let _ = runtime.conversation_off(&text(THREAD));
        assert_eq!(
            state
                .prompts(&Value::Null, &Value::Bool(true))
                .unwrap()
                .len(),
            1
        );
        other.execute_batch("ROLLBACK").unwrap();
        // Switched on again before a look saw it off.
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let none = Value::Null;
        for row in [
            &state.prompts(&none, &none).unwrap()[0],
            &state.chats(&none, &none, &50.into()).unwrap()[0],
        ] {
            assert_eq!(row["state"], text("cancelled"));
            assert_eq!(row["reason"], text("conversation_off"));
        }
        inuse::forget(&runtime.paths.home);
    });
}
