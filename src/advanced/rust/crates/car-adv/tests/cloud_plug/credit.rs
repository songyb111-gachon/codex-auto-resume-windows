//! A banked reset that lifts the limit before the Cloud steps have seen it.
use super::stand::*;

use car_adv::engine::cloud::keep_closing;
use car_adv::engine::credits::Opener;
use car_adv::engine::usage::Bound;
use car_adv_codex::codex::inuse;
use car_adv_codex::codex::session::{Channel, SessionError};
use car_adv_store::state::scoped::Scoped;

/// The session that the reset is asked for in: usage is used up.
struct Full(Arc<Mutex<Vec<String>>>);

impl Channel for Full {
    fn enter(&mut self) -> Result<(), SessionError> {
        Ok(())
    }
    fn call(&mut self, method: &str, _: Option<Value>) -> Result<Value, SessionError> {
        self.0.lock().unwrap().push(method.to_owned());
        let reply = if method == "account/read" {
            r#"{"account":{"type":"chatgpt"},"userId":"viewer",
                "workspaceRouting":{"chatgptAccountId":"workspace"}}"#
        } else {
            r#"{"accountId":"workspace","ordinaryUsageAllowed":false,"rateLimits":{"limitId":"codex",
                "primary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":1800002400},"secondary":null,
                "credits":{"hasCredits":false,"unlimited":false,"balance":"0"},"spendControlReached":false,
                "rateLimitReachedType":"rate_limit_reached"}}"#
        };
        Ok(car_machine::compat::loads(reply).unwrap())
    }
    fn submit(&mut self, _: &str, _: Option<Value>) -> Result<i64, SessionError> {
        unreachable!()
    }
    fn receive(&mut self, _: &str, _: i64, _: Option<&Value>) -> Result<Value, SessionError> {
        unreachable!()
    }
    fn drain_events(&mut self) -> Vec<Value> {
        Vec::new()
    }
    fn exit(&mut self) {}
}

#[test]
fn the_closed_time_is_kept_before_a_banked_reset_ends_it() {
    for on in [true, false] {
        let folder = Folder::new(&format!("credit-{on}"));
        let watcher = Watcher::new(&folder, AT);
        if on {
            switch(&watcher.state(), "armed", AT - 60);
        }
        let os = car_config::Os::here(false, Arc::new(Links));
        inuse::tell(&folder.paths().home, "C:/codex.exe", "C:/Home", &os).unwrap();
        let state = watcher.state();
        let bound = Bound::new(Arc::new(move |act: &mut dyn FnMut(&Scoped<'_>)| {
            act(&Scoped {
                state: &state,
                capability: Value::from("reset_credit"),
                on: None,
                verdict: None,
                armed: None,
            });
            true
        }));
        let asked = Arc::<Mutex<Vec<String>>>::default();
        let told = Arc::clone(&asked);
        let open: Opener = Arc::new(move |_, capability| {
            assert_eq!(capability, "cloud_continue");
            Ok(Box::new(Full(Arc::clone(&told))))
        });
        keep_closing(&bound, &folder.paths(), &open);
        let history = watcher.state().cloud_usage().unwrap();
        // Nothing is asked while the Cloud steps are off.
        assert_eq!(
            (asked.lock().unwrap().len(), history.spans().len()),
            if on { (2, 1) } else { (0, 0) }
        );
        let (_, home) = inuse::told(Some(&folder.paths().home)).unwrap();
        let owner = Owner::new(
            &Scope::new("viewer", "workspace").unwrap(),
            &home.to_lowercase(),
        )
        .unwrap();
        assert_eq!(history.closing(&owner), on.then_some(AT));
    }
}
