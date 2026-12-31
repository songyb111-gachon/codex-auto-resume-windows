use super::*;

#[test]
fn quiet_children_use_a_single_timed_wait() {
    let mut all = Vec::new();
    for retry in [false, true] {
        let limit = Duration::from_secs(1);
        let mut looks = Vec::new();
        let answer = wait_for_exit(limit, retry, |duration| {
            looks.push(duration);
            Ok(None::<i32>)
        });
        assert_eq!(answer, None);
        eprintln!("quiet child, retry errors {retry}: {} waits", looks.len());
        all.push(looks);
    }
    assert_eq!(
        all,
        [vec![Duration::from_secs(1)], vec![Duration::from_secs(1)]]
    );
}

#[test]
fn an_exit_is_observed_even_at_zero_and_an_unfinished_child_has_no_status() {
    for status in [Some(23), None] {
        let mut checks = 0;
        let result = wait_for_exit(Duration::ZERO, true, |limit| {
            assert!(limit.is_zero());
            checks += 1;
            Ok(status)
        });
        assert_eq!((checks, result), (1, status));
    }
}

#[test]
fn a_long_wait_is_finite_and_can_still_report_an_exit() {
    let mut waits = 0;
    let result = wait_for_exit(Duration::from_millis(u32::MAX.into()), true, |limit| {
        assert!(limit.as_millis() < u32::MAX as u128);
        waits += 1;
        Ok((waits == 2).then_some(17))
    });
    assert_eq!(result, Some(17));
}

#[test]
fn only_a_running_child_gets_another_chance_after_an_error() {
    for retry in [false, true] {
        let mut calls = 0;
        let result = wait_for_exit(Duration::from_secs(1), retry, |_| {
            calls += 1;
            if calls == 1 {
                Err(std::io::ErrorKind::Interrupted.into())
            } else {
                Ok(Some(9))
            }
        });
        assert_eq!(result, retry.then_some(9));
        assert_eq!(calls, if retry { 2 } else { 1 });
    }
}
