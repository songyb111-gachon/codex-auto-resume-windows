//! The Dashboard and the watcher share only the scratch store.
#[path = "../examples/advtime/common.rs"]
#[allow(dead_code)]
mod common;

use car_adv_store::state::arming::Move;
use car_machine::json::{Map, Value};
use common::Case;

const THREAD: &str = "11111111-1111-4111-8111-111111111111";
const CLIENT: &str = "22222222-2222-4222-8222-222222222222";

fn scratch(name: &str, check: impl FnOnce(&Case)) {
    let dir = std::env::temp_dir().join(format!(
        "car-v0629-mcht-{name}-{}",
        car_platform::ipc_pipe::uuid4()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut setup = Map::new();
    setup.insert("home".into(), Value::from(dir.to_str().unwrap()));
    let case = Case::new(&setup);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&case)));
    case.close();
    std::fs::remove_dir_all(dir).unwrap();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

fn rearm(all: bool) {
    scratch("off", |case| {
        let state = &case.held.state;
        let dashboard = Move {
            actor: Value::from("dashboard"),
            ..Default::default()
        };
        let change = |to: &str| {
            state
                .move_capability(&Value::from("steer_send"), &Value::from(to), &dashboard)
                .unwrap()
        };
        change("armed");
        let id = state
            .add_steer(
                &Value::from(THREAD),
                &Value::from("Please check."),
                &Value::from(CLIENT),
                &Value::Null,
                &Value::Null,
            )
            .unwrap();
        if all {
            state
                .all_off(
                    &dashboard.actor,
                    &Value::from(car_adv_machine::vocabulary::OffReason::ALL[0].as_str()),
                    &Value::Null,
                )
                .unwrap();
        } else {
            change("off");
        }
        change("armed");
        assert!(!state.claim_steer(&Value::from(id)).unwrap());
        assert_eq!(
            state.steers(&Value::from(0)).unwrap()[0].get("reason"),
            Some(&Value::from("turned_off"))
        );
    });
}

#[test]
fn off_ends_requested_steers_without_a_tick() {
    rearm(false);
}
#[test]
fn all_off_ends_requested_steers_without_a_tick() {
    rearm(true);
}

#[test]
fn two_writers_cannot_add_to_the_same_conversation() {
    scratch("double", |case| {
        let state = &case.held.state;
        let add = |key: &str| {
            state.add_chat(
                &Value::from(THREAD),
                &Value::from("Draft"),
                &Value::from(key.repeat(64)),
                &Value::Null,
            )
        };
        add("a").unwrap();
        assert!(add("b").is_err());
        assert_eq!(
            state
                .chats(&Value::Null, &Value::Bool(true), &Value::from(50))
                .unwrap()
                .len(),
            1
        );
    });
}

#[test]
fn pruning_bounds_old_and_excess_finished_chats_but_keeps_pending() {
    use car_adv_store::state::journal::{EVENT_LIMIT, prune};
    scratch("prune", |case| {
        let state = &case.held.state;
        let pending = state
            .add_chat(
                &Value::from(THREAD),
                &Value::from("Draft"),
                &Value::from("f".repeat(64)),
                &Value::from(1),
            )
            .unwrap();
        state
            .writing(|db| {
                db.execute_batch(&format!(
                    "WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n < {})
                INSERT INTO chat_messages(thread_id,state,record_id,created_at,finished_at)
                SELECT '{THREAD}','done',printf('%064x',n),10000000,10000000 FROM seq",
                    EVENT_LIMIT + 2
                ))
                .unwrap();
                prune(db, 10000001.)?;
                let count = || {
                    db.query_row("SELECT count(*) FROM chat_messages", [], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap()
                };
                assert_eq!(count(), EVENT_LIMIT + 1);
                prune(db, 20000000.)?;
                assert_eq!(count(), 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(
            state
                .chats(&Value::Null, &Value::Bool(true), &Value::from(50))
                .unwrap()[0]
                .get("chat_id"),
            Some(&Value::from(pending))
        );
    });
}

#[test]
fn a_new_pc_cannot_claim_another_pcs_alias() {
    use car_adv::engine::fleet;
    scratch("alias", |case| {
        let target = std::path::Path::new(&case.paths.home).join("Desk.json");
        std::fs::write(
            &target,
            r#"{"format":"codex-auto-resume/fleet/1","alias":"Desk","written_at":123}"#,
        )
        .unwrap();
        let ours = fleet::ours(&target, "Desk", &Value::Null).unwrap();
        let removed = fleet::remove_old_name(&case.paths.home, "Desk");
        assert_eq!((ours, removed, target.exists()), (false, false, true));
        assert!(!fleet::ours(&target, "Desk", &Value::from(124)).unwrap());
    });
}

#[test]
fn a_partial_delete_is_not_success() {
    scratch("accounts", |case| {
        let store = car_adv_control::control::autoswitch::saved(&case.paths);
        std::fs::create_dir_all(&store.directory).unwrap();
        let kept = store.directory.join("1111111111111111.dat");
        std::fs::create_dir(&kept).unwrap();
        std::fs::write(store.directory.join("2222222222222222.dat"), b"test").unwrap();
        assert!(store.delete_all(None).is_err());
        assert_eq!(store.ids(), ["1111111111111111"]);
    });
}

#[test]
fn folder_failure_rolls_back_alias_and_generation() {
    scratch("fleet", |case| {
        let state = &case.held.state;
        let cap = Value::from("fleet_view");
        state
            .save_fleet(&"A".into(), &"old".into(), &0.into())
            .unwrap();
        let before = state.wordings(&cap).unwrap();
        let generation = state.meta().unwrap()["generation"].clone();
        state.writing(|db|{
            db.execute_batch("CREATE TRIGGER fail_folder BEFORE INSERT ON wordings WHEN NEW.words='new' BEGIN SELECT RAISE(ABORT,'busy'); END").unwrap();
            Ok(())
        }).unwrap();
        assert!(
            state
                .save_fleet(&"B".into(), &"new".into(), &generation)
                .is_err()
        );
        assert_eq!(state.wordings(&cap).unwrap(), before);
        assert_eq!(state.meta().unwrap()["generation"], generation);
    });
}

#[test]
fn readding_a_credit_window_never_reuses_a_spent_occasion() {
    use car_adv::engine::resetwatch::{Resets, Watch, blank};
    scratch("credit", |case| {
        let state = &case.held.state;
        let (bucket, minutes) = (Value::from("codex"), Value::from(300));
        state
            .add_credit_spend(
                &1.into(),
                &bucket,
                &minutes,
                &1.into(),
                &CLIENT.into(),
                &Value::Null,
            )
            .unwrap()
            .unwrap();
        let mut old = blank(&bucket, &minutes);
        old.insert("hits".into(), 1.into());
        let weekly = blank(&bucket, &10080.into());
        state
            .save_windows(&Value::Array(vec![old.into(), weekly.clone().into()]))
            .unwrap();
        state
            .save_windows(&Value::Array(vec![weekly.into()]))
            .unwrap();
        use car_adv::engine::supervise::Direct;
        let held = case.held.clone();
        let resets = Resets {
            bound: car_adv::engine::usage::Bound::new(std::sync::Arc::new(move |act| {
                held.scoped(act);
                true
            })),
        };
        let watch = Watch {
            resets: &resets,
            reader: None,
            early: false,
            light: false,
            keep_credits: true,
        };
        let rows = watch.rows(&[blank(&bucket, &minutes)]).unwrap();
        assert_eq!(rows[0].1["hits"], Value::from(1));
    });
}

#[test]
fn a_restarted_chat_knows_which_queued_item_to_withdraw() {
    scratch("withdraw", |case| {
        let state = &case.held.state;
        let key = Value::from("a".repeat(64));
        state
            .add_chat(&THREAD.into(), &"draft".into(), &key, &Value::Null)
            .unwrap();
        state
            .chat_queue_moved(
                &key,
                &"sent".into(),
                &Value::Null,
                &Value::Null,
                &CLIENT.into(),
            )
            .unwrap();
        state.close();
        let row = state.chats_in_flight().unwrap().remove(0);
        let record = car_adv::engine::chat::watched(&row.into(), 1800000200., &[])
            .unwrap()
            .unwrap();
        let Value::Object(record) = record else {
            panic!()
        };
        assert_eq!(record["withdraw"], Value::Bool(true));
        assert_eq!(record["queue_id"], Value::from(CLIENT));
    });
}
