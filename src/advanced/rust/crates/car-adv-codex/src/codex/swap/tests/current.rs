//! Which saved account is in use, by what was last read of the account signed in.

use super::*;

impl Case {
    fn seen(&self) -> [bool; 2] {
        [&self.old, &self.new].map(|id| {
            let found = self.store.get(id).unwrap();
            matches!(found.get("seen_at"), Some(Value::Int(_)))
        })
    }
}

#[test]
fn the_account_in_use_is_the_one_last_read() {
    let case = Case::new("observed");
    let unknown = json(r#"{"present":null}"#);
    let out = json(r#"{"present":false}"#);
    for (found, seen) in [
        (account("old"), [true, false]),
        (account("new"), [false, true]),
        (unknown, [false, true]),
        (account("somebody"), [false, false]),
        (account("old"), [true, false]),
        (out, [false, false]),
    ] {
        observed(&case.store, &found, NOW);
        assert_eq!(case.seen(), seen);
    }
}

/// The clock was two hours ahead when the old account was read.
#[test]
fn a_switch_and_a_save_name_the_account_in_use_whatever_the_clock_was() {
    for by in ["switch", "save"] {
        let case = Case::new(&format!("ahead-{by}"));
        observed(&case.store, &account("old"), NOW + 7200.0);
        let (store, codex) = (&case.store, &case.codex);
        if by == "save" {
            std::fs::write(codex.join(authfile::NAME), sign_in("new")).unwrap();
            save_current(store, codex, &|| account("new")).unwrap();
        } else {
            let mut restart = |between: &mut dyn FnMut() -> Result<(), Fault>| {
                between()?;
                Ok(Some((text(crate::codex::restart::RESTARTED), Value::Null)))
            };
            let read = || {
                let old = case.in_place() == sign_in("old");
                account(if old { "old" } else { "new" })
            };
            let world = case.world();
            let done = switch(&world, store, codex, &case.new, &mut restart, &read, None);
            assert_eq!(done, Ok(SWITCHED));
        }
        assert_eq!(case.seen(), [false, true], "{by}");
    }
}
