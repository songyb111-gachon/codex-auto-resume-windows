//! What a switch left: whether a sign-in is still in place, the account before put back, and the settling of a switch
//! nobody saw finish.

use super::*;

/// `_is_in_place(codex_home, data)`: whether the sign-in file at `codex_home` is, byte for byte, the copy (or a file of
/// that digest). An error where the file cannot be looked at now: what is in place is not known.
pub fn is_in_place(codex_home: &Path, data: &Copy) -> Result<bool, Fault> {
    let Some(found) = authfile::present(codex_home)? else {
        return Ok(false);
    };
    Ok(match data {
        Copy::Bytes(data) => found == *data,
        Copy::Digest(digest) => pyval::eq(&text(&profiles::digest(&found)), digest),
        Copy::Other(_) => false,
    })
}

/// `_put_back(codex_home, put_in, previous, restart)`: the previous sign-in file back in place of `put_in` (only over
/// it), through `restart` or directly where Codex does not run. Whether the file in place is the previous one now.
pub fn put_back(
    world: &World,
    codex_home: &Path,
    put_in: &Copy,
    previous: &[u8],
    restart: Option<&mut Restart>,
) -> Result<bool, Fault> {
    let back = || -> Result<(), Fault> {
        if is_in_place(codex_home, put_in)? {
            authfile::replace(codex_home, previous, world.tokens)?;
        }
        Ok(())
    };
    let outcome = match restart {
        Some(restart) => {
            let mut hand = back;
            restart(&mut hand)?
        }
        None => {
            if (world.app_running)() != Some(false) {
                None
            } else {
                Some((text(restarts::NOT_RUNNING), Value::Null))
            }
        }
    };
    if let Some((outcome, _)) = &outcome
        && word(outcome, restarts::NOT_RUNNING)
    {
        match back() {
            Ok(()) => {}
            Err(fault) if fault.is_os() => {}
            Err(fault) => return Err(fault),
        }
    }
    // A file that cannot be looked at is not known to be back.
    match is_in_place(codex_home, &Copy::Bytes(previous.to_vec())) {
        Err(fault) if fault.is_os() => Ok(false),
        found => found,
    }
}

/// `_previous(store, intent)`: the copy a put-back puts in - the intent's own, else the previous profile's.
pub fn previous_of(store: &Profiles, intent: &Value) -> Result<Vec<u8>, Fault> {
    if let Some(Value::Str(kept)) = get(intent, "previous") {
        let unopened = || Fault::of(Kind::Profile, "the intent's copy cannot be opened");
        let opened = kept
            .as_str()
            .and_then(profiles::base64_decode)
            .ok_or_else(unopened)?;
        return match authfile::check(&opened) {
            Ok(data) => Ok(data),
            Err(fault) if fault.is_os() => Err(unopened()),
            Err(fault) => Err(fault),
        };
    }
    let from = get(intent, "from")
        .cloned()
        .ok_or_else(|| Fault::of(FaultKind::MissingField, "from"))?;
    Ok(auth_of(&store.get(&from)?))
}

/// `recover(paths, store, codex_home, read_real=, restart=)`: a switch the watcher did not see finish, settled once,
/// holding the saved accounts - LOCKED where another process's switch is under way; None where none was.
pub fn recover(
    world: &World,
    store: &Profiles,
    codex_home: &Path,
    read_real: &dyn Fn() -> Value,
    restart: Option<&mut Restart>,
) -> Result<Option<&'static str>, Fault> {
    if matches!(store.intent()?, Value::Null) {
        return Ok(None);
    }
    match locked(store, 0.0, || {
        recover_held(world, store, codex_home, read_real, restart)
    }) {
        Err(fault) if fault.is(Kind::Locked) => Ok(Some(LOCKED)),
        other => other,
    }
}

fn recover_held(
    world: &World,
    store: &Profiles,
    codex_home: &Path,
    read_real: &dyn Fn() -> Value,
    restart: Option<&mut Restart>,
) -> Result<Option<&'static str>, Fault> {
    let intent = store.intent()?;
    if matches!(intent, Value::Null) {
        return Ok(None);
    }
    let mut kept = false;
    let outcome = (|| -> Result<&'static str, Fault> {
        let to = get(&intent, "to").cloned().unwrap_or(Value::Null);
        let target = if matches!(to, Value::Str(_)) {
            match store.get(&to) {
                Ok(target) => Some(target),
                Err(error) => {
                    let fault = Fault::from(error);
                    if !fault.is_profile() {
                        return Err(fault);
                    }
                    None // deleted since: the intent's own record serves
                }
            }
        } else {
            None
        };
        let to_email = match &target {
            Some(target) => field(target, "email"),
            None => get(&intent, "to_email").cloned().unwrap_or(Value::Null),
        };
        // What the switch itself put in, whatever the account was saved with since; and the account's own copy: a switch
        // of v0.6.30's that ended before it was read kept no other, and Codex may have written the file anew.
        let own = Copy::kept(get(&intent, "put_in").unwrap_or(&Value::Null));
        let saved = target
            .as_ref()
            .map(|target| Copy::auth(&field(target, "auth")));
        let copies: Vec<Copy> = own.into_iter().chain(saved).collect();
        let step = get(&intent, "step").cloned().unwrap_or(Value::Null);
        let from = get(&intent, "from").cloned().unwrap_or(Value::Null);
        let found = read_real();
        let now = account::identity(&found)?;
        if let (Value::Str(email), Some(now)) = (&to_email, &now) {
            let lowered = Str::from_code_points(car_policy::classify::text::lower(email))
                .map_or(Value::Null, Value::Str);
            if pyval::eq(now, &lowered) {
                let stamp = Value::from(clock(store).trunc() as i64);
                if target.is_some() {
                    store.update(
                        &to,
                        &pairs(vec![("used_at", stamp.clone()), ("seen_at", stamp.clone())]),
                    )?;
                }
                let _ = in_use(store, target.is_some().then_some(&to), &stamp);
                store.mark_switched(email.as_str().unwrap_or_default())?;
                return Ok(SWITCHED);
            }
        }
        if !word(&step, BACK)
            && !known(&found)?
            && !copies.is_empty()
            && matches!(from, Value::Str(_))
        {
            kept = true; // R1: no answer, nothing undone - read again next look
            return Ok(UNVERIFIED);
        }
        if !matches!(from, Value::Str(_)) {
            return Ok(LEFT);
        }
        let mut in_place = None;
        for copy in copies {
            match is_in_place(codex_home, &copy) {
                Ok(true) => {
                    in_place = Some(copy);
                    break;
                }
                Ok(false) => {}
                Err(fault) if fault.is_os() => {
                    kept = true; // what is in place is not known: looked at again next look
                    return Ok(if word(&step, BACK) {
                        NOT_PUT_BACK
                    } else {
                        UNVERIFIED
                    });
                }
                Err(fault) => return Err(fault),
            }
        }
        let Some(put_in) = in_place else {
            return Ok(LEFT);
        };
        if word(&step, VERIFY) && target.is_some() {
            let stamp = Value::from(clock(store).trunc() as i64);
            let _ = store.update(&to, &pairs(vec![("failed_at", stamp)])); // unwritten, the put-back still goes on
        }
        let previous = previous_of(store, &intent)?;
        let tries = match get(&intent, "tries") {
            Some(Value::Int(_)) => get(&intent, "tries").cloned().unwrap_or(Value::from(0)),
            Some(Value::Bool(on)) => Value::from(i64::from(*on)),
            _ => Value::from(0),
        };
        let mut made = 0i64;
        let put = match restart {
            Some(restart) if pyval::less(&tries, &Value::from(BACK_TRIES)).unwrap_or(false) => {
                let mut counted = |between: &mut dyn FnMut() -> Result<(), Fault>| {
                    let found = restart(between)?;
                    if found.is_some() {
                        made += 1;
                    }
                    Ok(found)
                };
                put_back(
                    world,
                    codex_home,
                    &put_in,
                    &previous,
                    Some(&mut counted as &mut Restart),
                )?
            }
            _ => put_back(world, codex_home, &put_in, &previous, None)?,
        };
        if put {
            return Ok(NOT_SIGNED_IN);
        }
        let tries = if made == 0 {
            tries
        } else {
            tries_plus(&tries, made).unwrap_or(tries)
        };
        store.begin(
            &from,
            &to,
            &text(BACK),
            &tries,
            &put_in.value(),
            &bytes_value(&previous),
            &to_email,
        )?;
        kept = true;
        Ok(NOT_PUT_BACK)
    })();
    if !kept && outcome.is_ok() {
        store.end();
    }
    match outcome {
        Ok(word) => Ok(Some(word)),
        Err(fault) if fault.is_os() => Ok(Some(FAILED)),
        Err(fault) => Err(fault),
    }
}

fn tries_plus(tries: &Value, made: i64) -> Option<Value> {
    match tries {
        Value::Int(number) => number
            .as_i64()
            .and_then(|tries| tries.checked_add(made))
            .map(Value::from),
        _ => None,
    }
}

/// Before a saved account is written over or taken away: the unfinished switch that leans on it given its own copies. Only
/// one that v0.6.30 began is without them; what its accounts no longer hold stays as it is.
pub fn carry(store: &Profiles) -> profiles::Result<()> {
    let intent = store.intent()?;
    let kept = |key: &str| get(&intent, key).cloned().unwrap_or(Value::Null);
    let (from, to) = (kept("from"), kept("to"));
    if !matches!((&from, &to), (Value::Str(_), Value::Str(_))) {
        return Ok(());
    }
    let had = [kept("put_in"), kept("previous"), kept("to_email")];
    let lacks = |value: &Value| matches!(value, Value::Null);
    if !had.iter().any(lacks) {
        return Ok(());
    }
    let of = |id: &Value, key: &str| match store.get(id) {
        Ok(found) => field(&found, key),
        Err(_) => Value::Null,
    };
    let or = |value: &Value, id: &Value, key: &str| {
        if lacks(value) {
            of(id, key)
        } else {
            value.clone()
        }
    };
    let has = [
        or(&had[0], &to, "auth"),
        or(&had[1], &from, "auth"),
        or(&had[2], &to, "email"),
    ];
    if has.iter().filter(|value| lacks(value)).count()
        == had.iter().filter(|value| lacks(value)).count()
    {
        return Ok(());
    }
    let tries = match kept("tries") {
        Value::Null => Value::from(0),
        tries => tries,
    };
    store.begin(&from, &to, &kept("step"), &tries, &has[0], &has[1], &has[2])
}

/// `unwind(store, codex_home)`: before Delete all - whether nothing a switch left waits on the saved accounts any more.
pub fn unwind(world: &World, store: &Profiles, codex_home: Option<&Path>) -> Result<bool, Fault> {
    let intent = store.intent()?;
    let Some(codex_home) = codex_home else {
        return Ok(true);
    };
    if matches!(intent, Value::Null) || truthy(get(&intent, "damaged")) {
        return Ok(true);
    }
    let found = (|| -> Result<Option<(Copy, Vec<u8>)>, Fault> {
        let mut put_in = Copy::kept(get(&intent, "put_in").unwrap_or(&Value::Null));
        if put_in.is_none()
            && let Some(to @ Value::Str(_)) = get(&intent, "to")
        {
            put_in = Some(Copy::auth(&field(&store.get(to)?, "auth")));
        }
        let Some(put_in) = put_in else {
            return Ok(None);
        };
        Ok(Some((put_in, previous_of(store, &intent)?)))
    })();
    let (put_in, previous) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(true),
        Err(fault)
            if fault.is_profile()
                || fault.is(FaultKind::MissingField)
                || fault.is(FaultKind::WrongKind) =>
        {
            return Ok(true); // nothing kept to put back: deleting loses nothing more
        }
        Err(fault) => return Err(fault),
    };
    match is_in_place(codex_home, &put_in) {
        Ok(true) => {}
        Ok(false) => return Ok(true),
        Err(fault) if fault.is_os() => return Ok(false), // it may be there still
        Err(fault) => return Err(fault),
    }
    if put_back(world, codex_home, &put_in, &previous, None)? {
        store.end();
        return Ok(true);
    }
    Ok(false)
}
