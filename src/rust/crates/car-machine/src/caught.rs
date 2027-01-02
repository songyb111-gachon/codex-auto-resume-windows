//! The one panic catcher: `try: body() except Exception` for a panic as well as an error, shared by
//! every crate that holds a boundary where the reference catches an exception - car-scheduler's `caught` and
//! car-engine's wrapped seams (`caught.rs`), car-surface's `seam::caught`, and the hosts. It sits here because
//! car-machine is the one crate all of them may name.
//!
//! What each boundary answers is still its own (the engine's `Err("Exception")`, the surface's failure, an
//! attribute's `None`); this module gives them the one way to catch and the one way to read what a panic carried. A
//! failure somebody expects is an `Err`, never a panic: the one unwind this program starts itself is [`NoHome`].

use crate::lax::{FaultContext, FaultKind};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// What a panic carries.
pub type Payload = Box<dyn Any + Send>;

/// What unwinds where neither USERPROFILE nor HOMEPATH says whose home this is (`Path.home()`'s failure). Every name
/// and lock the program would make next depends on it, so it leaves everything up to the edge of the process; there it
/// is said with its own words, which a panic nobody meant is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoHome;

impl NoHome {
    pub const WORDS: &'static str = "Could not determine home directory.";
}

/// `body()`, its panic caught: the value, or what the panic carried.
pub fn catch<T>(body: impl FnOnce() -> T) -> Result<T, Payload> {
    catch_unwind(AssertUnwindSafe(body))
}

/// `try: body() except Exception as error: answer(error)`: an `Err` is the body's own; a panic is `as_error` of what
/// it carried.
pub fn caught<T, E>(
    body: impl FnOnce() -> Result<T, E>,
    as_error: impl FnOnce(Payload) -> E,
) -> Result<T, E> {
    catch(body).unwrap_or_else(|payload| Err(as_error(payload)))
}

/// The words a panic was started with; None where it carried no text.
pub fn words(payload: &(dyn Any + Send)) -> Option<&str> {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
}

/// A panic as a failure: [`NoHome`] is what it is; every other is one nobody meant, with its words (empty where it has
/// none). Words are never read for a kind.
pub fn fault_of(payload: &(dyn Any + Send)) -> FaultContext<'_> {
    let said = match kind_of(payload) {
        FaultKind::Runtime => NoHome::WORDS,
        _ => words(payload).unwrap_or_default(),
    };
    FaultContext::new(kind_of(payload), said)
}

/// The kind alone, for a boundary that keeps no words.
pub fn kind_of(payload: &(dyn Any + Send)) -> FaultKind {
    if payload.is::<NoHome>() {
        FaultKind::Runtime
    } else {
        FaultKind::UnexpectedPanic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_the_error_its_boundary_makes_of_it() {
        let ok: Result<i32, String> = caught(|| Ok(1), |_| "never".into());
        assert_eq!(ok, Ok(1));
        let err: Result<i32, String> = caught(|| Err("its own".into()), |_| "never".into());
        assert_eq!(err, Err("its own".to_owned()));
        let panicked: Result<i32, FaultKind> = caught(|| panic!("gone"), |p| kind_of(&*p));
        assert_eq!(panicked, Err(FaultKind::UnexpectedPanic));
    }

    #[test]
    fn only_the_missing_home_is_told_apart_and_words_never_make_a_kind() {
        let seen = |body: fn()| {
            let payload = catch(body).expect_err("it panics");
            let found = fault_of(&*payload);
            assert_eq!(found.kind(), Some(kind_of(&*payload)));
            assert_eq!(words(&*payload).unwrap_or(NoHome::WORDS), found.message());
            found.to_string()
        };
        assert_eq!(
            seen(|| panic!("ValueError: no")),
            "Exception: ValueError: no"
        );
        assert_eq!(
            seen(|| panic!("{}", String::from("KeyError: 'x'"))),
            "Exception: KeyError: 'x'"
        );
        assert_eq!(seen(|| panic!("no colon")), "Exception: no colon");
        assert_eq!(
            seen(|| std::panic::panic_any(NoHome)),
            "RuntimeError: Could not determine home directory."
        );
        let other = catch(|| std::panic::panic_any(7_u8)).expect_err("it panics");
        assert_eq!(words(&*other), None);
        assert_eq!(fault_of(&*other).to_string(), "Exception");
    }
}
