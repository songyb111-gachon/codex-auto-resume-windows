//! usage_analytics' passes over a scratch Codex home: each gets further than the one before, however slow the PC is.

#[path = "../examples/advtime/common.rs"]
#[allow(dead_code)]
mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};

use car_adv::capabilities::Raised;
use car_adv::engine::analytics::{ProjectSource, UsageAnalytics};
use car_machine::json::Value;

use common::{Case, lock};

const NOW: f64 = 1_800_000_000.0;

struct Unnamed;

impl ProjectSource for Unnamed {
    fn project_key(&mut self, _: &str) -> Result<Value, Raised> {
        Ok(Value::Null)
    }
}

fn rollout(home: &Path, number: usize) {
    let folder = home.join("codex/sessions/2027/01/15");
    std::fs::create_dir_all(&folder).unwrap();
    let four = r#"{"input_tokens":5,"cached_input_tokens":0,"output_tokens":0,"reasoning_output_tokens":0}"#;
    let text = format!(
        "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"0a1b2c3d-0001-7000-8000-{number:012}\"}}}}\n\
         {{\"timestamp\":\"2027-01-15T01:00:00Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"last_token_usage\":{four}}}}}}}\n"
    );
    std::fs::write(folder.join(format!("rollout-{number}.jsonl")), text).unwrap();
}

/// The listing of a home on a slow or busy disk takes longer than a whole pass may: the files are read all the same.
#[test]
fn a_slow_listing_does_not_use_up_the_pass() {
    let home = std::env::temp_dir().join(format!("car-analytics-slow-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for number in 1..=3 {
        rollout(&home, number);
    }
    let case = car_machine::json::Map::from_iter([
        ("capability".into(), Value::from("usage_analytics")),
        ("now".into(), Value::from(NOW)),
        ("home".into(), Value::from(home.to_str().unwrap())),
    ]);
    let made = Case::new(&case);
    let time = Arc::new(Mutex::new(0.0));
    let (listing, reading) = (Arc::clone(&time), Arc::clone(&time));
    let codex = home.join("codex").to_string_lossy().into_owned();
    let code = UsageAnalytics::new(
        Box::new(move || {
            *lock(&listing) += 3.0;
            Ok(vec![codex.clone()])
        }),
        Box::new(|_| Ok(Box::new(Unnamed) as Box<dyn ProjectSource>)),
        // Every file takes a second.
        Box::new(move || {
            let mut now = lock(&reading);
            *now += 1.0;
            *now
        }),
        Box::new(car_platform::localclock::Crt),
        Arc::new(car_codex::system::PolicyOs),
    );
    code.bind_to(made.bound());
    let state = &made.held.state;
    let mut read = Vec::new();
    for _ in 0..3 {
        code.ingest().unwrap();
        read.push(state.token_files().unwrap().len());
    }
    assert_eq!(read, [1, 2, 3]);
    let days = state.token_days(&Value::Null).unwrap();
    let input: Vec<&Value> = days.iter().map(|day| &day["input"]).collect();
    assert_eq!(input, [&Value::from(5); 3]);
    made.close();
    std::fs::remove_dir_all(&home).unwrap();
}
