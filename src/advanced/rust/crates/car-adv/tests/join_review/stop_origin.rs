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

#[test]
fn another_homes_stop_cannot_keep_a_message() {
    scenario("foreign-stop", true);
}

#[test]
fn replacing_the_stopped_turn_releases_the_message() {
    scenario("replaced-stop", false);
}
