//! Seat proxy4b3: a private helper of a reference module that a test replaced, asked of the test (as hooked.rs asks a
//! patched hook's raise). `patch.object(measure, "_lock_users", lambda ctx, thread: 1)` replaces what the reference's
//! probes call by name; the request names the helpers a test has replaced (advproxy `proxy4b3_helpers.replaced`), and
//! car-adv's `measure::World::patched` asks only those, with the reference's arguments (`ctx` as None) - every other
//! helper is car-adv's own, unchanged. The product's world answers None for every helper.

use car_adv::measure;
use car_machine::json::Value;

use crate::wire::{self, field, text};

/// The helpers a request names as replaced (`"replaced": [name, ...]`).
pub fn named(line: &Value) -> Vec<String> {
    match field(line, "replaced") {
        Value::Array(names) => names
            .iter()
            .filter_map(|name| wire::word(name).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// `helper(*arguments)` as the test's replacement answers it, None where the test replaced no such helper. A raise of
/// the replacement comes back as its class.
pub fn patched(
    asker: &Value,
    replaced: &[String],
    helper: &str,
    arguments: &[Value],
) -> Option<measure::Res<Value>> {
    if !replaced.iter().any(|name| name == helper) {
        return None;
    }
    let asked = wire::ask(
        "p4b2",
        vec![
            ("session", asker.clone()),
            ("name", text("helper")),
            ("helper", text(helper)),
            ("args", Value::Array(arguments.to_vec())),
        ],
    );
    Some(match asked {
        Err(raised) => Err(measure::Raised::Other(raised.class)),
        Ok(answer) => match field(&answer, "raised") {
            Value::Str(class) => Err(measure::Raised::Other(
                class.as_str().unwrap_or("Exception").to_owned(),
            )),
            _ => Ok(field(&answer, "value").clone()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_the_test_did_not_replace_is_never_asked() {
        // no request is being answered here: an ask would fail, so None proves nothing was asked
        let replaced = vec!["_look".to_owned()];
        assert!(patched(&Value::Null, &replaced, "_lock_users", &[]).is_none());
        assert!(patched(&Value::Null, &[], "_look", &[]).is_none());
    }

    /// A session whose every call is the test's SessionRefused, as `said` reads the test's answer.
    struct Refusing;

    impl measure::MeasureSession for Refusing {
        fn enter(&mut self) -> measure::Res<()> {
            Ok(())
        }
        fn call(&mut self, _method: &str, _params: Option<Value>) -> measure::Res<Value> {
            let mut answer = car_machine::json::Map::new();
            answer.insert(
                car_machine::json::Str::new("raised"),
                text("SessionRefused"),
            );
            crate::ops_proxy4b2::said(&Value::Object(answer))
        }
        fn drain_events(&mut self) -> Vec<Value> {
            Vec::new()
        }
        fn declined_count(&mut self) -> Value {
            Value::Null
        }
        fn exit(&mut self) {}
    }

    struct Factory;

    impl measure::SessionFactory for Factory {
        fn open(
            &mut self,
            _measurement: car_adv::vocabulary::Measurement,
            _home: Option<&std::path::Path>,
            _config: Option<Vec<(String, String)>>,
        ) -> measure::Res<Box<dyn measure::MeasureSession>> {
            Ok(Box::new(Refusing))
        }
        fn takes_home(&self) -> bool {
            false
        }
        fn takes_config(&self) -> bool {
            false
        }
    }

    /// `time` and `clock` apart, as a test's patched `time` beside its own `clock=`.
    struct TwoClocks;

    impl measure::World for TwoClocks {
        fn time(&mut self) -> f64 {
            0.0
        }
        fn monotonic(&mut self) -> f64 {
            0.0
        }
        fn sleep(&mut self, _seconds: f64) {}
        fn uuid4(&mut self) -> String {
            "00000000-0000-4000-8000-000000000000".into()
        }
        fn clock(&mut self) -> f64 {
            1_800_000_000.0
        }
    }

    #[test]
    fn a_refused_session_is_not_reached_and_the_record_is_stamped_by_the_run_s_clock() {
        let directory =
            std::env::temp_dir().join(format!("car-advserve-p4b3-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("scratch");
        let mut seams = measure::Seams {
            session_factory: Some(Box::new(Factory)),
            ..measure::Seams::default()
        };
        let mut versions = car_machine::json::Map::new();
        versions.insert(
            car_machine::json::Str::new("codex_version"),
            text("0.170.0"),
        );
        let thread = text("00000000-0000-7000-8000-0000000000aa");
        let request = measure::Request {
            versions: Some(versions),
            product_version: "0.6.27",
            windows_build: Some("10.0.26200"),
            thread: Some(&thread),
            may_spend: false,
            directory: Some(&directory),
            timing: measure::Timing::default(),
        };
        let found = measure::run(
            car_adv::vocabulary::Measurement::M4b,
            &mut seams,
            request,
            &mut TwoClocks,
        );
        let found = found.expect("a refusal is a blocked record, not a raise");
        let recorded = match found.get(&car_machine::json::Str::new("recorded")) {
            Some(Value::Str(path)) => std::path::PathBuf::from(path.as_str().expect("path")),
            other => panic!("no record: {other:?}"),
        };
        let written = std::fs::read_to_string(&recorded).expect("record");
        let _ = std::fs::remove_dir_all(&directory);
        assert!(written.contains("\"verdict\": \"blocked\""), "{written}");
        assert!(written.contains("not reached: SessionRefused"), "{written}");
        assert!(written.contains("2027-01-15T08:00Z"), "{written}");
    }

    #[test]
    fn the_product_world_replaces_nothing() {
        let world = measure::SystemWorld;
        assert!(measure::World::patched(&world, "_look", &[Value::Null]).is_none());
    }
}
