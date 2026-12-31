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

    fn auth(&self, id: &Value) -> Vec<u8> {
        auth_of(&self.store.get(id).unwrap())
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

#[test]
fn an_account_saved_again_leaves_the_switch_its_own_copy() {
    for step in [BACK, VERIFY] {
        let case = Case::left(&format!("again-{step}"), step);
        let (email, plan) = (text("new@x.com"), text("plus"));
        case.store.save(&sign_in("newer"), &email, &plan).unwrap();
        let done = case.settled(account("someone"));
        assert_eq!(done, Some(NOT_SIGNED_IN), "{step}");
        assert_eq!(case.in_place(), sign_in("old"), "{step}");
    }
}

/// Codex wrote its file anew after the switch, and the account was saved with that one: it is the switch's as well.
#[test]
fn a_file_the_account_was_saved_with_since_goes_back_too() {
    let case = Case::left("anew", VERIFY);
    std::fs::write(case.codex.join(authfile::NAME), sign_in("newer")).unwrap();
    let (email, plan) = (text("new@x.com"), text("plus"));
    case.store.save(&sign_in("newer"), &email, &plan).unwrap();
    assert_eq!(case.settled(account("someone")), Some(NOT_SIGNED_IN));
    assert_eq!(case.in_place(), sign_in("old"));
}

#[test]
fn an_account_deleted_right_after_the_change_still_goes_back() {
    let case = Case::new("deleted");
    let reads = Cell::new(0);
    // The watcher ends where the account is read after the change.
    let read = || {
        reads.set(reads.get() + 1);
        if reads.get() == 1 {
            return Ok(account("old"));
        }
        Err(Fault::new("Odd", "ended"))
    };
    let mut restart = |between: &mut dyn FnMut() -> Result<(), Fault>| {
        between()?;
        Ok(Some((text("restarted"), Value::Null)))
    };
    let world = case.world();
    let (store, codex) = (&case.store, &case.codex);
    let done = switch_reading(&world, store, codex, &case.new, &mut restart, &read, None);
    assert!(done.is_err() && case.in_place() == sign_in("new"));
    assert!(case.store.delete(&case.new) && case.store.delete(&case.old));
    assert_eq!(case.settled(account("someone")), Some(NOT_SIGNED_IN));
    assert_eq!(case.in_place(), sign_in("old"));
}

/// v0.6.30 wrote down which accounts a switch was between and nothing of them: they still say what to put back, whatever is
/// done to them before the switch is settled.
#[test]
fn a_switch_begun_without_its_copies_is_given_them_before_an_account_changes() {
    type Change<'a> = (&'a str, &'a dyn Fn(&Case));
    let changes: [Change; 3] = [
        ("nothing", &|_| {}),
        ("saved", &|case| {
            let saved = save_current(&case.store, &case.codex, &|| account("new"));
            assert_eq!(saved.unwrap().map(|id| text(&id)), Some(case.new.clone()));
        }),
        ("deleted", &|case| {
            carry(&case.store).unwrap();
            assert!(case.store.delete(&case.new) && case.store.delete(&case.old));
        }),
    ];
    for (name, change) in changes {
        let case = Case::new(&format!("bare-{name}"));
        std::fs::write(case.codex.join(authfile::NAME), sign_in("new")).unwrap();
        let none = Value::Null;
        let tries = Value::from(0);
        let step = text(SWAP);
        case.store
            .begin(&case.old, &case.new, &step, &tries, &none, &none, &none)
            .unwrap();
        change(&case);
        let done = case.settled(account("someone"));
        assert_eq!(done, Some(NOT_SIGNED_IN), "{name}");
        assert_eq!(case.in_place(), sign_in("old"), "{name}");
    }
}

/// Another switch waits to be settled: a new one would write over what it left.
#[test]
fn a_switch_does_not_begin_over_one_that_is_not_settled() {
    let case = Case::left("standing", VERIFY);
    let mut restart = |_: &mut dyn FnMut() -> Result<(), Fault>| unreachable!("a restart");
    let world = case.world();
    let (store, codex) = (&case.store, &case.codex);
    let read = || account("new");
    let done = switch(&world, store, codex, &case.old, &mut restart, &read, None);
    assert_eq!(done, Ok(LOCKED));
    assert_eq!(case.settled(account("someone")), Some(NOT_SIGNED_IN));
}

/// The account in use changes while Save asks Codex who it is.
#[test]
fn save_keeps_one_accounts_sign_in_under_its_own_address() {
    let case = Case::new("save-race");
    let file = case.codex.join(authfile::NAME);
    let read = || {
        let was = std::fs::read(&file).unwrap();
        std::fs::write(&file, sign_in("new")).unwrap();
        account(if was == sign_in("old") { "old" } else { "new" })
    };
    let saved = save_current(&case.store, &case.codex, &read).unwrap();
    assert_eq!(case.auth(&case.old), sign_in("old"));
    assert_eq!(case.auth(&case.new), sign_in("new"));
    assert_eq!(saved.map(|id| text(&id)), Some(case.new.clone()));
}

/// Codex writes its sign-in file each time it is asked: nothing is saved that was not seen twice alike.
#[test]
fn save_refuses_a_file_that_never_stands_still() {
    let case = Case::new("save-moves");
    let reads = Cell::new(0);
    let read = || {
        reads.set(reads.get() + 1);
        let name = format!("old-{}", reads.get());
        std::fs::write(case.codex.join(authfile::NAME), sign_in(&name)).unwrap();
        account("old")
    };
    assert_eq!(save_current(&case.store, &case.codex, &read), Ok(None));
    assert_eq!(case.auth(&case.old), sign_in("old"));
}
