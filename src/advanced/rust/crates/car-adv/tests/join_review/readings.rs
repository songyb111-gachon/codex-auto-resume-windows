use super::*;
use car_adv::engine::{
    resetwatch::{Resets, Watch},
    usage::Bound,
};
use car_adv_store::state::{AdvancedState, scoped::Scoped};

fn look(runtime: &Runtime, reset: i64) -> bool {
    let base = &runtime.state;
    let state = Arc::new(AdvancedState::new(
        base.paths.clone(),
        base.registry.clone(),
        Box::new(|| AT.get().unwrap()),
        base.tokens.clone(),
    ));
    let resets = Resets {
        bound: Bound::new(Arc::new(move |act| {
            act(&Scoped {
                state: &state,
                capability: text("reset_message"),
                on: Some(&|| true),
                verdict: None,
                armed: None,
            });
            true
        })),
    };
    let reply = car_machine::compat::loads(&reply(55, reset, 0, true)).unwrap();
    let mut reader = |_: &Value| Ok(field(&reply, "reply"));
    let mut watch = Watch {
        resets: &resets,
        reader: Some(&mut reader),
        early: true,
        light: false,
        keep_credits: false,
    };
    watch
        .step(None, true)
        .is_ok_and(|step| step.reading.is_some())
}

#[test]
fn a_different_home_cannot_close_the_open_window() {
    windows("different-windows", false);
}

#[test]
fn an_adopted_rule_identifies_the_home_of_a_legacy_window() {
    windows("existing-windows", true);
}

fn windows(name: &str, legacy: bool) {
    scratch(name, &["reset_message"], |runtime| {
        let first = counting(runtime, 1);
        assert_eq!(offered(runtime), 0);
        assert!(look(runtime, RESET as i64));
        if legacy {
            let db = rusqlite::Connection::open(&runtime.state.path).unwrap();
            assert_eq!(
                db.execute("DELETE FROM options WHERE choice GLOB 'owner:*'", [])
                    .unwrap(),
                1
            );
        }
        drive(runtime, "Second");
        AT.set(Some(SEEN + 960.));
        let state = &runtime.state;
        let no = Value::Bool(false);
        state
            .add_reset_rule(
                &text("reset_message"),
                &text("codex"),
                &300.into(),
                &1.into(),
                &no,
                &no,
                &text("22222222-2222-4222-8222-222222222222"),
                &text("second"),
                &text(&"b".repeat(64)),
                &Value::Null,
            )
            .unwrap();
        assert!(look(runtime, (SEEN + HOUR) as i64));
        drive(runtime, "First");
        assert_eq!(after_a_restart(runtime), 0, "first window is still open");
        assert_eq!(rule(runtime, &first)["state"], text("counting"));
        AT.set(Some(RESET + 60.));
        assert_eq!(offered(runtime), 1);
        inuse::forget(&runtime.paths.home);
    });
}

fn reply(used: i64, reset_at: i64, credits: i64, allowed: bool) -> String {
    format!(
        r#"{{"reply": {{"accountId": "acct_ExampleUser_1234", "planType": "pro", "ordinaryUsageAllowed": {allowed},
        "rateLimitsByLimitId": {{"codex": {{"limitId": "codex", "limitName": "ExampleUser's plan", "planType": "pro",
        "primary": {{"usedPercent": {used}, "windowDurationMins": 300, "resetsAt": {reset_at}}}}}}},
        "rateLimitResetCredits": {{"availableCount": {credits}, "credits": [{{"id": "rc_ExampleUser",
        "title": "Reset credit", "description": "x", "grantedAt": {granted}, "expiresAt": {expires},
        "resetType": "codexRateLimits", "status": "available"}}]}}}}}}"#,
        granted = 1_764_000_000 - 86_400,
        expires = 1_764_000_000 + 30 * 86_400,
    )
}

#[test]
fn adoption_never_outlives_a_failed_window_write() {
    scratch("first-window", &["reset_message"], |runtime| {
        let id = counting(runtime, 1);
        let db = rusqlite::Connection::open(&runtime.state.path).unwrap();
        db.execute_batch(
            "DELETE FROM windows; UPDATE reset_rules SET adopted_at=NULL,base=NULL;
        CREATE TRIGGER block_window BEFORE INSERT ON windows BEGIN SELECT RAISE(ABORT,'busy'); END",
        )
        .unwrap();
        assert!(!look(runtime, SEEN as i64 + 600));
        assert_eq!(rule(runtime, &id)["adopted_at"], Value::Null);
        db.execute_batch("DROP TRIGGER block_window").unwrap();
        AT.set(Some(SEEN + 30.));
        assert!(look(runtime, SEEN as i64 + 600));
        AT.set(Some(SEEN + 661.));
        assert_eq!(after_a_restart(runtime), 1);
        assert_eq!(runtime.state.windows().unwrap()[0].1["resets"], 1.into());
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn an_account_change_retries_a_refused_hold() {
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
    AT.set(Some(SEEN));
    scratch(
        "retry-hold",
        &["reset_message", "account_switch"],
        |runtime| {
            let id = counting(runtime, 1);
            let state = &runtime.state;
            let scoped = Scoped {
                state,
                capability: text("account_switch"),
                on: Some(&|| true),
                verdict: None,
                armed: None,
            };
            let attempt = |name: &'static str, at: f64| {
                let watch = AccountWatch::new(Seams {
                    read: Box::new(move || {
                        Value::Object(fields([("present", true.into()), ("kind", text(name))]))
                    }),
                    secrets: Box::new(Salt),
                    hold: Box::new(|_, _| Ok(0)),
                    ours: Box::new(|_, _| true),
                    tokens: state.tokens.clone(),
                });
                watch.look(&scoped, &On, at)
            };
            attempt("first", SEEN).unwrap();
            let old = state.account_seen().unwrap();
            let db = rusqlite::Connection::open(&state.path).unwrap();
            db.execute_batch("CREATE TRIGGER block_hold BEFORE UPDATE ON reset_rules WHEN NEW.state='held' BEGIN SELECT RAISE(ABORT,'busy'); END").unwrap();
            let _ = attempt("second", SEEN + 60.);
            assert_eq!(state.account_seen().unwrap(), old);
            db.execute_batch("DROP TRIGGER block_hold").unwrap();
            AT.set(Some(RESET + 60.));
            assert_eq!(after_a_restart(runtime), 0);
            attempt("second", RESET + 61.).unwrap();
            assert_eq!(rule(runtime, &id)["state"], text("held"));
            assert_ne!(state.account_seen().unwrap(), old);
            inuse::forget(&runtime.paths.home);
        },
    );
}

#[path = "adopting.rs"]
mod adopting;

#[path = "account_homes.rs"]
mod account_homes;
