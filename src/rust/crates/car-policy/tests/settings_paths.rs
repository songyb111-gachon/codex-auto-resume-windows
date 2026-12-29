use car_machine::compat;
use car_machine::json::{Map, Options, Value, to_string};

use car_policy::settings::{
    self, Settings, SettingsError, SettingsPatch,
    managed::{self, Managed},
    os::Os,
};
use std::path::Path;

struct Plain;
impl Os for Plain {
    fn is_symlink(&self, _: &Path) -> bool {
        false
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

fn parse(text: &str) -> Value {
    compat::loads(text).unwrap()
}
fn refused(text: &str) -> SettingsError {
    SettingsError::Refused(text.into())
}

#[test]
fn patch_stops_at_each_first_bad_position() {
    let fields = [
        "theme",
        "observe_only",
        "max_no_progress",
        "notifications",
        "retry_wait_2",
        "objection_minutes",
        "design",
        "show_tray",
    ];
    let good = [
        r#""dark""#,
        "true",
        "7",
        "false",
        r#""m45""#,
        "15",
        r#""plain""#,
        "false",
    ];
    for bad in 0..=fields.len() {
        for second in [false, true] {
            let entries = fields
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    let value = if i == bad || (second && i > bad) {
                        "null"
                    } else {
                        good[i]
                    };
                    format!(r#""{name}":{value}"#)
                })
                .collect::<Vec<_>>()
                .join(",");
            let raw = parse(&format!("{{{entries}}}"));
            let expected = if bad == fields.len() {
                Ok(to_string(&raw, &Options::wire()).unwrap())
            } else {
                Err(refused(&format!("invalid value for {}", fields[bad])))
            };
            assert_eq!(
                SettingsPatch::validate(&Plain, &raw).map(|patch| wire(patch.into_map())),
                expected
            );
            assert_eq!(settings::validate_update(&Plain, &raw).map(wire), expected);
        }
    }
    for (raw, why) in [
        (r#"{"z":0,"theme":null,"a":1}"#, "unknown setting: a, z"),
        ("[]", "settings must be an object"),
    ] {
        assert_eq!(
            SettingsPatch::validate(&Plain, &parse(raw)).map(|p| wire(p.into_map())),
            Err(refused(why))
        );
    }
}

#[test]
fn managed_edits_keep_the_prefix_and_untouched_settings() {
    let raw =
        parse(r#"{"theme":"dark","max_recovery_attempts":10,"status_file":true,"unknown":1}"#);
    let policy = Managed {
        force_observe_only: true,
        disable_status_file: true,
        max_recovery_attempts: Some(5),
        ..Managed::default()
    };
    let own = settings::coerce(&Plain, &raw);
    let effective = policy.clamp(Settings::read(&Plain, &raw));
    let mut expected = own.clone();
    expected.insert("observe_only".into(), true.into());
    expected.insert("status_file".into(), false.into());
    expected.insert("max_recovery_attempts".into(), 5.into());
    assert_eq!(wire(effective.to_map()), wire(expected.clone()));
    assert_eq!(wire(managed::clamp(&own, &policy)), wire(expected.clone()));
    for (edit, prefix, stop) in [
        (
            r#"{"theme":"light","observe_only":true,"max_recovery_attempts":3,"status_file":true,"show_tray":false}"#,
            r#"{"theme":"light","max_recovery_attempts":3}"#,
            Some("status_file"),
        ),
        (
            r#"{"theme":"light","max_recovery_attempts":6,"observe_only":false}"#,
            r#"{"theme":"light"}"#,
            Some("max_recovery_attempts"),
        ),
        (
            r#"{"observe_only":true,"status_file":false,"max_recovery_attempts":4,"design":"classic"}"#,
            r#"{"max_recovery_attempts":4,"design":"classic"}"#,
            None,
        ),
    ] {
        let raw = parse(edit);
        let Value::Object(map) = &raw else {
            unreachable!()
        };
        let (old, refusal) = managed::admit(map, &expected, &policy);
        let want = (
            to_string(&parse(prefix), &Options::wire()).unwrap(),
            stop.map(Into::into),
        );
        assert_eq!((wire(old), refusal), want);
        let patch = SettingsPatch::validate(&Plain, &raw).unwrap();
        let (kept, refusal) = policy.admit(patch, &effective);
        assert_eq!((wire(kept.into_map()), refusal), want);
    }
}

#[test]
fn load_and_patch_leave_the_same_bytes() {
    let folder = std::env::temp_dir().join(format!("car-settings-paths-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    struct Scratch<'a>(&'a Path);
    impl Drop for Scratch<'_> {
        fn drop(&mut self) {
            std::fs::remove_dir_all(self.0).unwrap();
        }
    }
    let _cleanup = Scratch(&folder);
    let path = folder.join("settings.json");
    let other = folder.join("other.json");
    for bytes in [
        b"[]".as_slice(),
        b"null",
        b"7",
        b"\xff\xfe{\x00}\x00",
        b"{\"theme\":\"\xe9\"}",
        br#"{"config_version":2,"z":0,"theme":"dark","q":1}"#,
        br#"{"config_version":99,"theme":"light"}"#,
    ] {
        std::fs::write(&path, bytes).unwrap();
        std::fs::write(&other, bytes).unwrap();
        let typed = Settings::from_file(&Plain, &path).map(|s| wire(s.into_map()));
        assert_eq!(typed, settings::read(&Plain, &path).map(wire));
        if std::str::from_utf8(bytes).is_err() {
            assert_eq!(
                typed,
                Err(SettingsError::Unreadable {
                    reason: "UnicodeDecodeError".into(),
                    transient: false
                })
            );
        }
        assert_eq!(
            Settings::load(&Plain, &path).map(|s| wire(s.into_map())),
            settings::load(&Plain, &path).map(wire)
        );
        let raw = parse(r#"{"observe_only":true,"theme":"light","max_no_progress":5}"#);
        let patch = SettingsPatch::validate(&Plain, &raw).unwrap();
        let found = patch.update(&Plain, &path).map(|s| wire(s.into_map()));
        assert_eq!(found, settings::update(&Plain, &other, &raw).map(wire));
        assert_eq!(
            std::fs::read(&path).unwrap(),
            std::fs::read(&other).unwrap()
        );
        if found.is_err() {
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }
}

#[test]
fn policy_checks_the_requested_spelling_before_normalization() {
    let policy = Managed {
        quiet_hours: vec![managed::quiet_window(&Value::from("07:00-10:00")).unwrap()],
        ..Managed::default()
    };
    let effective = policy.clamp(Settings::read(&Plain, &parse("{}")));
    let raw = parse(r#"{"theme":"dark","quiet_hours_start":"7:00","quiet_hours_end":"11:00"}"#);
    let Value::Object(requested) = &raw else {
        unreachable!()
    };
    let (kept, stop) = managed::admit(requested, effective.as_map(), &policy);
    let expected = (
        r#"{"theme": "dark"}"#.to_owned(),
        Some("quiet_hours_start".into()),
    );
    assert_eq!((wire(kept), stop), expected);
    let patch = SettingsPatch::validate(&Plain, &raw).unwrap();
    let (kept, stop) = policy.admit(patch, &effective);
    let original = kept
        .requested()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    assert_eq!((wire(original), stop.clone()), expected);
    assert_eq!((wire(kept.into_map()), stop), expected);
}
