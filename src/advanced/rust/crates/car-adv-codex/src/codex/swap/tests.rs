//! What a failure at each call of a switch and a read leaves with: its class, its words, and whether the intent stays.
//! No account, process or app of this PC is asked.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::state::seam::accounts::{Failure, Host};

mod current;
mod left;

const NOW: f64 = 1_800_000_000.0;

#[derive(Default)]
struct Seal {
    next: AtomicUsize,
    /// The saved accounts are another process's.
    held: AtomicBool,
}
impl Tokens for Seal {
    fn hex(&self, count: usize) -> String {
        let next = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        format!("{next:0>width$x}", width = count * 2)
    }
}
impl Host for Seal {
    fn seal(&self, data: &[u8]) -> Result<Vec<u8>, Failure> {
        Ok(data.to_vec())
    }
    fn open(&self, blob: &[u8]) -> Result<Vec<u8>, Failure> {
        Ok(blob.to_vec())
    }
    fn lock(&self, _: &Path, _: f64) -> Result<Box<dyn std::any::Any>, Failure> {
        if self.held.load(Ordering::SeqCst) {
            return Err(Failure("held".into()));
        }
        Ok(Box::new(()))
    }
    fn private(&self, _: &Path) {}
    fn sweep(&self, _: &Path, _: Option<&Path>) {}
    fn unwind(&self, _: &Value, _: Option<&Path>) -> bool {
        true
    }
    fn token(&self, count: usize) -> String {
        self.hex(count)
    }
}

fn json(text: &str) -> Value {
    car_machine::json::from_str(text).unwrap()
}

fn sign_in(name: &str) -> Vec<u8> {
    format!(r#"{{"tokens":{{"id_token":"planted-{name}"}}}}"#).into_bytes()
}

struct Case {
    folder: PathBuf,
    codex: PathBuf,
    seal: Arc<Seal>,
    store: Profiles,
    system: car_codex::system::Platform,
    old: Value,
    new: Value,
}

impl Case {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("car-switch-fails-{name}-{}", std::process::id()));
        let codex = folder.join("codex");
        std::fs::create_dir_all(&codex).unwrap();
        std::fs::write(codex.join(authfile::NAME), sign_in("old")).unwrap();
        let seal = Arc::new(Seal::default());
        let store = Profiles::new(&folder, seal.clone(), Box::new(|| NOW));
        let save = |name: &str| {
            let email = text(&format!("{name}@x.com"));
            text(&store.save(&sign_in(name), &email, &text("plus")).unwrap())
        };
        let (old, new) = (save("old"), save("new"));
        Self {
            folder,
            codex,
            seal,
            old,
            new,
            system: car_codex::system::Platform::new(),
            store,
        }
    }

    fn world(&self) -> World<'_> {
        World {
            tokens: self.seal.as_ref(),
            private: &|_| true,
            pause: &|_| {},
            inventory: &|| Some(Vec::new()),
            own: &Vec::new,
            system: &self.system,
            app_running: &|| Some(false),
            clock: &|| 0.0,
            sleep: &|_| {},
        }
    }

    fn in_place(&self) -> Vec<u8> {
        std::fs::read(self.codex.join(authfile::NAME)).unwrap()
    }

    fn intent(&self) -> bool {
        !matches!(self.store.intent().unwrap(), Value::Null)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).unwrap();
    }
}

fn account(name: &str) -> Value {
    json(&format!(
        r#"{{"present":true,"email":"{name}@x.com","plan_word":"plus"}}"#
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    FirstRead,
    Restart,
    LaterRead,
}

#[test]
fn a_failure_at_each_call_of_a_switch_leaves_as_it_came() {
    let own = |class: &str| Err(Fault::new(class, "its own words"));
    let cases = [
        // before anything was begun the read's own failure leaves whole, an operating system's too
        (At::FirstRead, "Odd", own("Odd"), false, false),
        (At::FirstRead, "OSError", own("OSError"), false, false),
        (At::FirstRead, "Locked", Ok(LOCKED), false, false),
        // nothing was put in: the intent ends
        (At::Restart, "Odd", own("Odd"), false, false),
        (At::Restart, "OSError", Ok(FAILED), false, false),
        (At::Restart, "AuthFileError", Ok(FAILED), false, false),
        // the new sign-in is in: the intent stays for the recovery
        (At::LaterRead, "Odd", own("Odd"), true, true),
        (At::LaterRead, "OSError", Ok(FAILED), true, true),
    ];
    for (index, (at, class, expected, swapped, intent)) in cases.into_iter().enumerate() {
        let case = Case::new(&format!("switch-{index}"));
        let fault = || Fault::new(class, "its own words");
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            let wanted = if reads.get() == 1 {
                At::FirstRead
            } else {
                At::LaterRead
            };
            if at == wanted {
                Err(fault())
            } else {
                Ok(account("old"))
            }
        };
        let mut restart = |between: &mut dyn FnMut() -> Result<(), Fault>| {
            if at == At::Restart {
                return Err(fault());
            }
            between()?;
            Ok(Some((text("restarted"), Value::Null)))
        };
        let world = case.world();
        let done = switch_reading(
            &world,
            &case.store,
            &case.codex,
            &case.new,
            &mut restart,
            &read,
            None,
        );
        assert_eq!(done, expected, "{at:?} {class}");
        let in_place = sign_in(if swapped { "new" } else { "old" });
        assert_eq!(case.in_place(), in_place, "{at:?} {class}");
        assert_eq!(case.intent(), intent, "{at:?} {class}");
    }
}

#[test]
fn an_account_that_is_no_object_is_named_with_the_attribute_it_lacks() {
    let case = Case::new("odd-account");
    let missing = Fault::new("AttributeError", "object has no attribute 'get'");
    let mut restart = |_: &mut dyn FnMut() -> Result<(), Fault>| unreachable!("a restart");
    let world = case.world();
    let switched = switch(
        &world,
        &case.store,
        &case.codex,
        &case.new,
        &mut restart,
        &|| Value::Null,
        None,
    );
    assert_eq!(switched, Err(missing.clone()));
    let saved = save_current(&case.store, &case.codex, &|| Value::Null);
    assert_eq!(saved, Err(missing));
    assert_eq!(
        no_attribute("lower").to_string(),
        "AttributeError: object has no attribute 'lower'"
    );
}

/// A session that fails at its opening, its first call or its second.
struct Fails(&'static str, &'static str, RefCell<Vec<String>>);
struct Asked<'a>(&'a Fails);
impl Opener for Fails {
    fn open(&self, _: Option<&Path>) -> Result<Box<dyn account::Session + '_>, Fault> {
        self.2.borrow_mut().push("open".into());
        if self.0 == "open" {
            return Err(Fault::new(self.1, "its own words"));
        }
        Ok(Box::new(Asked(self)))
    }
}
impl account::Session for Asked<'_> {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, Fault> {
        self.0.2.borrow_mut().push(method.to_owned());
        if self.0.0 == method {
            return Err(Fault::new(self.0.1, "its own words"));
        }
        Ok(json(
            r#"{"account":{"type":"chatgpt","email":"new@x.com","planType":"plus"}}"#,
        ))
    }
}

#[test]
fn a_failure_at_each_call_of_a_read_leaves_the_account_unread_and_dated() {
    for (at, calls) in [("open", 1), (ACCOUNT_READ, 2), (USAGE_READ, 3)] {
        for class in ["Odd", "OSError", "Locked", "AdapterError"] {
            let case = Case::new("read");
            let fails = Fails(at, class, RefCell::default());
            let found = read_profile(&case.world(), &case.store, &case.new, &fails, None);
            assert_eq!(found, Ok(unread()), "{at} {class}");
            assert_eq!(fails.2.borrow().len(), calls, "{at} {class}");
            let kept = case.store.get(&case.new).unwrap();
            assert_eq!(kept.get("unread_at"), Some(&Value::from(NOW as i64)));
        }
    }
}

#[test]
fn saved_accounts_held_elsewhere_are_said_as_held() {
    let case = Case::new("held");
    case.seal.held.store(true, Ordering::SeqCst);
    let held = locked(&case.store, 0.0, || Ok(())).unwrap_err();
    assert_eq!(held, Fault::new("Locked", "the saved accounts are held"));
    assert!(held.is(Kind::Locked) && held.is_os() && held.is_profile());
    let world = case.world();
    let fails = Fails("open", "Odd", RefCell::default());
    let found = read_profile(&world, &case.store, &case.new, &fails, None);
    assert_eq!(found, Ok(unread()));
    assert!(fails.2.borrow().is_empty());
    let email = Fault::new("Locked", "the saved accounts are held");
    let saved = save_current(&case.store, &case.codex, &|| account("old"));
    assert!(email.is_os());
    assert_eq!(saved, Ok(None));
    let null = Value::Null;
    let zero = Value::from(0);
    let begun = case.store.begin(
        &case.old,
        &case.new,
        &text(SWAP),
        &zero,
        &null,
        &null,
        &null,
    );
    begun.unwrap();
    let recovered = recover(&world, &case.store, &case.codex, &|| account("old"), None);
    assert_eq!(recovered, Ok(Some(LOCKED)));
    assert!(case.intent());
}

#[test]
fn what_an_intent_lacks_is_named_and_loses_nothing_at_delete_all() {
    let case = Case::new("intent");
    let previous = |intent: &str| previous_of(&case.store, &json(intent)).unwrap_err();
    let unopened = Fault::new("ProfileError", "the intent's copy cannot be opened");
    assert_eq!(previous(r#"{"previous":"!"}"#), unopened);
    assert_eq!(previous(r#"{"previous":"e30x"}"#), unopened);
    assert_eq!(previous("{}"), Fault::new("KeyError", "from"));
    assert_eq!(
        previous(r#"{"from":"none"}"#),
        Fault::new("ProfileError", "no such profile")
    );
    // an intent with nothing to put back does not hold a deletion
    let null = Value::Null;
    let zero = Value::from(0);
    let begun = case.store.begin(
        &text("none"),
        &case.new,
        &text(SWAP),
        &zero,
        &null,
        &null,
        &null,
    );
    begun.unwrap();
    let world = case.world();
    assert_eq!(unwind(&world, &case.store, Some(&case.codex)), Ok(true));
}

#[test]
fn a_usage_reading_keeps_the_class_of_what_it_could_not_read() {
    let window = json(r#"{"used_percent":1,"window":["primary"]}"#);
    assert_eq!(
        meters(&[window]),
        Err(Fault::new("TypeError", "unhashable type"))
    );
    let huge = json(&format!(
        r#"{{"used_percent":1{},"window":"primary"}}"#,
        "0".repeat(400)
    ));
    assert_eq!(meters(&[huge]), Err(Fault::new("OverflowError", "float()")));
    assert_eq!(
        core("OverflowError"),
        Fault::new("OverflowError", "raised by core's usage reading")
    );
}

#[test]
fn a_time_that_is_no_number_is_not_kept() {
    let case = Case::new("until");
    let mut found = unread();
    found.insert(Str::new("full_until"), Value::Float(f64::INFINITY));
    let noted = note_read(&case.store, &case.new, b"", None, &found, None);
    let refused = Fault::new("ValueError", "cannot convert float");
    assert_eq!(noted, Err(refused));
}

#[test]
fn a_sign_in_that_cannot_be_read_is_not_the_copy_and_anything_else_leaves() {
    let case = Case::new("place");
    let copy = Copy::Bytes(sign_in("old"));
    assert_eq!(is_in_place(&case.codex, &copy), Ok(true));
    std::fs::write(case.codex.join(authfile::NAME), "planted, no object").unwrap();
    assert_eq!(is_in_place(&case.codex, &copy), Ok(false));
    std::fs::remove_file(case.codex.join(authfile::NAME)).unwrap();
    assert_eq!(is_in_place(&case.codex, &copy), Ok(false));
}

#[test]
fn no_sign_in_reaches_a_printed_copy_or_a_failure() {
    let sealed = sign_in("old");
    let digest = Value::from("planted-digest");
    for (copy, said) in [
        (Copy::Bytes(sealed.clone()), "Bytes"),
        (Copy::Digest(digest.clone()), "Digest"),
        (Copy::Other(digest), "Other"),
    ] {
        assert_eq!(format!("{copy:?}"), said);
    }
    let case = Case::new("words");
    let broken = b"{\"tokens\":\"planted".to_vec();
    std::fs::write(case.codex.join(authfile::NAME), broken).unwrap();
    let fault = authfile::read(&case.codex).unwrap_err();
    assert!(fault.is(Kind::SignIn));
    assert!(!format!("{fault} {fault:?}").contains("planted"));
}
