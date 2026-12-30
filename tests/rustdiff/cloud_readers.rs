use car_adv_policy::registry;
use car_adv_store::state::{AdvancedState, seam::Tokens};
use car_machine::json::{Value, from_str};
use std::sync::Arc;

#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, _: usize) -> String {
        unreachable!()
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, path: &std::path::Path) -> bool {
        path.is_symlink()
    }
}
const THREAD: &str = "11111111-1111-4111-8111-111111111111";
fn main() {
    let mut args = std::env::args().skip(1);
    let home = args.next().unwrap();
    let mode = args.next().unwrap();
    let paths = car_config::Paths::new(
        Some(&home),
        &home,
        &|_| None,
        car_config::Os::here(false, Arc::new(Fixed)),
    )
    .unwrap();
    let registry = registry::product(false).unwrap();
    #[cfg(feature = "current")]
    let registry = if mode == "write" {
        let mut definitions = registry.iter().cloned().collect::<Vec<_>>();
        definitions.push(car_adv_policy::cloud::definition());
        registry::Registry::new(definitions).unwrap()
    } else {
        registry
    };
    #[cfg(not(feature = "current"))]
    assert_eq!(mode, "read");
    let state = AdvancedState::new(
        paths,
        Arc::new(registry),
        Box::new(|| 100.0),
        Arc::new(Fixed),
    );
    #[cfg(feature = "current")]
    {
        use car_adv_policy::cloud::{ID, Scope};
        use car_adv_store::state::cloud::{Admission, Occurrence, Recovery, Stage};
        let scope = Scope::new("viewer", "workspace").unwrap();
        let item = Occurrence {
            scope: &scope,
            thread: THREAD,
            turn: "cut",
            failed_at: 30,
            blocked_at: 20,
            reset_at: Some(50),
        };
        let id = item.id().unwrap();
        if mode == "write" {
            state.writing(|db|{
                db.execute("UPDATE meta SET global_hourly=7",[])?;
                db.execute("INSERT INTO arming(capability,state,since,actor,statement_revision) VALUES (?,'armed',1,'dashboard',1)",[ID])?;
                Ok(())
            }).unwrap();
            assert_eq!(
                state.observe_cloud(&item, 35).unwrap(),
                Admission::Added(id)
            );
            state.close();
            return;
        }
        assert_eq!(
            state.cloud_rows(&scope).unwrap(),
            [Recovery {
                id,
                thread: THREAD.into(),
                failed_at: 30,
                blocked_at: 20,
                reset_at: Some(50),
                state: Stage::ResetKnown,
                claimed_at: None,
                ended_at: None
            }]
        );
    }
    assert_eq!(
        Value::Object(state.meta().unwrap()),
        from_str(r#"{"generation":0,"global_hourly":7}"#).unwrap()
    );
    assert!(state.arming().unwrap().is_empty());
    assert!(state.records_on(&Value::lit(THREAD)).unwrap().is_empty());
    state.close();
}
