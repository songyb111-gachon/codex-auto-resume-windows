use car_machine::compat;
use car_machine::json::{Map, Options, Value, to_string};
use car_machine::lax::Decode;
use car_policy::settings::{
    self, Settings,
    keys::{self, SettingKey},
    os::Os,
};
use std::path::Path;

struct Plain;
impl Os for Plain {
    fn is_symlink(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn is_junction(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn abspath(&self, _: &[u16]) -> Vec<u16> {
        unreachable!()
    }
    fn resolve(&self, _: &[u16]) -> Result<Vec<u16>, &'static str> {
        unreachable!()
    }
}

fn wire(map: Map) -> String {
    to_string(&Value::Object(map), &Options::wire()).unwrap()
}

fn check<T: Decode + Copy>(
    key: SettingKey<T>,
    settings: &Settings,
    expected: &Map,
    result: &mut Map,
) {
    let name = key.name();
    let raw = key.lookup(expected).unwrap();
    assert!(std::ptr::eq(raw, &expected[name]));
    result.insert(name.into(), settings.read_key(key).to_value());
}

#[test]
fn ordered_defaults_and_overrides() {
    for input in [
        "{}",
        r#"{"allow_agent_created_threads":true,"show_tray":false,"observe_only":true,"detection_lookback_hours":0.25,"max_recovery_attempts":20,"max_no_progress":10,"max_chain_continuations":1,"objection_minutes":60,"theme":"dark"}"#,
    ] {
        let raw = compat::loads(input).unwrap();
        let settings = Settings::read(&Plain, &raw);
        let expected = settings::coerce(&Plain, &raw);
        let mut result = Map::new();
        let mut defaults = Map::new();
        let mut count = 0;
        for field in settings::FIELDS {
            macro_rules! scalar {
                ($key:expr) => {{
                    let key = $key;
                    check(key, &settings, &expected, &mut result);
                    defaults.insert(key.name().into(), key.default_value().encode());
                    count += 1;
                }};
            }
            match keys::scalar(field.name) {
                Some(keys::Scalar::Switch(key)) => scalar!(key),
                Some(keys::Scalar::Integer(key)) => scalar!(key),
                Some(keys::Scalar::Number(key)) => scalar!(key),
                None => {
                    defaults.insert(field.name.into(), field.default.value());
                    result.insert(field.name.into(), expected[field.name].clone());
                }
            }
        }
        assert_eq!(count, 32);
        assert_eq!(wire(defaults), wire(settings::defaults()));
        assert_eq!(wire(result), wire(expected));
    }
}

#[test]
fn borrowed_odd_values_survive_with_order_and_number_kind() {
    assert!(keys::scalar("unknown").is_none());
    for value in [
        "null",
        "false",
        "true",
        "0",
        "-0.0",
        "1",
        "4.0",
        "0.25",
        "18446744073709551616",
        "NaN",
        "Infinity",
        "-Infinity",
        r#""""#,
        r#""\ud800""#,
        "[]",
        "{}",
        r#"{"\u0000bytes":"00"}"#,
        r#"[{"alias":"Work","path":"C:/sample"}]"#,
        r#"{"bad":"hello","019a0000-0000-7000-8000-000000000001":"keep"}"#,
    ] {
        let raw = compat::loads(&format!(r#"{{"z":0,"notifications":{value},"max_no_progress":{value},"detection_lookback_hours":{value},"a":null}}"#)).unwrap();
        let Value::Object(map) = &raw else {
            unreachable!()
        };
        assert!(keys::observe_only().lookup(map).is_none());
        let mut round_trip = Map::new();
        for (name, original) in map {
            let (name, borrowed) = match keys::scalar(name.as_str().unwrap()) {
                Some(key) => {
                    let value = match key {
                        keys::Scalar::Switch(k) => k.lookup(map),
                        keys::Scalar::Integer(k) => k.lookup(map),
                        keys::Scalar::Number(k) => k.lookup(map),
                    };
                    (key.name().into(), value.unwrap())
                }
                None => (name.clone(), original),
            };
            assert!(std::ptr::eq(original, borrowed));
            round_trip.insert(name, borrowed.clone());
        }
        assert_eq!(
            to_string(&Value::Object(round_trip), &Options::new()),
            to_string(&raw, &Options::new())
        );
        let typed = Settings::read(&Plain, &raw);
        let mut out = typed.to_map();
        out.insert(
            "notifications".into(),
            typed.read_key(keys::notifications()).to_value(),
        );
        out.insert(
            "max_no_progress".into(),
            typed.read_key(keys::max_no_progress()).to_value(),
        );
        out.insert(
            "detection_lookback_hours".into(),
            typed.read_key(keys::detection_lookback_hours()).to_value(),
        );
        assert_eq!(wire(out), wire(settings::coerce(&Plain, &raw)));
    }
}
