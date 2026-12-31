//! A power action armed while an edition keeps a recovery of its own waits for that one too.
mod twin_common;

use std::sync::atomic::Ordering::Relaxed;

use car_machine::json::{Value, from_str};
use car_policy::plug::{Guarded, HookFailed, Plug};
use car_policy::settings::poweraction::is_member;
use twin_common::made_with;

struct Keeps(Vec<Value>);

impl Plug for Keeps {
    fn recoveries(&self) -> Result<Vec<Value>, HookFailed> {
        Ok(self.0.clone())
    }
}

fn row(id: char, state: &str) -> Value {
    let id = id.to_string().repeat(64);
    let text = format!(
        r#"{{"interruption_id":"{id}","category":"usage_limit","state":"{state}","detected_at":1789990000}}"#
    );
    from_str(&text).unwrap()
}

#[test]
fn arming_takes_the_open_recoveries_an_edition_keeps() {
    let rows = vec![row('a', "waiting_reset"), row('b', "recovered")];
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
    let member = |row| is_member(row, &document["armed"]).unwrap();
    assert!(member(&rows[0]));
    assert!(!member(&rows[1]), "it was over before");
}
