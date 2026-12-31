use super::*;
use crate::answers::{key, record};

/// The place one recovery's request for a usage reading is written to, taken by a folder.
fn blocked(made: &Made, n: usize) {
    let folder = std::path::Path::new(&made.control.paths.state_dir).join("usage-checks");
    std::fs::create_dir_all(folder.join(key(n)).join("in the way")).unwrap();
}

fn retired_none(_: char) -> Result<(Value, Value), car_control::host::Raised> {
    Ok((Value::from("rechecked"), Value::Null))
}

#[test]
fn a_request_that_could_not_be_written_is_told_as_that() {
    let made = twin_common::made("usage-unwritten");
    *made.host.wakes.lock().unwrap() = Some(true);
    *made.host.running.lock().unwrap() = Some(true);
    *made.host.judge.lock().unwrap() = Some(retired_none);
    done(&made, "enabled", "{\"enabled\":true}");
    record(&made, 1, &[]);
    record(&made, 2, &[]);
    blocked(&made, 1);
    let retry = done(&made, "retry-now", &row(1));
    assert_eq!(word(&retry, "usage_check"), "not_written");
    assert!(word(&retry, "note").contains("could not be written"));
    assert_eq!(
        word(&done(&made, "retry-now", &row(2)), "usage_check"),
        "asked"
    );

    let some = done(&made, "rescan", "null");
    assert_eq!(word(&some, "usage_check"), "asked");
    assert_eq!(some.get("usage_asked"), Some(&Value::from(1)));
    assert_eq!(some.get("usage_not_written"), Some(&Value::from(1)));

    let _ = std::fs::remove_file(
        std::path::Path::new(&made.control.paths.state_dir)
            .join("usage-checks")
            .join(key(2)),
    );
    blocked(&made, 2);
    let none = done(&made, "rescan", "null");
    assert_eq!(word(&none, "usage_check"), "not_written");
    assert_eq!(none.get("usage_asked"), Some(&Value::from(0)));
    assert_eq!(none.get("usage_not_written"), Some(&Value::from(2)));
}
