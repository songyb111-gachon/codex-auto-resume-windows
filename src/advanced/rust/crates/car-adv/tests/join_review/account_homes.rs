use super::*;
use car_adv::engine::account::{AccountWatch, SaltStore, Seams};
use car_adv_codex::codex::authfile::Fault;

struct Salt;
impl SaltStore for Salt {
    fn read(&self, _: &str, _: &str) -> Result<Option<String>, Fault> {
        Ok(Some("a".repeat(32)))
    }
    fn write(&self, _: &str, _: &str, _: &str) -> Result<(), Fault> {
        Ok(())
    }
    fn delete(&self, _: &str, _: &str) -> Result<bool, Fault> {
        Ok(true)
    }
}

fn see(runtime: &Runtime, name: &'static str, at: f64) -> Result<(), Fault> {
    let state = &runtime.state;
    let scoped = Scoped {
        state,
        capability: text("account_switch"),
        on: Some(&|| true),
        verdict: None,
        armed: None,
    };
    AccountWatch::new(Seams {
        read: Box::new(move || {
            Value::Object(fields([("present", true.into()), ("kind", text(name))]))
        }),
        secrets: Box::new(Salt),
        hold: Box::new(|_, _| Ok(0)),
        ours: Box::new(|_, _| true),
        tokens: state.tokens.clone(),
    })
    .look(&scoped, &On, at)
}

#[test]
fn another_home_cannot_certify_a_change() {
    AT.set(Some(SEEN));
    for (case, visit) in [("indirect", true), ("direct", false)] {
        scratch(case, &["reset_message", "account_switch"], |runtime| {
            let id = counting(runtime, 1);
            assert_eq!(offered(runtime), 0);
            see(runtime, "x", SEEN).unwrap();
            if visit {
                drive(runtime, "Second");
                see(runtime, "y", SEEN + 60.).unwrap();
                assert_eq!(rule(runtime, &id)["state"], text("counting"));
                drive(runtime, "First");
            }
            see(runtime, "y", SEEN + 120.).unwrap();
            assert_eq!(rule(runtime, &id)["state"], text("held"));
            assert_eq!(
                runtime.state.account_seen().unwrap().unwrap()["read_at"],
                (SEEN + 120.).into()
            );
            inuse::forget(&runtime.paths.home);
        });
    }
}

#[test]
fn legacy_account_belongs_to_first_home() {
    AT.set(Some(SEEN));
    scratch(
        "old-account",
        &["reset_message", "account_switch"],
        |runtime| {
            let id = counting(runtime, 1);
            runtime
                .state
                .save_account_seen(&text("1234567890abcdef"), &Value::Null, &SEEN.into())
                .unwrap();
            see(runtime, "x", SEEN + 1.).unwrap();
            assert_eq!(rule(runtime, &id)["state"], text("held"));
            inuse::forget(&runtime.paths.home);
        },
    );
}

fn unfinished(mode: &str) {
    AT.set(Some(SEEN));
    scratch(
        &format!("hold-{mode}"),
        &["reset_message", "account_switch"],
        |runtime| {
            let original = counting(runtime, 2);
            let state = &runtime.state;
            let db = rusqlite::Connection::open(&state.path).unwrap();
            db.execute("UPDATE windows SET resets=1", []).unwrap();
            see(runtime, "x", SEEN).unwrap();
            if mode == "shadow" {
                db.execute_batch("CREATE TRIGGER fail_hold BEFORE UPDATE ON account_seen BEGIN SELECT RAISE(ABORT,'busy'); END").unwrap();
            } else {
                db.execute_batch("CREATE TRIGGER fail_hold BEFORE UPDATE ON reset_rules WHEN NEW.state='held' BEGIN SELECT RAISE(ABORT,'busy'); END").unwrap();
            }
            assert!(see(runtime, "y", SEEN + 10.).is_err());
            assert_eq!(
                state.mark("account_switch", "holds_pending").unwrap(),
                Some(1)
            );
            db.execute_batch("DROP TRIGGER fail_hold").unwrap();
            AT.set(Some(SEEN + 20.));
            let newer = state
                .add_reset_rule(
                    &text("reset_message"),
                    &text("codex"),
                    &300.into(),
                    &1.into(),
                    &false.into(),
                    &false.into(),
                    &text("22222222-2222-4222-8222-222222222222"),
                    &text("new message"),
                    &text(&"b".repeat(64)),
                    &Value::Null,
                )
                .unwrap();
            if mode == "armed" {
                see(runtime, "y", SEEN + 30.).unwrap();
            } else if mode == "away" {
                drive(runtime, "Second");
                see(runtime, "z", SEEN + 30.).unwrap();
                drive(runtime, "First");
                see(runtime, "y", SEEN + 40.).unwrap();
            } else {
                let shadow = mode == "shadow";
                db.execute(
                    "UPDATE arming SET state=? WHERE capability='account_switch'",
                    [if shadow { "shadow" } else { "off" }],
                )
                .unwrap();
                if mode == "downgrade" {
                    db.execute("DELETE FROM account_seen", []).unwrap();
                }
                if shadow {
                    let _ = runtime.tick(&On).unwrap();
                } else {
                    car_adv::engine::account::forget(state, &Salt).unwrap();
                }
            }
            assert_eq!(state.mark("account_switch", "holds_pending").unwrap(), None);
            let old = rule(runtime, &original);
            assert_eq!(old["state"], text("held"));
            assert_eq!(old["ordinal"], 1.into());
            assert_eq!(old["words"], text("after the reset"));
            assert_eq!(rule(runtime, &newer.into())["state"], text("counting"));
            assert!(look(runtime, RESET as i64));
            assert_eq!(
                rule(runtime, &newer.into())["base"],
                1.into(),
                "the new message starts at the current reset count"
            );
            inuse::forget(&runtime.paths.home);
        },
    );
}

#[test]
fn watch_completes_the_hold() {
    unfinished("shadow");
}
#[test]
fn off_completes_the_hold() {
    unfinished("off");
}
#[test]
fn a_deleted_legacy_row_does_not_keep_the_fence() {
    unfinished("downgrade");
}
#[test]
fn a_retry_only_holds_rules_present_at_the_change() {
    unfinished("armed");
}
#[test]
fn a_retry_after_switching_keeps_the_original_decision() {
    unfinished("away");
}
