//! The edition's plug's own work, claimed and guarded as core's is (`store/plugclaims.py`, v0.6.14).
//!
//! What a plug answers and core carries out of its own is held to the same write lock as core's claims and launches:
//! P8's errand makes its one irrevocable write - a request to Codex - inside [`Store::errand_guard`], which a Pause,
//! Observe only or quiet hours that committed first refuse. The standard edition's plug answers none of it, so none of
//! this runs there.
//!
//! A record of the plug's own (P2, engine/plugrecords.rs) is claimed in [`Store::reserve_record`], which reads consent
//! and quiet hours again and asks the plug's ledger (P11, [`crate::ledger`]), and launched inside
//! [`Store::record_guard`], which reads consent again and asks the ledger once more.

use car_machine::domain::record::Record;
use car_machine::json::Str;
use car_machine::json::{Map, Value};
use car_machine::lax::FaultKind;
use car_policy::plug::{Guarded, Point};

use crate::claims::others_in_flight;
use crate::errors::{Error, Result};
use crate::ledger::ledger_holds;
use crate::machine::policy::gates::HELD;
use crate::policy::thread_enabled;
use crate::session::{Store, read_settings};
use crate::validate::{now as check_now, uuid};
use car_policy::classify::gates::{OBSERVE_ONLY, QUIET_HOURS};

/// (claimed, refusing gate, reason), as `reserve_detailed` answers.
pub type Claimed = (bool, Option<String>, Option<String>);

fn refused(gate: &str, reason: &str) -> Claimed {
    (false, Some(gate.to_owned()), Some(reason.to_owned()))
}

/// `record[name]`: KeyError where the record has none.
fn field<'a>(record: &'a Map, name: &str) -> Result<&'a Value> {
    record
        .get(name)
        .ok_or_else(|| Error::typed(FaultKind::MissingField, format!("'{name}'")))
}

/// `dict(record, phase=phase)`.
fn phased(record: &Map, phase: &str) -> Record {
    let mut told = record.clone();
    told.insert(Str::lit("phase"), Value::from(phase));
    Record::from_row(told)
}

/// Consent belongs to this claim. Another connection can turn observation on and off
/// without moving either the arming time or the conversation event. A changed core
/// snapshot therefore requires a new claim, never a failure of the plug.
#[derive(PartialEq)]
pub(crate) struct Under {
    key: Value,
    armed: f64,
    thread: i64,
    version: i64,
    observed: bool,
}

impl Under {
    // SQLite's data_version only changes for commits by other connections.
    pub(crate) fn observe(&mut self) {
        self.observed = true;
    }
}

fn under(connection: &rusqlite::Connection, key: &Value) -> Result<Box<Under>> {
    let (armed, thread) = connection.query_row(
        "SELECT armed_at, (SELECT coalesce(max(event_id), 0) FROM events WHERE code='thread_enabled') FROM settings
         WHERE singleton=1",
        [],
        |row| row.try_into(),
    )?;
    let (version,): (i64,) =
        connection.query_row("PRAGMA main.data_version", [], |row| row.try_into())?;
    Ok(Box::new(Under {
        key: key.clone(),
        armed,
        thread,
        version,
        observed: false,
    }))
}

impl Store {
    /// `with store.errand_guard(held=held) as permitted:` - `body` runs inside one write transaction with `permitted`:
    /// recovery on and not only observed, read under the lock, and nothing `held` says (asked only where the store
    /// permits). A `held` that raises ends the guard with its exception, as the reference's context manager does.
    ///
    /// Issue #72 (an intended difference from v0.6.26): the transaction reserves core's file alone
    /// ([`Store::transaction_alone`]) - not the plug's advanced.sqlite its ledger attached to this connection in an
    /// earlier claim - so an errand that writes its own state inside the guard (window_anchor's start stamp, the reset
    /// message's launch) never waits on a lock its own thread holds. The permission is read under core's write lock as
    /// before, and a Pause that commits first still refuses it.
    pub fn errand_guard<T>(
        &self,
        held: Option<&mut dyn FnMut() -> std::result::Result<bool, &'static str>>,
        body: impl FnOnce(bool) -> T,
    ) -> Result<T> {
        self.transaction_alone(|connection| {
            let settings = read_settings(connection)?;
            let on = |name: &str| matches!(settings.get(name), Some(Value::Bool(true)));
            let mut permitted = on("enabled") && !on("observe_only");
            if permitted && let Some(held) = held {
                permitted = !held().map_err(|class| Error::reported(class, ""))?;
            }
            Ok(body(permitted))
        })
    }

    /// `reserve_record(record, now, ledger=ledger, quiet_until=quiet_until)`: claim the right to send a record of the
    /// plug's own - consent read again (recovery on, not only observed, the conversation on), quiet hours, nothing of
    /// core's queued in the conversation, then the plug's ledger with `phase` "claim" and RECORDS carried. Anything
    /// but DEFER, or a ledger that raised, holds it; NULL's plug claims none.
    pub fn reserve_record(
        &self,
        record: &Map,
        now: f64,
        ledger: &Guarded,
        quiet_until: Option<f64>,
    ) -> Result<Claimed> {
        check_now(now)?;
        if ledger.is_null() {
            return Ok(refused("submission_safe", HELD));
        }
        let thread = field(record, "thread_id")?;
        uuid(thread, "thread_id")?;
        let thread = match thread {
            Value::Str(thread) => thread.as_str().unwrap_or_default().to_owned(),
            _ => return Err(Error::store("Invalid thread_id")),
        };
        self.transaction(|connection| {
            let settings = read_settings(connection)?;
            let on = |name: &str| crate::value::truthy(crate::value::get(&settings, name));
            if !on("enabled") {
                return Ok(refused("consent", "paused"));
            }
            if on("observe_only") {
                return Ok(refused("consent", OBSERVE_ONLY));
            }
            if !thread_enabled(connection, &thread)? {
                return Ok(refused("consent", "thread_disabled"));
            }
            if quiet_until.is_some() {
                return Ok(refused("schedule", QUIET_HOURS));
            }
            let exclude = match field(record, "record_id")? {
                Value::Str(id) => id.as_str().unwrap_or_default().to_owned(),
                _ => String::new(),
            };
            if others_in_flight(connection, &Value::from(thread.as_str()), &exclude)? != 0 {
                return Ok(refused("submission_safe", "other_recovery_in_flight"));
            }
            if ledger_holds(
                connection,
                ledger,
                self.links.as_ref(),
                phased(record, "claim").as_ref(),
                now,
                &[Point::Records],
            )? {
                return Ok(refused("submission_safe", HELD));
            }
            self.claimed_under
                .replace(Some(under(connection, field(record, "record_id")?)?));
            Ok((true, None, None))
        })
    }

    /// `with store.record_guard(record, ledger, now) as permitted:` - the launch guard of a record of the plug's own:
    /// consent read under the write lock, the one it was claimed under and not a later one, and the ledger asked in
    /// the same transaction with `phase` "launch".
    pub fn record_guard<T>(
        &self,
        record: &Map,
        ledger: &Guarded,
        now: f64,
        body: impl FnOnce(bool) -> T,
    ) -> Result<T> {
        let consent = |connection: &rusqlite::Connection, phase: &str| {
            let settings = read_settings(connection)?;
            let on = |name: &str| crate::value::truthy(crate::value::get(&settings, name));
            let mut permitted = !ledger.is_null() && on("enabled") && !on("observe_only");
            if permitted {
                permitted = match field(record, "thread_id")? {
                    Value::Str(thread) => {
                        thread_enabled(connection, thread.as_str().unwrap_or_default())?
                    }
                    _ => true, // no row is found for an id that is not text
                };
            }
            if permitted {
                // The consent of the claim, or of the first check where this store did not make it, unmoved since.
                let now = under(connection, field(record, "record_id")?)?;
                let mut kept = self.claimed_under.borrow_mut();
                let seen = kept.take().filter(|seen| seen.key == now.key);
                permitted = seen.as_ref().is_none_or(|seen| *seen == now);
                *kept = Some(seen.unwrap_or(now));
            }
            if permitted {
                permitted = !ledger_holds(
                    connection,
                    ledger,
                    self.links.as_ref(),
                    phased(record, phase).as_ref(),
                    now,
                    &[Point::Records],
                )?;
            }
            Ok(permitted)
        };
        // A backend may start the process inside body. Its launch stamp must
        // survive even if that transaction rolls back. Commit the stamp first,
        // then recheck consent and the exact stamp under the final write lock.
        // Opening a channel only checks consent and cannot submit the words.
        let opening = crate::value::get(record, "opening") == &true.into();
        if !opening && self.launch_guard(|db| consent(db, "launch"), |answer| answer)? != Some(true)
        {
            return Ok(body(false));
        }
        #[cfg(test)]
        if !opening {
            consent::observe::after_launch();
        }
        let phase = if opening { "launch" } else { "confirm" };
        self.launch_guard(|db| consent(db, phase), |answer| body(answer == Some(true)))
    }
}

#[cfg(test)]
mod fix72 {
    //! Issue #72: core's errand guard reserves core's file alone, whatever a plug's ledger attached.
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use crate::session::{Links, Store};

    struct NoLinks;

    impl Links for NoLinks {
        fn is_symlink(&self, _path: &std::path::Path) -> bool {
            false
        }
    }

    #[test]
    fn the_errand_guard_reserves_cores_file_alone() {
        let folder =
            std::env::temp_dir().join(format!("car-v0627-fix72-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let store = Store::open(&folder, Arc::new(NoLinks)).expect("a store");
        store
            .set_enabled(true, 1_800_000_000.0)
            .expect("recovery on");
        let thread = "0a1b2c3d-0006-7000-8000-000000000042";
        store
            .set_thread_enabled(thread, false, "gui", Some(1_800_000_001.0))
            .unwrap();
        let file = folder.join("plugged.sqlite");
        let own = rusqlite::Connection::open(&file).expect("the plug's own connection");
        own.busy_timeout(Duration::from_millis(1500))
            .expect("a short busy time");
        own.execute_batch("CREATE TABLE t (x INTEGER)")
            .expect("the plug's table");
        let attach = format!(
            "ATTACH DATABASE '{}' AS plugged",
            file.to_string_lossy().replace('\'', "''")
        );
        // A claim's ledger attached the plug's file to core's connection (P11), and left it there.
        store.connection().execute_batch(&attach).expect("attached");
        let started = Instant::now();
        let written = store
            .errand_guard(None, |permitted| {
                assert!(permitted, "recovery is on");
                assert!(!store.thread_enabled(thread).unwrap());
                assert!(!store.connection().is_autocommit());
                own.execute_batch("INSERT INTO t VALUES (1)")
                    .map_err(|error| error.to_string())
            })
            .expect("the guard");
        assert_eq!(
            written,
            Ok(()),
            "the plug's own write inside the errand guard"
        );
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        // Attached again, as the next claim's ledger attaches it: core's other transactions reserve it as before.
        store
            .connection()
            .execute_batch(&attach)
            .expect("attached again");
        let refused = store
            .transaction(|_| Ok(own.execute_batch("INSERT INTO t VALUES (2)").is_err()))
            .expect("a transaction");
        assert!(refused, "only the errand guard lets the plug's file go");
        drop(own);
        drop(store);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[cfg(test)]
mod consent {
    //! A launch goes under the consent its claim was made with, not under one given again since.
    pub(super) mod observe;
    #[path = "../../../../../tests/scratch.rs"]
    mod scratch;
    use scratch::Scratch;
    use std::path::Path;
    use std::sync::Arc;

    use car_machine::json::Map;
    use car_policy::plug::{Answer, ClaimDecision, ClaimQuestion, Guarded, Hook, Plug};

    use crate::session::{Links, Store};

    const NOW: f64 = 1_800_000_000.0;
    const THREAD: &str = "0a1b2c3d-0006-7000-8000-000000000042";

    struct NoLinks;
    impl Links for NoLinks {
        fn is_symlink(&self, _: &Path) -> bool {
            false
        }
    }

    /// A ledger that allows everything.
    struct Allows;
    impl Plug for Allows {
        fn claim_question(&self, _: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
            Ok(Answer::Defer)
        }
    }

    fn scratch(name: &str) -> (Scratch, Store) {
        let folder = Scratch::new(name);
        let store = Store::open(&folder, Arc::new(NoLinks)).unwrap();
        store.set_enabled(true, NOW - 100.).unwrap();
        (folder, store)
    }

    fn row() -> Map {
        Map::from_iter([
            ("record_id".into(), "b".repeat(64).as_str().into()),
            ("thread_id".into(), THREAD.into()),
        ])
    }

    fn twice(folder: &Path, what: &str) {
        let window = Store::open(folder, Arc::new(NoLinks)).unwrap();
        for on in [false, true] {
            match what {
                "recovery" => window.set_enabled(on, NOW + 1.).unwrap(),
                "conversation" => window
                    .set_thread_enabled(THREAD, on, "gui", Some(NOW + 1.))
                    .unwrap(),
                _ => {}
            }
        }
    }

    #[test]
    fn a_switch_turned_off_and_on_again_does_not_let_the_claim_go() {
        for (what, goes) in [
            ("nothing", true),
            ("recovery", false),
            ("conversation", false),
        ] {
            let (folder, store) = scratch(what);
            let plug = Guarded::new(Box::new(Allows));
            let row = row();
            assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
            twice(&folder, what);
            let guard = || {
                store
                    .record_guard(&row, &plug, NOW + 2., |yes| yes)
                    .unwrap()
            };
            assert_eq!(guard(), goes, "{what}");
            // Claimed again, it goes under what holds now.
            assert!(store.reserve_record(&row, NOW + 3., &plug, None).unwrap().0);
            assert!(guard(), "{what}");
            drop(store);
            drop(folder);
        }
    }

    /// A channel asks once before it starts its session, and again before the words are handed over.
    #[test]
    fn a_switch_that_moved_while_a_channel_was_starting_stops_the_words() {
        for (what, goes) in [
            ("nothing", true),
            ("recovery", false),
            ("conversation", false),
        ] {
            // Claimed by this store, and launched by one that did not see the claim.
            for claimed in [true, false] {
                let (folder, store) = scratch(&format!("channel_{what}_{claimed}"));
                let plug = Guarded::new(Box::new(Allows));
                let mut row = row();
                if claimed {
                    assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
                }
                row.insert("opening".into(), true.into());
                assert!(store.record_guard(&row, &plug, NOW, |yes| yes).unwrap());
                twice(&folder, what);
                row.shift_remove("opening");
                let gone = store.record_guard(&row, &plug, NOW, |yes| yes).unwrap();
                assert_eq!(gone, goes, "{what} {claimed}");
                drop(store);
                drop(folder);
            }
        }
    }
}
