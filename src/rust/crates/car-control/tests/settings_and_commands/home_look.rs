use super::*;
use std::sync::atomic::Ordering;

#[test]
fn no_home_is_looked_for_while_the_switch_cannot_be_read() {
    let made = twin_common::made("home-look");
    let other = made.folder.join("another");
    std::fs::create_dir_all(other.join("sessions")).unwrap();
    std::fs::write(other.join("config.toml"), "").unwrap();
    *made.host.account.lock().unwrap() = Some(other.to_string_lossy().into_owned());
    let looks = || made.host.looked.load(Ordering::Relaxed);
    done(&made, "update", "{\"home_suggestions\":false}");
    assert_eq!(
        done(&made, "home-suggestion", "null")["on"],
        Value::Bool(false)
    );
    assert_eq!(looks(), 0);

    let held = locked(&made.control.paths.settings_file);
    let answer = done(&made, "home-suggestion", "null");
    assert_eq!(looks(), 0, "the switch may be off");
    assert_eq!(answer["path"], Value::Null);
    drop(held);
    done(&made, "home-suggestion", "null");
    assert_eq!(looks(), 0);
    done(&made, "update", "{\"home_suggestions\":true}");
    assert_eq!(
        done(&made, "home-suggestion", "null")["on"],
        Value::Bool(true)
    );
    assert!(looks() > 0);
}
