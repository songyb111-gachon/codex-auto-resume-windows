//! Only a timeout calls for ending the check. An error reading its status leaves it alone.
use super::CHILD_SECONDS;
use std::time::Duration;

pub(super) fn status<C, T>(
    child: &mut C,
    wait: impl FnOnce(&mut C, Duration) -> std::io::Result<Option<T>>,
    end: impl FnOnce(&mut C),
) -> Option<T> {
    let status = wait(child, Duration::from_secs_f64(CHILD_SECONDS)).ok()?;
    if status.is_none() {
        end(child);
    }
    status
}

#[test]
fn a_quiet_child_gets_one_wait_and_is_ended_only_on_timeout() {
    let mut waits = 0;
    let mut ended = 0;
    let mut longest = Duration::ZERO;
    let answer = status(
        &mut ended,
        |_, limit| {
            waits += 1;
            longest = longest.max(limit);
            Ok(None::<i32>)
        },
        |times| *times += 1,
    );
    assert_eq!((answer, ended), (None, 1));
    eprintln!("quiet check: {waits} waits, longest {longest:?}");
    assert_eq!((waits, longest), (1, Duration::from_secs(60)));
}

#[test]
fn an_exit_or_a_read_error_does_not_end_the_child() {
    for code in [Some(0), Some(3), None] {
        let mut calls = 0;
        let answer = status(
            &mut calls,
            |count, _| {
                *count += 1;
                code.map(Some).ok_or(std::io::ErrorKind::Other.into())
            },
            |_| panic!("unexpected end"),
        );
        assert_eq!((answer, calls), (code, 1));
    }
}
