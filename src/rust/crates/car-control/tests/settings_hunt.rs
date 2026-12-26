//! Settings operations over a scratch installation.

mod twin_common;

use car_control::host::Host;
use std::fs;
use twin_common::made;

#[test]
fn restore_prunes_only_names_it_can_write() {
    let m = made("restore-prune");
    let path = m.control.settings_path();
    fs::write(&path, "{").unwrap();
    let backup = |stamp: &str| path.with_file_name(format!("settings.unreadable-{stamp}.json"));
    let personal = [
        "20260229T101500Z",
        "20260301T101500Z-01",
        "20260301T101500Z-100",
    ];
    for name in personal {
        fs::write(backup(name), "keep").unwrap();
    }
    for i in 1..=5 {
        fs::write(backup(&format!("20260401T101500Z-{i}")), "old").unwrap();
    }
    assert!(m.control.restore_defaults().is_ok());
    for name in personal {
        assert_eq!(fs::read(backup(name)).unwrap(), b"keep");
    }
    assert!(!backup("20260401T101500Z-1").exists());
    assert!(backup("20260401T101500Z-2").exists());
}

use car_machine::json::{Value, from_str};

#[test]
fn restore_never_vacates_the_settings_path() {
    let m = made("restore-failure");
    let path = m.control.settings_path();
    fs::write(&path, "{").unwrap();
    let os = m.host.os();
    let copy = car_control::aside::set_aside(&*m.host, &*os, &path, m.host.now())
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(copy).unwrap(), b"{");
    assert_eq!(fs::read(&path).unwrap(), b"{");
    // A reader lets the backup through but not the replacement.
    let held = m.host.open_file(&path).unwrap();
    assert!(m.control.restore_defaults().is_err());
    drop(held);
    assert!(car_policy::settings::read(&*os, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{");
}

#[test]
fn newer_settings_are_for_display_only() {
    let m = made("future-version");
    let path = m.control.settings_path();
    let future = br#"{"config_version":99,"future":true,"observe_only":true}"#;
    fs::write(&path, future).unwrap();
    assert_eq!(
        m.control.get_settings().unwrap()["observe_only"],
        Value::Bool(true)
    );
    assert!(m.control.update_settings(&from_str("{}").unwrap()).is_err());
    assert!(m.control.restore_defaults().is_err());
    assert_eq!(fs::read(path).unwrap(), future);
}

#[test]
fn disconnected_homes_can_be_removed_one_at_a_time() {
    let m = made("restore-offline");
    let both = r#"{"codex_homes":[{"path":"Z:\\absent-a","alias":"A"},{"path":"Z:\\absent-b","alias":"B"}]}"#;
    fs::write(m.control.settings_path(), both).unwrap();
    let b = from_str(r#"{"codex_homes":[{"path":"Z:\\absent-b","alias":"B"}]}"#).unwrap();
    assert!(m.control.update_settings(&b).is_ok());
    assert!(
        m.control
            .update_settings(&from_str(r#"{"codex_homes":[]}"#).unwrap())
            .is_ok()
    );
    assert!(m.control.update_settings(&b).is_err());
}

#[test]
fn stale_home_lists_cannot_replace_the_current_one() {
    use car_control::{bridge::Command, commands};
    let m = made("stale-list");
    let original = r#"{"codex_homes":[{"path":"Z:\\absent-a","alias":"A"}]}"#;
    fs::write(m.control.settings_path(), original).unwrap();
    let update = |text| {
        let map = from_str(text).unwrap().into_object().unwrap();
        commands::run(&m.control, Command::Update, &map)
    };
    assert!(update(r#"{"expected_codex_homes":[],"codex_homes":[]}"#).is_err());
    assert_eq!(
        fs::read_to_string(m.control.settings_path()).unwrap(),
        original
    );
    assert!(
        update(
            r#"{"expected_codex_homes":[{"path":"Z:\\absent-a","alias":"A"}],"codex_homes":[]}"#
        )
        .is_ok()
    );
}
