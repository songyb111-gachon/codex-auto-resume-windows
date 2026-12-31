//! What a switch left, while the sign-in file is held, after its accounts were changed, and what Save keeps beside it.

use std::os::windows::fs::OpenOptionsExt;

use super::*;

impl Case {
    /// The new account's sign-in in place, and the switch that put it there not settled.
    fn left(name: &str, step: &str) -> Self {
        let case = Self::new(name);
        std::fs::write(case.codex.join(authfile::NAME), sign_in("new")).unwrap();
        let (put_in, previous) = (bytes_value(&sign_in("new")), bytes_value(&sign_in("old")));
        let (tries, email) = (Value::from(0), text("new@x.com"));
        let begun = case.store.begin(
            &case.old,
            &case.new,
            &text(step),
            &tries,
            &put_in,
            &previous,
            &email,
        );
        begun.unwrap();
        case
    }

    /// The look that settles it: Codex answers `found`, and is not running.
    fn settled(&self, found: Value) -> Option<&'static str> {
        recover(
            &self.world(),
            &self.store,
            &self.codex,
            &|| found.clone(),
            None,
        )
        .unwrap()
    }
}

#[test]
fn a_sign_in_file_held_by_another_program_forgets_no_way_back() {
    for (step, waits) in [(BACK, NOT_PUT_BACK), (VERIFY, UNVERIFIED)] {
        let case = Case::left(&format!("held-{step}"), step);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(case.codex.join(authfile::NAME))
            .unwrap();
        assert_eq!(case.settled(account("someone")), Some(waits), "{step}");
        assert!(case.intent(), "{step}");
        let world = case.world();
        assert_eq!(unwind(&world, &case.store, Some(&case.codex)), Ok(false));
        assert!(case.intent(), "{step}");
        drop(held);
        let done = case.settled(account("someone"));
        assert_eq!(done, Some(NOT_SIGNED_IN), "{step}");
        assert_eq!(case.in_place(), sign_in("old"), "{step}");
        assert!(!case.intent(), "{step}");
    }
}
