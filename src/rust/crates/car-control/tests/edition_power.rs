//! A power action armed while an edition keeps a recovery of its own waits for that one too.
mod twin_common;

use std::sync::atomic::Ordering::Relaxed;

use car_machine::domain::states::RecordState;
use car_machine::json::{Value, from_str};
use car_policy::plug::{Guarded, HookFailed, KeptRecovery, Plug};
use car_policy::settings::poweraction::is_member;
use twin_common::made_with;

struct Keeps(Vec<KeptRecovery>);

impl Plug for Keeps {
    fn recoveries(&self) -> Result<Vec<KeptRecovery>, HookFailed> {
        Ok(self.0.clone())
    }
}

fn kept(id: char, state: RecordState) -> KeptRecovery {
    KeptRecovery {
        id: id.to_string().repeat(64),
        state,
        detected_at: 1_789_990_000,
        reset_at: 1_789_990_000,
        submitted_at: None,
        ended_at: None,
        work_at: None,
    }
}

#[test]
fn arming_takes_the_open_recoveries_an_edition_keeps() {
    let rows = vec![
        kept('a', RecordState::WaitingReset),
        kept('b', RecordState::Recovered),
    ];
    let made = made_with("edition-power", Guarded::new(Box::new(Keeps(rows.clone()))));
    made.host.allow_power.store(true, Relaxed);
    let choice = from_str(
        r#"{"action":"shut_down","after":"all_recovered","repeat":"once","grace_minutes":5}"#,
    )
    .unwrap();
    made.control
        .arm_power_action(&choice, "dashboard", false)
        .unwrap();
    let (_, document) = made.control.read_power_action().unwrap();
    let Value::Object(document) = &document else {
        panic!("no arming")
    };
    let member = |each: &KeptRecovery| is_member(&each.row().into(), &document["armed"]).unwrap();
    assert!(member(&rows[0]));
    assert!(!member(&rows[1]), "it was over before");
}
