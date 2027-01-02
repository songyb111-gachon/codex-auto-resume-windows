use super::*;
use crate::answers::record;

#[test]
fn a_report_is_not_written_from_part_of_the_log() {
    let made = twin_common::made("report-unread-log");
    record(&made, 1, &[]);
    let log = std::path::PathBuf::from(&made.control.paths.log_file);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "").unwrap();
    let older = format!("{}.1", made.control.paths.log_file);
    std::fs::write(&older, "").unwrap();
    let refusal = || {
        let report = made.control.own_report().unwrap().into_object().unwrap();
        word(&report, "refusal")
    };
    // Read whole, it names no version yet.
    assert_eq!(refusal(), "no_engine_version");
    for path in [&older, &made.control.paths.log_file] {
        let held = locked(path);
        assert_eq!(refusal(), "log_unreadable");
        drop(held);
    }
    assert_eq!(refusal(), "no_engine_version");
}
