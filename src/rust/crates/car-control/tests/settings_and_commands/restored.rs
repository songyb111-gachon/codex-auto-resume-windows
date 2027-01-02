use super::*;
use crate::answers::{key, record, thread};

const WORDS: &str =
    "{\"interruption_id\":\"ID\",\"thread_id\":\"THREAD\",\"text\":\"Run the tests first.\"}";

fn written(made: &Made, n: usize) {
    let asked = WORDS.replace("ID", &key(n)).replace("THREAD", &thread(n));
    assert_eq!(
        done(made, "once-words", &asked).get("set"),
        Some(&Value::Bool(true))
    );
}

fn kept(made: &Made, n: usize) -> bool {
    let asked = format!("{{\"interruption_id\":\"{}\"}}", key(n));
    done(made, "once-words", &asked).get("set") == Some(&Value::Bool(true))
}

#[test]
fn restore_defaults_takes_every_message_the_person_wrote() {
    let made = twin_common::made("restore-words");
    record(&made, 1, &[]);
    record(&made, 2, &[]);
    done(
        &made,
        "conversation-message",
        &format!(
            "{{\"thread_id\":\"{}\",\"text\":\"For this one.\"}}",
            thread(1)
        ),
    );
    done(&made, "update", "{\"custom_message\":\"For all.\"}");
    written(&made, 1);
    written(&made, 2);

    // Codex may ask for the defaults; the words written in the Dashboard are not its to take.
    told(&made, "restore_default_settings", "{}");
    assert!(kept(&made, 1) && kept(&made, 2));

    done(&made, "defaults", "null");
    assert!(
        !kept(&made, 1) && !kept(&made, 2),
        "the words for this time"
    );
    let saved = done(&made, "settings", "{}");
    assert_eq!(saved.get("custom_message"), Some(&Value::Null));
    let conversations = saved.get("custom_message_by_thread");
    assert!(
        !matches!(conversations, Some(Value::Object(map)) if !map.is_empty()),
        "{conversations:?}"
    );
    assert!(!std::path::Path::new(&made.control.paths.once_words_file).exists());
}

#[test]
fn words_that_are_going_out_now_keep_the_restore_waiting() {
    let made = twin_common::made("restore-sending");
    record(&made, 1, &[]);
    record(&made, 2, &[]);
    written(&made, 1);
    written(&made, 2);
    done(&made, "update", "{\"custom_message\":\"For all.\"}");
    let set = |state: &str| {
        crate::answers::open(&made)
            .execute(
                "UPDATE interruptions SET state = ?1 WHERE interruption_id = ?2",
                [state, &key(1)],
            )
            .unwrap();
    };
    set("submitting");
    let _ = ask(&made, "defaults", "null");
    assert!(
        kept(&made, 1),
        "its launch may still fail and put them back"
    );
    // Nothing was half done.
    assert!(kept(&made, 2));
    let saved = done(&made, "settings", "{}");
    assert_eq!(saved.get("custom_message"), Some(&Value::from("For all.")));
    set("waiting_reset");
    done(&made, "defaults", "null");
    assert!(!kept(&made, 1) && !kept(&made, 2));
}
