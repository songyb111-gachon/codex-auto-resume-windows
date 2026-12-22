use car_config::logbook::{Clock, Logbook, MAX_BYTES};
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

struct Fixed;

#[test]
#[ignore = "bug hunt: PLAT-6"]
fn a_cr_terminated_log_entry_does_not_leak_into_the_last_line() {
    let file =
        std::env::temp_dir().join(format!("car-v0629-hunt-plat-tail-{}", std::process::id()));
    {
        use std::io::Write;
        File::create_new(&file)
            .unwrap()
            .write_all(b"first\r\nsecond\rthird\r\n")
            .unwrap();
    }
    let lines = car_config::logbook::tail(&file, 1);
    fs::remove_file(file).unwrap();
    assert_eq!(lines, ["third"]);
}

impl Clock for Fixed {
    fn now(&self) -> f64 {
        0.0
    }

    fn utc_offset(&self, _: i64) -> Option<i32> {
        Some(0)
    }
}

#[test]
#[ignore = "bug hunt: PLAT-3"]
fn a_busy_second_backup_preserves_the_first_backup() {
    let dir = std::env::temp_dir().join(format!("car-v0629-hunt-plat-log-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let log = dir.join("watch.log");
    let first = dir.join("watch.log.1");
    let second = dir.join("watch.log.2");
    File::create(&log).unwrap().set_len(MAX_BYTES).unwrap();
    fs::write(&first, b"recent history").unwrap();
    fs::write(&second, b"older history").unwrap();
    {
        // A reader allows reads and writes but keeps Windows from moving or deleting .2.
        let _reader = OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(&second)
            .unwrap();
        Logbook::open(log.to_str().unwrap(), "", &[]).info("next", &Fixed);
    }
    let saved = fs::metadata(&first).map(|m| m.len()).ok();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved, Some(b"recent history".len() as u64));
}
