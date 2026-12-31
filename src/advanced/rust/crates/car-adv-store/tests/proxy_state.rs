//! The same read uses the real store before and after a proxy binding.
use car_adv_store::state::{AdvancedState, scoped::Scoped, sql};
use car_machine::json::Value;
use std::sync::Arc;

#[derive(Debug)]
struct Fixed;

impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}

impl car_adv_store::state::seam::Tokens for Fixed {
    fn hex(&self, _: usize) -> String {
        unreachable!()
    }
}

fn scope(state: &AdvancedState) -> Scoped<'_> {
    Scoped {
        state,
        capability: sql::string("test"),
        on: None,
        verdict: None,
        armed: None,
    }
}

fn ordinary(state: &AdvancedState) {
    assert!(
        state
            .runs(&Value::Bool(true), &sql::int(20))
            .unwrap()
            .is_empty()
    );
    assert!(!scope(state).count(&sql::string("off")).unwrap());
    assert!(!state.path.exists());
}

#[test]
fn absent_state_stays_absent() {
    let root = std::env::temp_dir().join(format!("car-proxy-state-{}", std::process::id()));
    let home = root.to_str().unwrap();
    let paths = car_config::Paths::new(
        Some(home),
        home,
        &|_| None,
        car_config::Os::here(false, Arc::new(Fixed)),
    )
    .unwrap();
    let state = AdvancedState::new(
        paths,
        Arc::new(car_adv_policy::registry::shipped(false).unwrap()),
        Box::new(|| 123.0),
        Arc::new(Fixed),
    );
    ordinary(&state);
    #[cfg(feature = "proxy-test")]
    injected(state);
}

#[cfg(feature = "proxy-test")]
fn injected(mut state: AdvancedState) {
    use car_adv_store::state::{Error, Result, asked, standin::StandIn};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Script(AtomicUsize);
    impl StandIn for Script {
        fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
            match self.0.fetch_add(1, Ordering::SeqCst) {
                0 => {
                    assert_eq!(method, "count");
                    assert_eq!(args, [sql::string("off")]);
                    Ok(Value::Bool(true))
                }
                1 => {
                    assert_eq!(method, "stamped");
                    assert_eq!(args, [sql::int(1)]);
                    Err(Error::state("first"))
                }
                2 => {
                    assert_eq!(method, "runs.live");
                    assert!(args.is_empty());
                    Ok(Value::Array(vec![Value::Object(Default::default())]))
                }
                _ => panic!("unexpected call"),
            }
        }
    }

    asked::install(Box::new(|_, method, args| {
        assert_eq!(method, "stamped");
        assert_eq!(args, [sql::string("test"), sql::int(1)]);
        Some(Ok(sql::int(2)))
    }));
    state.standin = Some(Arc::new(Script(AtomicUsize::new(0))));
    assert!(scope(&state).count(&sql::string("off")).unwrap());
    assert_eq!(
        scope(&state).stamped(&sql::int(1)).unwrap_err().message(),
        "first"
    );
    assert_eq!(
        state.runs(&Value::Bool(true), &sql::int(20)).unwrap().len(),
        1
    );
    state.standin = None;
    assert_eq!(scope(&state).stamped(&sql::int(1)).unwrap(), sql::int(2));
    ordinary(&state);
}
