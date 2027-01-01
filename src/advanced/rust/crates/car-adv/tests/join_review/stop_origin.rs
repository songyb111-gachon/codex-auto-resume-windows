use super::*;
use car_adv_store::state::origin::Origin;

fn scenario(name: &str, foreign: bool) {
    scratch(
        name,
        &["usage_meter", "usage_pause", "reset_message"],
        |runtime| {
            let now = 1_800_000_000.;
            AT.set(Some(now));
            drive(runtime, "First");
            let (_, home) = inuse::told(Some(&runtime.paths.home)).unwrap();
            let turn = "22222222-2222-4222-8222-222222222222";
            let key = text(&"a".repeat(64));
            let state = &runtime.state;
            assert!(
                state
                    .add_continuation(
                        &key,
                        &text("usage_pause"),
                        &text("after_reset"),
                        &text(THREAD),
                        &text("Continue."),
                        Origin {
                            ordinal: &42.into(),
                            home,
                            turn: turn.into()
                        },
                        &300.into(),
                        &Value::Null
                    )
                    .unwrap()
            );
            if foreign {
                drive(runtime, "Second");
            }
            let (_, here) = inuse::told(Some(&runtime.paths.home)).unwrap();
            let db = rusqlite::Connection::open(Path::new(&here).join("thread_history_1.sqlite"))
                .unwrap();
            db.execute_batch("CREATE TABLE thread_turns(thread_id,turn_id,status,error_json,completed_at,rollout_ordinal,final_agent_item_id,started_at);
            CREATE TABLE thread_items(thread_id,turn_id,item_type,item_json,rollout_ordinal);").unwrap();
            db.execute(
                "INSERT INTO thread_turns VALUES (?,?,'interrupted',NULL,1,42,NULL,0)",
                [THREAD, turn],
            )
            .unwrap();
            AT.set(Some(now + 60.));
            let rule = at_a_reset(runtime, "My message");
            if !foreign {
                assert!(taken(runtime).is_empty(), "the stop can still carry it");
                db.execute(
                    "UPDATE thread_turns SET turn_id='33333333-3333-4333-8333-333333333333'",
                    [],
                )
                .unwrap();
            }
            assert_eq!(taken(runtime), [text("My message")]);
            AT.set(Some(now + 9. * 86400.));
            assert!(taken(runtime).is_empty());
            assert_eq!(
                state.reset_rule(&rule).unwrap().unwrap()["reason"],
                text("expired")
            );
            assert_eq!(
                state.continuation(&key).unwrap().unwrap()["finished_at"],
                Value::Null
            );
            inuse::forget(&runtime.paths.home);
        },
    );
}

/// A message due behind a stop that waits for a later reset: kept while the history cannot be read or a newer turn only
/// just came, and given its day from the moment the stop ended.
#[test]
fn a_message_held_by_its_stop_keeps_its_day() {
    scratch(
        "stop-day",
        &["usage_meter", "usage_pause", "reset_message"],
        |runtime| {
            let now = 1_800_000_000.;
            AT.set(Some(now));
            drive(runtime, "First");
            let (_, home) = inuse::told(Some(&runtime.paths.home)).unwrap();
            let turn = "22222222-2222-4222-8222-222222222222";
            let key = text(&"a".repeat(64));
            let state = &runtime.state;
            let origin = Origin {
                ordinal: &42.into(),
                home: home.clone(),
                turn: turn.into(),
            };
            let (pause, after) = (text("usage_pause"), text("after_reset"));
            let words = text("Continue.");
            assert!(
                state
                    .add_continuation(
                        &key,
                        &pause,
                        &after,
                        &text(THREAD),
                        &words,
                        origin,
                        &300.into(),
                        &Value::Null
                    )
                    .unwrap()
            );
            AT.set(Some(now + 60.));
            let rule = at_a_reset(runtime, "My message");
            let reason = || state.reset_rule(&rule).unwrap().unwrap()["reason"].clone();
            let file = Path::new(&home).join("thread_history_1.sqlite");
            std::fs::write(&file, [b'x'; 8192]).unwrap();
            AT.set(Some(now + 2. * 86400.));
            assert!(taken(runtime).is_empty(), "held while nothing can be read");
            assert_ne!(reason(), text("expired"));
            std::fs::remove_file(&file).unwrap();
            let db = rusqlite::Connection::open(&file).unwrap();
            db.execute_batch("CREATE TABLE thread_turns(thread_id,turn_id,status,error_json,completed_at,rollout_ordinal,final_agent_item_id,started_at);
            CREATE TABLE thread_items(thread_id,turn_id,item_type,item_json,rollout_ordinal);").unwrap();
            db.execute(
                "INSERT INTO thread_turns VALUES (?,?,'completed',NULL,1,43,NULL,0)",
                [THREAD, "44444444-4444-4444-8444-444444444444"],
            )
            .unwrap();
            let _ = taken(runtime);
            assert_ne!(reason(), text("expired"), "the stop has still to end");
            let record = state.continuation(&key).unwrap().unwrap()["record_id"].clone();
            state.end_answer(&record, &pause, "superseded").unwrap();
            AT.set(Some(now + 2.5 * 86400.));
            assert_eq!(taken(runtime), [text("My message")]);
            AT.set(Some(now + 4. * 86400.));
            assert!(taken(runtime).is_empty());
            assert_eq!(reason(), text("expired"));
            inuse::forget(&runtime.paths.home);
        },
    );
}

#[test]
fn another_homes_stop_cannot_keep_a_message() {
    scenario("foreign-stop", true);
}

#[test]
fn replacing_the_stopped_turn_releases_the_message() {
    scenario("replaced-stop", false);
}
