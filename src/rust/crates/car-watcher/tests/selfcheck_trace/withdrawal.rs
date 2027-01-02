use super::*;

#[test]
fn a_failed_build_keeps_an_intervening_withdrawal_until_the_first_tick() {
    let trace = observe(Withdrawn, &[100000., 100060., 100120., 100180., 100240.]);
    assert_eq!(trace.matches("withdrawn").count(), 1, "{trace}");
    assert!(trace.find("withdrawn").unwrap() < trace.find(" tick ").unwrap());
}

#[test]
fn a_lock_folder_appearing_brings_the_retry_forward() {
    let trace = observe(LockAppears, &[100000., 100060., 100120.]);
    assert_eq!(trace.matches("build").count(), 3, "{trace}");
}

#[test]
fn shared_executable_is_discovered_before_the_first_compatibility_check() {
    let trace = observe(FailedDefault, &[100000.]);
    assert!(trace.contains("build discover compat "), "{trace}");
    assert_eq!(trace.matches("compat").count(), 1);
}
