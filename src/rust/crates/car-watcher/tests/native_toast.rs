//! One process, one environment. Neither completion route needs powershell.exe.
use car_machine::json::Value;
use car_surface::{notifier, speech::Speech};

#[test]
fn both_copies_reach_the_guard_even_without_powershell() {
    let record = std::env::temp_dir().join(format!("car-native-toast-{}.txt", std::process::id()));
    // SAFETY: the only test in this executable, before starting any worker.
    unsafe {
        std::env::set_var("CAR_NO_REAL_TOAST", &record);
        std::env::set_var("SystemRoot", record.parent().unwrap());
    }
    assert!(car_platform::pwsh::executable().is_none());
    let speech = Speech::new("en", &car_platform::localclock::Crt);
    let notice = notifier::build_power_stopped(&speech, &Value::Bool(false)).unwrap();
    for shown in [false, true] {
        assert!(!car_watcher::notices::complete(
            &notice,
            &Value::Bool(shown)
        ));
    }
    let recorded = std::fs::read_to_string(&record).unwrap_or_default();
    let _ = std::fs::remove_file(record);
    assert_eq!(recorded, "toast\ntoast\n");
}
