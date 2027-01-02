use super::*;
use car_adv::engine::resetmessage::ResetMessage;
use car_adv_codex::codex::session::{Channel, SessionError};
use car_policy::plug::Errand;

struct Read(Arc<AdvancedState>);

impl Channel for Read {
    fn enter(&mut self) -> Result<(), SessionError> {
        Ok(())
    }
    fn submit(&mut self, _: &str, _: Option<Value>) -> Result<i64, SessionError> {
        Ok(1)
    }
    fn receive(&mut self, _: &str, _: i64, _: Option<&Value>) -> Result<Value, SessionError> {
        self.0.cancel_reset_rule(&1.into(), &Value::Null).unwrap();
        let reading = car_machine::compat::loads(&reply(50, RESET as i64, 0, true)).unwrap();
        Ok(field(&reading, "reply"))
    }
    fn drain_events(&mut self) -> Vec<Value> {
        vec![]
    }
    fn exit(&mut self) {}
}

#[test]
fn cancellation_in_the_usage_read_leaves_the_other_message_armed() {
    AT.set(Some(SEEN));
    scratch("cancel-reading", &["reset_message"], |runtime| {
        let id = counting(runtime, 1);
        let state = &runtime.state;
        state
            .change_rule(
                &id,
                &Value::Null,
                &vec![
                    ("adopted_at".into(), Value::Null),
                    ("base".into(), Value::Null),
                ],
            )
            .unwrap();
        let other = state
            .add_reset_rule(
                &text("reset_message"),
                &text("codex"),
                &300.into(),
                &1.into(),
                &false.into(),
                &false.into(),
                &text("22222222-2222-4222-8222-222222222222"),
                &text("keep these words"),
                &text(&"b".repeat(64)),
                &Value::Null,
            )
            .unwrap();
        let root = car_adv::product::project_root();
        let paths = runtime.paths.clone();
        let mut options = car_adv::product::options(&paths, &root);
        options.clock = Arc::new(|| SEEN);
        options.auto_check = None;
        let original = options.maker.clone();
        let db = state.clone();
        options.maker = Arc::new(move |def, paths| {
            if def.id != "reset_message" {
                return original(def, paths);
            }
            let state = db.clone();
            Some(Box::new(ResetMessage::new(
                paths.clone(),
                Arc::new(move |_, _| Ok(Box::new(Read(state.clone())))),
            )))
        });
        let shared = Shared::new(paths, options);
        let errands = shared.enter(|r| r.tick(&On).unwrap().unwrap());
        assert!(
            errands
                .capabilities()
                .iter()
                .any(|id| id == "reset_message")
        );
        errands.run(&On, &mut |body| Ok(body(true))).unwrap();
        assert_eq!(rule(runtime, &id)["reason"], text("by_person"));
        let row = rule(runtime, &other.into());
        assert_eq!(row["words"], text("keep these words"));
        assert_eq!(row["base"], 0.into());
        assert_eq!(
            runtime.states(true, &[]).unwrap().state_of("reset_message"),
            car_adv_machine::vocabulary::ArmingState::Armed
        );
        inuse::forget(&runtime.paths.home);
    });
}

thread_local! { static MISSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

#[test]
fn a_single_missing_home_defers_p2_without_losing_the_window() {
    car_adv_codex::codex::home::install_codex_home(Box::new(|paths| {
        if MISSING.get() {
            return Err(car_adv_machine::raised::Raised::new("ConfigError"));
        }
        let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
        inuse::home(Some(&paths.home), &|name| std::env::var(name).ok(), &os)
            .map_err(car_adv_machine::raised::Raised::new)
    }));
    AT.set(Some(SEEN));
    scratch("missing-reading", &["reset_message"], |runtime| {
        let id = counting(runtime, 1);
        assert_eq!(offered(runtime), 0);
        AT.set(Some(RESET + 61.));
        MISSING.set(true);
        assert_eq!(offered(runtime), 0);
        MISSING.set(false);
        assert_eq!(rule(runtime, &id)["words"], text("after the reset"));
        assert_eq!(offered(runtime), 1);
        inuse::forget(&runtime.paths.home);
    });
}
