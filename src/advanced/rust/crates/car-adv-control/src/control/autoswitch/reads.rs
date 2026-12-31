//! Read usage: every saved account but the one in use, read one after another on a scratch home.

use super::*;
use crate::codex::swap;

/// `read(runtime, ...)`: advanced-accounts-read, Read usage.
pub fn read(runtime: &dyn Context, now: Option<f64>) -> Result<Value> {
    if !kept_standing(runtime)? {
        return Ok(refusal(Refusal::NotOn));
    }
    let store = saved(runtime.paths());
    let home = home_of(runtime);
    let now = now
        .unwrap_or_else(crate::state::session::wall_clock)
        .trunc() as i64;
    {
        let mut held = hold();
        if held
            .reading
            .get(&home)
            .is_some_and(|reading| reading.state.as_deref() == Some(READING))
        {
            return Ok(object(vec![
                ("done", Value::Bool(true)),
                ("refusal", Value::Null),
                ("started", Value::Bool(false)),
                ("read_state", text(READING)),
            ]));
        }
        let last = store.read_now_at().map_err(profile_error)?;
        if let Value::Int(at) = &last
            && let Some(at) = at.as_i64()
            && 0 <= now - at
            && now - at < READ_EVERY
        {
            return Ok(object(vec![
                ("done", Value::Bool(true)),
                ("refusal", Value::Null),
                ("started", Value::Bool(false)),
                ("read_next_at", int(at + READ_EVERY)),
            ]));
        }
        match store.note_read_now(now as f64) {
            Ok(()) => {}
            Err(error) if error.class == "OSError" => {
                return Ok(refusal(Refusal::StateUnavailable));
            }
            Err(error) => return Err(profile_error(error)),
        }
        held.reading.insert(
            home.clone(),
            Reading {
                state: Some(READING.to_owned()),
                ..Reading::default()
            },
        );
    }
    let paths = runtime.paths().clone();
    let world = crate::surfaces::world();
    let reading_home = home.clone();
    #[cfg(feature = "proxy-test")]
    let handed = READ_ALL_OF.get().and_then(|hook| hook(&paths));
    #[cfg(not(feature = "proxy-test"))]
    let handed = None;
    let job = Box::new(move || {
        let ended = match handed {
            Some(ended) => ended,
            None => {
                let store = saved(&paths);
                let read_real = || (world.account_read)(&paths);
                let run = |store: &Profiles, profile_id: &str, now: i64| {
                    (world.accounts_read_one)(&paths, store, profile_id, now)
                };
                let ended = car_machine::caught::catch(|| {
                    read_all(
                        &store,
                        &reading_home,
                        &run,
                        &read_real,
                        &crate::state::session::wall_clock,
                    )
                });
                Some(
                    ended
                        .ok()
                        .and_then(std::result::Result::ok)
                        .unwrap_or(UNKNOWN)
                        .to_owned(),
                )
            }
        };
        if let Some(reading) = hold().reading.get_mut(&reading_home) {
            reading.state = ended;
        }
    });
    // `try: start(target) except Exception:` - a start that panicked did not start.
    if !car_machine::caught::catch(|| (crate::surfaces::world().spawn)(job)).unwrap_or(false) {
        if let Some(reading) = hold().reading.get_mut(&home) {
            reading.state = Some(UNKNOWN.to_owned());
        }
        return Ok(refusal(Refusal::StateUnavailable));
    }
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("started", Value::Bool(true)),
        ("read_state", text(READING)),
        ("read_next_at", int(now + READ_EVERY)),
    ]))
}

/// A saved account's usage read on a scratch home (`swap.read_profile`'s shape): its found, `present` None where it
/// could not be read.
pub type ReadOne<'a> = dyn Fn(&Profiles, &str, i64) -> std::result::Result<Map, Fault> + 'a;

/// One saved account's turn under the lock.
enum Step {
    Held,
    Found(bool),
    Raised(Fault),
}

/// `read_all(paths, store, home, run=, read_real=, clock=)`: Read usage's thread - READ, HELD or UNKNOWN; an `Err` is a
/// raise (the caller's UNKNOWN).
///
/// Who is signed in and when it was last switched are one observation ([`swap::who`]): an account a switch has just put in
/// is never opened a second time on a scratch home.
pub fn read_all(
    store: &Profiles,
    home: &Path,
    run: &ReadOne<'_>,
    read_real: &dyn Fn() -> Value,
    clock: &dyn Fn() -> f64,
) -> std::result::Result<&'static str, Fault> {
    // `try: current = identity(read_real()) except Exception: current = None`.
    let asked = || car_machine::caught::catch(read_real).unwrap_or(Value::Null);
    let swap::Current { found, switched } = match swap::who(store, &asked) {
        Ok(Some(current)) => current,
        Ok(None) => return Ok(HELD),
        Err(fault) if fault.is(authfile::Kind::Locked) => return Ok(HELD),
        Err(fault) => return Err(fault),
    };
    let current = crate::codex::account::identity(&found).ok().flatten();
    let profile = |error: profiles::ProfileError| Fault::new(error.class, &error.message);
    if !swap::known(&found).unwrap_or(false) {
        return Ok(UNKNOWN);
    }
    let mut in_use = None;
    let mut targets = Vec::new();
    for profile_id in store.ids() {
        let found = match store.get(&text(&profile_id)) {
            Ok(found) => found,
            Err(error) if !matches!(error.class, "RecursionError" | "TypeError") => continue,
            Err(error) => return Err(profile(error)),
        };
        let email = match found.get("email") {
            Some(Value::Str(email)) if !email.is_empty() => swap::lowered(email),
            Some(other) if pyval::truthy(other) => {
                return Err(Fault::new(
                    "AttributeError",
                    "object has no attribute 'lower'",
                ));
            }
            _ => text(""),
        };
        if current
            .as_ref()
            .is_some_and(|current| pyval::eq(&email, current))
        {
            in_use = Some(text(&profile_id));
        } else if store.state(&found, None) != NEEDS_SIGN_IN {
            targets.push(profile_id);
        }
    }
    // Noted while no switch was made since; a note that cannot be written stops no read.
    let noted = store.locked(KEEP_SECONDS, || {
        let unmoved = swap::unmoved(store, &switched)?;
        if unmoved {
            let seen = Value::from(clock().trunc() as i64);
            let _ = swap::in_use(store, in_use.as_ref(), &seen);
        }
        Ok(unmoved)
    });
    if matches!(noted, Ok(false)) {
        return Ok(HELD);
    }
    if current.is_none() {
        return Ok(UNKNOWN);
    }
    if let Some(reading) = hold().reading.get_mut(home) {
        reading.of = Some(targets.len() as i64);
    }
    for (done, profile_id) in targets.iter().enumerate() {
        let mut broke = true;
        let outcome = store.locked(KEEP_SECONDS, || {
            if !swap::unmoved(store, &switched)? {
                return Ok(Step::Held);
            }
            Ok(match run(store, profile_id, clock().trunc() as i64) {
                Ok(found) => Step::Found(matches!(found.get("present"), None | Some(Value::Null))),
                Err(raised) => Step::Raised(raised),
            })
        });
        match outcome {
            Ok(Step::Held) => return Ok(HELD),
            Ok(Step::Found(unread)) => broke = unread,
            Ok(Step::Raised(raised)) => return Err(raised),
            Err(error) if error.class == "Locked" => {}
            Err(error) => return Err(profile(error)),
        }
        if let Some(reading) = hold().reading.get_mut(home) {
            reading.done = done as i64 + 1;
            if broke {
                reading.failed.push(profile_id.clone());
            }
        }
    }
    Ok(READ)
}
