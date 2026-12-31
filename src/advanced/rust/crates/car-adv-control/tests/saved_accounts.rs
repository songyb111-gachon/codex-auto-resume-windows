//! Which saved account is in use, and that Read usage never opens it: over pretend accounts in a scratch folder. No
//! account, sign-in or process of this PC is asked.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use car_adv_control::control::autoswitch::{HELD, READ, Reading, meters, read_all};
use car_adv_control::control::context::{Context, Owner};
use car_adv_control::control::{fleet, powertasks};
use car_adv_policy::arming::{Arming, States};
use car_adv_policy::registry::{self, Registry};
use car_adv_store::profiles::Profiles;
use car_adv_store::state::faults::Faults;
use car_adv_store::state::seam::Tokens;
use car_adv_store::state::seam::accounts::{Failure, Host};
use car_adv_store::state::{AdvancedState, Error};
use car_config::Paths;
use car_machine::json::{Map, Value, from_str};
use car_policy::plug::Point;

const NOW: f64 = 1_800_000_000.0;

struct Plain;
impl Tokens for Plain {
    fn hex(&self, count: usize) -> String {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        format!("{next:0>width$x}", width = count * 2)
    }
}
impl Host for Plain {
    fn seal(&self, data: &[u8]) -> Result<Vec<u8>, Failure> {
        Ok(data.to_vec())
    }
    fn open(&self, blob: &[u8]) -> Result<Vec<u8>, Failure> {
        Ok(blob.to_vec())
    }
    fn lock(&self, _: &Path, _: f64) -> Result<Box<dyn std::any::Any>, Failure> {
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

struct Page {
    state: AdvancedState,
    folder: PathBuf,
    accounts: Profiles,
}
impl Drop for Page {
    fn drop(&mut self) {
        self.state.close();
        std::fs::remove_dir_all(&self.folder).unwrap();
    }
}
impl Page {
    /// The accounts `a` and `b` saved.
    fn new(name: &str) -> (Self, String, String) {
        let folder =
            std::env::temp_dir().join(format!("car-saved-accounts-{name}-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let root = folder.to_string_lossy();
        let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
        let state = AdvancedState::new(
            Paths::new(Some(&root), &root, &|_| None, os).unwrap(),
            Arc::new(registry::product(false).unwrap()),
            Box::new(|| NOW),
            Arc::new(Plain),
        );
        let accounts = Profiles::new(&folder, Arc::new(Plain), Box::new(|| NOW));
        let save = |name: &str| {
            let sign_in = format!(r#"{{"tokens":{{"id_token":"planted-{name}"}}}}"#);
            let email = Value::from(format!("{name}@x.com").as_str());
            let plan = Value::from("plus");
            accounts.save(sign_in.as_bytes(), &email, &plan).unwrap()
        };
        let (a, b) = (save("a"), save("b"));
        let page = Self {
            state,
            folder,
            accounts,
        };
        (page, a, b)
    }

    /// Read usage at `now` with `read_real`'s answer: how it ended, and the accounts opened on a scratch home.
    fn read(&self, now: f64, read_real: &dyn Fn() -> Value) -> (&'static str, Vec<String>) {
        let opened = RefCell::new(Vec::new());
        let run = |_: &Profiles, id: &str, _: i64| {
            opened.borrow_mut().push(id.to_owned());
            Ok(Map::new())
        };
        let ended = read_all(&self.accounts, &self.folder, &run, read_real, &|| now);
        (ended.unwrap(), opened.into_inner())
    }

    /// Each account's row at `now`, the watcher having read `used` percent at `read_at`: (in use, the 5-hour window).
    fn rows(&self, now: f64, read_at: f64, used: f64) -> Vec<(String, bool, Option<f64>)> {
        let live = from_str(&format!(
            r#"{{"read_at":{read_at},"windows":[{{"bucket":"codex","window":"primary","used_percent":{used:?},
                "window_minutes":300,"reset_at":{}}}]}}"#,
            now + 60.0
        ));
        let reading = Reading::default();
        let shown = meters(self, &self.accounts, &reading, now, Some(live.unwrap())).unwrap();
        let Some(Value::Array(rows)) = shown.get("profiles") else {
            panic!("no rows");
        };
        let row = |row: &Value| {
            let row = row.clone().into_object().unwrap();
            let five = row.get("five_hour").cloned().unwrap_or(Value::Null);
            let used = five.into_object().ok().and_then(|five| {
                car_machine::scalar::number_of(five.get("used").unwrap_or(&Value::Null)).ok()
            });
            let Some(Value::Str(id)) = row.get("id") else {
                panic!("no id");
            };
            let in_use = row.get("in_use") == Some(&Value::Bool(true));
            (id.as_str().unwrap().to_owned(), in_use, used)
        };
        rows.iter().map(row).collect()
    }

    fn row(&self, id: &str, now: f64, read_at: f64, used: f64) -> (bool, Option<f64>) {
        let rows = self.rows(now, read_at, used);
        let found = rows.into_iter().find(|row| row.0 == id).unwrap();
        (found.1, found.2)
    }
}
impl Context for Page {
    fn state(&self) -> &AdvancedState {
        &self.state
    }
    fn faults(&self) -> &Faults {
        unreachable!()
    }
    fn registry(&self) -> &Registry {
        &self.state.registry
    }
    fn paths(&self) -> &Paths {
        &self.state.paths
    }
    fn now(&self) -> f64 {
        NOW
    }
    fn states(&self, _: bool, _: &[&str]) -> Result<States, Error> {
        unreachable!()
    }
    fn arming(&self) -> Arming<'_> {
        unreachable!()
    }
    fn wants(&self, _: Point) -> Result<bool, Error> {
        unreachable!()
    }
    fn owner(&self) -> Weak<dyn Owner> {
        unreachable!()
    }
    fn fleet(&self) -> &'static dyn fleet::Files {
        unreachable!()
    }
    fn power_tasks(&self) -> Box<dyn powertasks::Stand> {
        unreachable!()
    }
    fn faulted(&self, _: &str) -> Result<(), Error> {
        Ok(())
    }
}

fn signed_in(name: &str) -> Value {
    from_str(&format!(
        r#"{{"present":true,"email":"{name}@x.com","kind":"chatgpt","plan_word":"plus"}}"#
    ))
    .unwrap()
}

/// The switch is done right after Codex said who is signed in: `b` is the account in use now, and opening it a second time
/// would change its keys under the running app.
#[test]
fn a_switch_while_codex_is_asked_opens_no_account() {
    let (page, _, _) = Page::new("moved");
    let read_real = || {
        let found = signed_in("a");
        page.accounts.mark_switched("b@x.com").unwrap();
        found
    };
    assert_eq!(page.read(NOW, &read_real), (HELD, Vec::new()));
}

#[test]
fn a_switch_that_is_not_settled_opens_no_account() {
    let (page, a, b) = Page::new("unsettled");
    let (a, b) = (Value::from(a.as_str()), Value::from(b.as_str()));
    let (step, none) = (Value::from("swap"), Value::Null);
    let tries = Value::from(0);
    let accounts = &page.accounts;
    accounts
        .begin(&a, &b, &step, &tries, &none, &none, &none)
        .unwrap();
    assert_eq!(page.read(NOW, &|| signed_in("a")), (HELD, Vec::new()));
}

/// `c` is signed in and was never saved: the account that was in use before it is not, and shows none of its numbers.
#[test]
fn an_account_that_is_not_saved_makes_no_saved_one_the_one_in_use() {
    let (page, a, b) = Page::new("unsaved");
    assert_eq!(page.read(NOW, &|| signed_in("a")), (READ, vec![b.clone()]));
    assert_eq!(page.row(&a, NOW, NOW, 71.0), (true, Some(71.0)));
    let (ended, mut opened) = page.read(NOW + 60.0, &|| signed_in("c"));
    opened.sort();
    let mut both = vec![a.clone(), b.clone()];
    both.sort();
    assert_eq!((ended, opened), (READ, both));
    for id in [&a, &b] {
        assert_eq!(page.row(id, NOW + 60.0, NOW + 60.0, 93.0), (false, None));
    }
}

#[test]
fn a_clock_set_back_leaves_the_account_in_use_the_one_last_read() {
    let (page, a, b) = Page::new("clock");
    page.read(NOW, &|| signed_in("a"));
    let earlier = NOW - 7200.0;
    page.read(earlier, &|| signed_in("b"));
    assert_eq!(page.row(&b, earlier, earlier, 40.0), (true, Some(40.0)));
    assert_eq!(page.row(&a, earlier, earlier, 40.0), (false, None));
}

/// Right after a switch the watcher's last reading is still the account's before it.
#[test]
fn a_reading_from_before_the_switch_is_not_the_new_accounts() {
    let (page, _, b) = Page::new("stale");
    page.read(NOW, &|| signed_in("b"));
    let used_at = [("used_at".to_owned(), Value::from(NOW as i64))];
    let id = Value::from(b.as_str());
    page.accounts.update(&id, &used_at).unwrap();
    assert_eq!(page.row(&b, NOW + 5.0, NOW - 30.0, 97.0), (true, None));
    assert_eq!(
        page.row(&b, NOW + 60.0, NOW + 30.0, 12.0),
        (true, Some(12.0))
    );
}
