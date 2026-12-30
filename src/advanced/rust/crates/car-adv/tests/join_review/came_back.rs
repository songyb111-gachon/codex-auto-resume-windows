//! A message whose claim came back once goes on, waits and ends like any other.
use super::saved_home::{On, drive};
use super::*;
use car_adv_codex::codex::inuse;
use car_adv_store::state::prompts::When;

/// Two messages due in one conversation, the first of them claimed and given back `ago` seconds ago.
fn returned(runtime: &Runtime, ago: f64, while_running: &str) -> [Value; 2] {
    drive(runtime, "First");
    let (_, home) = inuse::told(Some(&runtime.paths.home)).unwrap();
    let state = &runtime.state;
    let now = runtime.now();
    let ids = ["first", "second"].map(|words| {
        let when = When {
            home: text(&home),
            while_running: text(while_running),
            at: now.into(),
            ..When::default()
        };
        let id = state.add_prompt(&text(THREAD), &text(words), &text("at_time"), &when);
        Value::from(id.unwrap())
    });
    let offered = core_takes(runtime, &On).unwrap();
    assert_eq!(field(&offered[0], "words"), text("first"));
    let row = offered[0].clone().into_object().unwrap();
    core_asks(runtime, &row, &["claim"]);
    let key = field(&offered[0], "record_id");
    let none = Value::Null;
    state
        .prompt_moved(&key, &text("released"), &now.into(), &none, &none, &none)
        .unwrap()
        .unwrap();
    // The PC was off since, or the limit was used up.
    let db = rusqlite::Connection::open(&state.path).unwrap();
    db.execute_batch(&format!(
        "UPDATE records SET created_at=created_at-{ago}, finished_at=finished_at-{ago};
         UPDATE prompts SET created_at=created_at-{ago}, due_at=due_at-{ago} WHERE prompt_id=1;"
    ))
    .unwrap();
    let rows = state.prompts(&none, &none).unwrap();
    assert!(rows[0].contains_key("retry_at"), "it is still a return");
    ids
}

#[test]
fn a_message_that_came_back_expires_and_lets_the_next_one_go() {
    scratch("back-expires", &["prompt_queue"], |runtime| {
        let [first, _] = returned(runtime, 90_000., "queue");
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let row = runtime.state.prompt(&first).unwrap().unwrap();
        assert_eq!(
            (&row["state"], &row["reason"]),
            (&text("done"), &text("expired"))
        );
        let next = core_takes(runtime, &On).unwrap();
        assert_eq!(next.len(), 1);
        assert_eq!(field(&next[0], "words"), text("second"));
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn a_message_that_came_back_says_that_a_turn_is_running() {
    TURN.set(Some(false));
    scratch("back-turn", &["prompt_queue"], |runtime| {
        let [first, _] = returned(runtime, 100., "wait");
        TURN.set(Some(true));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let row = runtime.state.prompt(&first).unwrap().unwrap();
        assert_eq!(
            (&row["state"], &row["reason"]),
            (&text("ready"), &text("turn_running"))
        );
        inuse::forget(&runtime.paths.home);
    });
}
