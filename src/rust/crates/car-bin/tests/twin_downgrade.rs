//! Rust twins of what seat amend2 dropped from tests/test_downgrade.py on the Rust core (tests/tag_amendments.json class
//! W-d; DECISIONS.md "Two maintainer answers", 2026-12-01). ConvertedStateUnderTheInstallLockTests holds an install lock of
//! its own name (`homelock.INSTALL_LOCK` patched, so the real installer's is never touched) and catches the cancel's
//! notice at `notifier.deliver`: car-core-stub sees neither - it reads the real lock's name, and its toast is refused and
//! counted by the toast guard. Here car-bin's command line runs in process with the install-lock question answered as
//! held (tests/twin_machine's knob: `windows.install_in_progress()`, what the patched name decided) and the cancel's
//! announcement recorded where car-bin hands it on:
//!
//! * `test_a_notifications_cancel_and_the_commands_under_the_lock_upgrade_nothing`: a notification's cancel and a pause
//!   work through the older (schema 3) store, a status is refused, exactly one notice - the cancel's, of its
//!   conversation - is announced, nothing is upgraded;
//! * `test_the_installers_own_setup_switches_through_the_older_store_and_its_watcher_upgrades`: `enable` under the lock
//!   switches through the older store and upgrades nothing; openers that do not ask for the hold, and the watcher's own
//!   open, upgrade it (one backup), and the switch made through the older store holds.

mod twin_machine;

use std::path::Path;
use std::sync::Arc;

use car_machine::json::{Map, Str, Value};
use car_store::open::{OpenState, Opened, Windows};
use twin_machine::{Knobs, Recording, cli, fresh, guards, machine};

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `PRAGMA user_version`, read from the database header (offset 60, big-endian; the store keeps no journal beside it).
fn schema(state: &Path) -> u32 {
    let bytes = std::fs::read(state.join("state.sqlite")).unwrap();
    u32::from_be_bytes(bytes[60..64].try_into().unwrap())
}

/// Every upgrade leaves its own copy of the older state.
fn upgraded(state: &Path) -> Vec<String> {
    std::fs::read_dir(state)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("state.v3-backup-"))
        .collect()
}

fn key() -> String {
    "a".repeat(64)
}

/// A schema-3 state of a scratch home with one waiting record, made as `-Pick` makes it: `downgrade-state --to 3`.
fn converted(place: &Path, name: &str) -> std::path::PathBuf {
    let home = fresh(place, name);
    let host = Knobs::new();
    let asked = machine(host.clone(), Recording::new(), car_watcher::api::null, &[]);
    let (code, out, _) = cli(&asked, &["--quiet", "--home", &text(&home), "disable"]);
    assert_eq!(code, 0, "{out}");
    let mut row = Map::new();
    let mut put = |name: &str, value: Value| {
        row.insert(Str::new(name), value);
    };
    put("thread_id", Value::from(THREAD));
    put(
        "turn_id",
        Value::from("0a1b2c3d-0002-7000-8000-000000000002"),
    );
    put("completed_at", Value::Float(1_788_628_349.0));
    put("started_at", Value::Float(1_788_627_820.0));
    put("ordinal", Value::from(1));
    put("interruption_id", Value::from(key()));
    put("reset_at", Value::Float(1_788_645_827.0));
    put("limit_type", Value::from("codex:primary_hint"));
    put("uncertain", Value::Bool(true));
    {
        let store = car_store::Store::open(&home.join("config"), host.links()).expect("the state");
        assert!(
            store
                .register(
                    &row,
                    1_788_628_400.0,
                    &car_store::records::Register::default()
                )
                .unwrap()
        );
    }
    let (code, out, _) = cli(
        &asked,
        &[
            "--quiet",
            "--home",
            &text(&home),
            "downgrade-state",
            "--to",
            "3",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(schema(&home.join("config")), 3);
    home
}

#[test]
fn a_notifications_cancel_and_the_commands_under_the_lock_upgrade_nothing() {
    let _one = twin_machine::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let place = guards("downgrade");
    let home = converted(&place, "cancel");
    let state = home.join("config");
    let host = Knobs::new();
    *host.install_in_progress.lock().unwrap() = Some(Some(true));
    *host.watcher_running.lock().unwrap() = Some(Some(false));
    let outside = Recording::new();
    let asked = machine(host, outside.clone(), car_watcher::api::null, &[]);
    let toasts = twin_machine::toasts_refused(&place);
    let words = |more: &[&str]| {
        let home = text(&home);
        let mut all = vec!["--home", home.as_str(), "--quiet"];
        all.extend_from_slice(more);
        cli(&asked, &all)
    };
    let cancel = car_surface::notice_uris::cancel_uri(&Value::from(key()));
    let (cancelled, out, _) = words(&["activate", &cancel]);
    let (status, _, _) = words(&["status"]);
    let (paused, _, _) = words(&["disable"]);
    assert_eq!(
        outside.called("announce_cancelled"),
        vec![format!("announce_cancelled\t{THREAD}")],
        "exactly one notice, the cancel's: {out}"
    );
    assert_eq!(
        twin_machine::toasts_refused(&place),
        toasts + 1,
        "the notice went to Windows once"
    );
    assert_eq!(
        (cancelled, paused),
        (0, 0),
        "both work through the older watcher's store"
    );
    assert_ne!(status, 0, "a status is refused, as under an older watcher");
    assert_eq!(
        (schema(&state), upgraded(&state)),
        (3, Vec::<String>::new())
    );

    // The notice that announcement is: the cancel's, keyed by its conversation.
    let environ = |name: &str| std::env::var(name).ok();
    let windows = Vec::new;
    let clock = car_platform::localclock::Crt;
    let speech =
        car_surface::speech::Speech::new(car_words::l10n::current(&environ, &windows), &clock);
    let notice = car_surface::notifier::build_cancelled(
        &speech,
        &Value::from(THREAD),
        &Value::Array(Vec::new()),
    )
    .unwrap();
    assert_eq!(
        (notice.kind.as_str(), &notice.key),
        ("cancelled", &Value::from(THREAD))
    );
    twin_machine::nothing_else_reached(&place);
}

#[test]
fn the_installers_own_setup_switches_through_the_older_store_and_its_watcher_upgrades() {
    let _one = twin_machine::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let place = guards("downgrade");
    let home = converted(&place, "setup");
    let state = home.join("config");
    let host = Knobs::new();
    *host.install_in_progress.lock().unwrap() = Some(Some(true));
    let asked = machine(host.clone(), Recording::new(), car_watcher::api::null, &[]);
    let (enabled, out, _) = cli(&asked, &["--home", &text(&home), "--quiet", "enable"]);
    assert_eq!(enabled, 0, "{out}");
    assert_eq!(
        (schema(&state), upgraded(&state)),
        (3, Vec::<String>::new())
    );

    // An opener that does not ask for the hold upgrades under the lock, whichever legacy rule it reads by.
    for legacy in ["always", "never"] {
        let copy = place.join(format!("setup-{legacy}"));
        let _ = std::fs::remove_dir_all(&copy);
        std::fs::create_dir_all(&copy).unwrap();
        for entry in std::fs::read_dir(&state).unwrap().flatten() {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
        let opened = car_store::open::open_state(
            &copy,
            &*host,
            &OpenState {
                legacy,
                hold_while_installing: false,
                ..Default::default()
            },
        )
        .expect("it opens");
        assert!(matches!(opened, Opened::Store(_)), "{legacy}");
        drop(opened);
        assert_eq!(schema(&copy), car_store::SCHEMA_VERSION as u32, "{legacy}");
    }

    // The watcher's own open (car-watcher App::open_store: migrate, check) upgrades it under its mutex, once.
    let mut options = car_store::Options::new(Arc::new(car_control::host::Probe));
    options.migrate = true;
    options.check = true;
    let store = car_store::Store::open_with(&state, options).expect("the watcher's open");
    let settings = store.settings().unwrap();
    assert_eq!(
        settings.get("enabled"),
        Some(&Value::Bool(true)),
        "the switch made through the older store holds"
    );
    drop(store);
    assert_eq!(schema(&state), car_store::SCHEMA_VERSION as u32);
    assert_eq!(upgraded(&state).len(), 1);
    twin_machine::nothing_else_reached(&place);
}
