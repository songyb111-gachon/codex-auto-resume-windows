//! `codex/swap.py` (seat S7.2b): account_auto_switch's two acts on Codex - read a saved account's usage, and switch the
//! Codex app to it.
//!
//! [`read_profile`] reads one saved account on a scratch Codex home made from its sealed copy (`authfile::Scratch`):
//! one finite session of this capability's own asks account/read and account/rateLimits/read there - never on the real
//! home. A copy Codex refreshed there is sealed back into the profile; one Codex answers as signed out is marked as
//! needing a sign-in. What comes back is closed: present, whether it is the profile's own account, the plan word,
//! whether usage is available, the most used window and the latest reset of a full window - never an address. Every
//! read is kept in the profile for the card's meters, and the whole read holds the saved accounts' lock.
//!
//! [`switch`] puts a profile's account in: the switch written down (the intent); the Codex app closed as the account
//! switch's Restart closes it; with nothing of the app left to write it, the sign-in file in use sealed back into its
//! own profile and the target's copy put in its place in one rename - only while no other Codex engine may use this
//! home ([`other_engines`]) and only where the file is still the one read at the start (or the same account's); the app
//! started again and the account read afresh; a definite other answer puts the previous file back (NOT_SIGNED_IN, or
//! NOT_PUT_BACK where it could not yet), an answer that does not come is UNVERIFIED. [`recover`] settles what a switch
//! left at the next look; [`unwind`] before Delete all.
//!
//! Each hand is a seam ([`World`], the restart and the account read on the real home); a test fills them all.

use std::path::Path;

use car_codex::system::System;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval;

use super::account::{self, Opener, Runner};
use super::authfile::{self, Fault, Kind, Scratch};
use super::restart as restarts;
use crate::profiles::{self, Profiles, bytes_value, value_bytes};
use crate::state::seam::Tokens;

mod copy;
mod current;
mod recover;
mod save;
#[cfg(test)]
mod tests;

pub use copy::Copy;
pub use current::*;
pub use recover::*;
pub use save::*;

pub const CAPABILITY: &str = "account_auto_switch";
pub const ACCOUNT_READ: &str = "account/read";
pub const USAGE_READ: &str = "account/rateLimits/read";
pub const ROOM_BELOW: i64 = 95;
pub const SWITCHED: &str = "switched";
pub const NOT_SIGNED_IN: &str = "not_signed_in";
pub const NOT_USABLE: &str = "not_usable";
pub const NOT_CLOSED: &str = "not_closed";
pub const FAILED: &str = "failed";
pub const LEFT: &str = "left";
pub const NOT_PUT_BACK: &str = "not_put_back";
pub const CHANGED: &str = "changed_under";
pub const LOCKED: &str = "locked";
pub const HELD: &str = "held";
pub const NOT_STARTED: &str = "not_started";
pub const ENGINE_ALIVE: &str = "engine_alive";
pub const UNVERIFIED: &str = "unverified";
pub const OUTCOMES: [&str; 13] = [
    SWITCHED,
    NOT_SIGNED_IN,
    NOT_USABLE,
    NOT_CLOSED,
    FAILED,
    LEFT,
    NOT_PUT_BACK,
    CHANGED,
    LOCKED,
    NOT_STARTED,
    ENGINE_ALIVE,
    HELD,
    UNVERIFIED,
];
pub const SWAP: &str = "swap";
pub const BACK: &str = "back";
pub const VERIFY: &str = "verify";
pub const AFTER_TRIES: usize = 3;
pub const AFTER_PAUSE: f64 = 10.0;
pub const BACK_TRIES: i64 = 3;
pub const ENGINES_SETTLE: f64 = 15.0;
pub const ENGINES_LOOK: f64 = 0.5;
pub const DAY_MINUTES: i64 = 1440;

/// What the reference's module reads of the world and a test replaces: the random names, the private access list and
/// the pause of `authfile`, the process list (`_inventory`: None where it cannot be read), the app servers this process
/// holds (`pairing._OWN`'s pids), core's pairing rules, whether the app runs now (`pairing.app_running_now`), and the
/// clock and the sleep of the waits (`_clock`, `_sleep`).
pub struct World<'a> {
    pub tokens: &'a dyn Tokens,
    pub private: &'a dyn Fn(&Path) -> bool,
    pub pause: &'a dyn Fn(f64),
    pub inventory: &'a dyn Fn() -> Option<Vec<Value>>,
    pub own: &'a dyn Fn() -> Vec<Value>,
    pub system: &'a dyn System,
    pub app_running: &'a dyn Fn() -> Option<bool>,
    pub clock: &'a dyn Fn() -> f64,
    pub sleep: &'a dyn Fn(f64),
}

/// `restart(between)`: codex/restart.restart's shape, given what to do once the app is gone - (outcome, how), or None
/// where its hands said no right before the close. Whatever `between` raises, the restart swallows.
pub type Restart<'a> =
    dyn FnMut(&mut dyn FnMut() -> Result<(), Fault>) -> Result<Option<(Value, Value)>, Fault> + 'a;

fn text(value: &str) -> Value {
    Value::Str(Str::new(value))
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map.get(key),
        _ => None,
    }
}

fn field(map: &Map, key: &str) -> Value {
    map.get(key).cloned().unwrap_or(Value::Null)
}

fn is_true(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

fn is_false(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(false)))
}

fn truthy(value: Option<&Value>) -> bool {
    value.is_some_and(pyval::truthy)
}

fn word(value: &Value, wanted: &str) -> bool {
    pyval::is(value, wanted)
}

/// `with store.locked(seconds): body()` - a Locked (or anything the lock raised) as the reference's Locked; what the
/// body raised goes on as it was.
pub fn locked<T>(
    store: &Profiles,
    seconds: f64,
    body: impl FnOnce() -> Result<T, Fault>,
) -> Result<T, Fault> {
    let mut answer: Option<Result<T, Fault>> = None;
    store
        .locked(seconds, || {
            answer = Some(body());
            Ok(())
        })
        .map_err(Fault::from)?;
    answer.unwrap_or_else(|| Err(Fault::of(Kind::Locked, "the saved accounts are held")))
}

fn clock(store: &Profiles) -> f64 {
    (store.clock)()
}

/// `int(now or store._clock())`.
fn stamp_of(store: &Profiles, now: Option<f64>) -> Value {
    let at = match now {
        Some(at) if at != 0.0 => at,
        _ => clock(store),
    };
    Value::from(at.trunc() as i64)
}

fn auth_of(profile: &Map) -> Vec<u8> {
    value_bytes(&field(profile, "auth")).unwrap_or_default()
}

fn pairs(fields: Vec<(&str, Value)>) -> Vec<(String, Value)> {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

// ------------------------------------------------------------------------------------------------ engines
/// `_born(row)`.
enum Born<'a> {
    Untimed,
    Unread,
    At(&'a Value),
}

fn born(row: &Value) -> Born<'_> {
    let Value::Object(map) = row else {
        return Born::Untimed;
    };
    match map.get("created") {
        None => Born::Untimed,
        Some(value @ Value::Int(_)) if pyval::greater(value, &Value::from(0)).unwrap_or(false) => {
            Born::At(value)
        }
        Some(_) => Born::Unread,
    }
}

/// Whether `parent` cannot have started `child`: created after it, or a time that could not be read.
fn younger(parent: &Value, child: &Value) -> bool {
    match (born(parent), born(child)) {
        (Born::Untimed, _) | (_, Born::Untimed) => false,
        (Born::At(up), Born::At(down)) => pyval::greater(up, down).unwrap_or(false),
        _ => true,
    }
}

fn unhashable() -> Fault {
    Fault::of(FaultKind::WrongKind, "unhashable type")
}

fn no_attribute(name: &str) -> Fault {
    let said = format!("object has no attribute '{name}'");
    Fault::of(FaultKind::MissingAttribute, &said)
}

fn hashed(value: &Value) -> Result<(), Fault> {
    pyval::hashable(value).map_err(|_| unhashable())
}

/// `other_engines(rows, app_open=)`: whether a Codex engine runs that may use this Codex home and is not the app's own:
/// every codex.exe counts but the app main's descendants while the app is open (by parents through the rows, a
/// parent created after its child not being its parent) and the app servers this process holds; rows that cannot be
/// read count as one. It ends no process. An unhashable pid or parent raises TypeError, as the reference's dict does.
pub fn other_engines(
    rows: Option<&[Value]>,
    app_open: bool,
    own: &[Value],
    system: &dyn System,
) -> Result<bool, Fault> {
    other_engines_with(
        rows,
        app_open,
        own,
        &|rows| {
            car_codex::pairing::app_main(system, rows)
                .ok()
                .and_then(|found| get(found, "pid").cloned())
        },
        &|row| Ok(car_codex::pairing::engine_row(system, row)),
    )
}

/// [`other_engines`] with core's two looks it makes handed in: `app_main` (`pairing._app_main(rows)["pid"]`, None where
/// it raises) and `engine_row` (`pairing.engine_row(row)`). The product hands car-codex's over its `System`
/// ([`other_engines`]); the advanced proxy's test seam (advserve `ops_proxy4b`) hands the test's core, as the reference
/// reads them from it.
pub fn other_engines_with(
    rows: Option<&[Value]>,
    app_open: bool,
    own: &[Value],
    app_main: &dyn Fn(&[Value]) -> Option<Value>,
    engine_row: &dyn Fn(&Value) -> Result<bool, Fault>,
) -> Result<bool, Fault> {
    let Some(rows) = rows else {
        return Ok(true);
    };
    let mut main = Value::Null;
    if app_open && let Some(pid) = app_main(rows) {
        main = pid;
    }
    let mut listed: Vec<(Value, Option<&Value>)> = Vec::new();
    for each in rows.iter().filter(|each| matches!(each, Value::Object(_))) {
        let pid = get(each, "pid").cloned().unwrap_or(Value::Null);
        hashed(&pid)?;
        match listed.iter_mut().find(|(key, _)| pyval::eq(key, &pid)) {
            Some(slot) => slot.1 = None,
            None => listed.push((pid, Some(each))),
        }
    }
    let under_main = |row: &Value| -> Result<bool, Fault> {
        let mut seen: Vec<Value> = Vec::new();
        let mut child = row;
        let mut at = get(row, "parent").cloned().unwrap_or(Value::Null);
        loop {
            if matches!(at, Value::Null) {
                return Ok(false);
            }
            hashed(&at)?;
            if seen.iter().any(|each| pyval::eq(each, &at)) || seen.len() > rows.len() {
                return Ok(false);
            }
            let up = listed
                .iter()
                .find(|(key, _)| pyval::eq(key, &at))
                .and_then(|(_, row)| *row);
            let Some(up) = up else {
                return Ok(false);
            };
            if younger(up, child) {
                return Ok(false);
            }
            if pyval::eq(&at, &main) {
                return Ok(true);
            }
            seen.push(at.clone());
            child = up;
            at = get(up, "parent").cloned().unwrap_or(Value::Null);
        }
    };
    for row in rows {
        if !matches!(row, Value::Object(_)) || !matches!(get(row, "path"), Some(Value::Str(_))) {
            return Ok(true);
        }
        let pid = get(row, "pid").cloned().unwrap_or(Value::Null);
        if !engine_row(row)? || own.iter().any(|each| pyval::eq(each, &pid)) {
            continue;
        }
        if !matches!(main, Value::Null) && !pyval::eq(&pid, &main) && under_main(row)? {
            continue;
        }
        return Ok(true);
    }
    Ok(false)
}

/// `engines_gone(seconds)`: whether no other engine runs (the app closed), looking again every ENGINES_LOOK seconds
/// for at most `seconds`. It ends no process.
pub fn engines_gone(world: &World, seconds: f64) -> Result<bool, Fault> {
    let deadline = (world.clock)() + seconds;
    loop {
        let rows = (world.inventory)();
        if !other_engines(rows.as_deref(), false, &(world.own)(), world.system)? {
            return Ok(true);
        }
        if (world.clock)() >= deadline {
            return Ok(false);
        }
        (world.sleep)(ENGINES_LOOK);
    }
}

// ------------------------------------------------------------------------------------------------ usage
/// Python's `round(x, 1)` of a float: the correctly rounded one-decimal text read back.
pub fn round1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

fn is_number(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Int(_) | Value::Float(_)))
}

/// `meters(windows)`: {five_hour, weekly} of a reading's windows for the card - each {used, resets_at}, or None. Codex's
/// own bucket first; another only where it has none.
pub fn meters(windows: &[Value]) -> Result<Map, Fault> {
    let rows: Vec<&Value> = windows
        .iter()
        .filter(|window| {
            matches!(window, Value::Object(_)) && is_number(get(window, "used_percent"))
        })
        .collect();
    let codex: Vec<&Value> = rows
        .iter()
        .copied()
        .filter(|window| get(window, "bucket").is_some_and(|bucket| word(bucket, "codex")))
        .collect();
    let rows = if codex.is_empty() { rows } else { codex };
    let mut found = Map::new();
    found.insert(Str::new("five_hour"), Value::Null);
    found.insert(Str::new("weekly"), Value::Null);
    for window in rows {
        let name = match get(window, "window_minutes") {
            Some(minutes @ Value::Int(_)) => Some(
                if pyval::less(minutes, &Value::from(DAY_MINUTES)).unwrap_or(false) {
                    "five_hour"
                } else {
                    "weekly"
                },
            ),
            _ => {
                let which = get(window, "window").cloned().unwrap_or(Value::Null);
                hashed(&which)?;
                if word(&which, "primary") {
                    Some("five_hour")
                } else if word(&which, "secondary") {
                    Some("weekly")
                } else {
                    None
                }
            }
        };
        let Some(name) = name else {
            continue;
        };
        if !matches!(found.get(name), Some(Value::Null)) {
            continue;
        }
        let used =
            car_machine::scalar::number_of(get(window, "used_percent").unwrap_or(&Value::Null))
                .map_err(|why| Fault::new(why.class(), "float()"))?;
        let reset = match get(window, "reset_at") {
            Some(reset @ Value::Int(_)) => reset.clone(),
            _ => Value::Null,
        };
        let mut meter = Map::new();
        meter.insert(Str::new("used"), Value::Float(round1(used)));
        meter.insert(Str::new("resets_at"), reset);
        found.insert(Str::new(name), Value::Object(meter));
    }
    Ok(found)
}

fn core(class: &'static str) -> Fault {
    Fault::new(class, "raised by core's usage reading")
}

/// `usage_of(reply)`: {available, most_used, full_until, five_hour, weekly} of one account/rateLimits/read answer
/// (core's allowlist).
pub fn usage_of(reply: &Value) -> Result<Map, Fault> {
    let parsed = Value::Object(car_codex::usage::parse_usage(reply).map_err(core)?);
    let windows = car_machine::domain::usage::windows_of(&parsed)
        .map_err(core)?
        .unwrap_or_default();
    let item = |window: &Value, key: &str| -> Result<Value, Fault> {
        get(window, key)
            .cloned()
            .ok_or_else(|| Fault::of(FaultKind::MissingField, key))
    };
    let mut used = Vec::new();
    let mut full = Vec::new();
    for window in &windows {
        used.push(item(window, "used_percent")?);
    }
    for window in &windows {
        let percent = item(window, "used_percent")?;
        if pyval::order(&percent, &Value::from(100))
            .map_err(core)?
            .is_some_and(|order| order != std::cmp::Ordering::Less)
            && !matches!(get(window, "reset_at"), None | Some(Value::Null))
        {
            full.push(item(window, "reset_at")?);
        }
    }
    let resets = if !full.is_empty() {
        full
    } else if is_false(get(&parsed, "available")) && truthy(get(&parsed, "reset_at")) {
        vec![item(&parsed, "reset_at")?]
    } else {
        Vec::new()
    };
    let maximum = |values: &[Value]| -> Result<Value, Fault> {
        if values.is_empty() {
            return Ok(Value::Null);
        }
        let all: Vec<&Value> = values.iter().collect();
        pyval::max(&all).cloned().map_err(core)
    };
    let mut found = Map::new();
    found.insert(
        Str::new("available"),
        match get(&parsed, "available") {
            Some(Value::Bool(on)) => Value::Bool(*on),
            _ => Value::Null,
        },
    );
    found.insert(Str::new("most_used"), maximum(&used)?);
    found.insert(Str::new("full_until"), maximum(&resets)?);
    for (key, value) in meters(&windows)? {
        found.insert(key, value);
    }
    Ok(found)
}

/// `has_room(found)`: its own account, usage available, every window below ROOM_BELOW.
pub fn has_room(found: &Value) -> bool {
    is_true(get(found, "present"))
        && is_true(get(found, "own"))
        && is_true(get(found, "available"))
        && matches!(
            get(found, "most_used"),
            Some(most @ (Value::Int(_) | Value::Float(_) | Value::Bool(_)))
                if pyval::less(most, &Value::from(ROOM_BELOW)).unwrap_or(false)
        )
}

// ------------------------------------------------------------------------------------------------ reading
fn unread() -> Map {
    let mut found = Map::new();
    for key in [
        "present",
        "own",
        "plan",
        "available",
        "most_used",
        "full_until",
        "five_hour",
        "weekly",
    ] {
        found.insert(Str::new(key), Value::Null);
    }
    found
}

/// `read_profile(paths, store, profile_id, session_for=, now=)`: one read of a saved account on a scratch home - or
/// {present: None, ...} where it could not be read or another read, switch or save held the saved accounts.
pub fn read_profile(
    world: &World,
    store: &Profiles,
    profile_id: &Value,
    session_for: &dyn Opener,
    now: Option<f64>,
) -> Result<Map, Fault> {
    let found = unread();
    match locked(store, profiles::KEEP_SECONDS, || {
        read_one(world, store, profile_id, found.clone(), session_for, now)
    }) {
        Err(fault) if fault.is(Kind::Locked) => Ok(found),
        other => other,
    }
}

fn read_one(
    world: &World,
    store: &Profiles,
    profile_id: &Value,
    mut found: Map,
    session_for: &dyn Opener,
    now: Option<f64>,
) -> Result<Map, Fault> {
    let profile = match store.get(profile_id) {
        Ok(profile) => profile,
        Err(error) => {
            let fault = Fault::from(error);
            return if fault.is_profile() {
                Ok(found)
            } else {
                Err(fault)
            };
        }
    };
    let auth = auth_of(&profile);
    let mut scratch = Scratch::new(&store.directory, Some(auth.clone()));
    let read = scratch.with(world.tokens, world.private, world.pause, |home| {
        let mut session = session_for.open(Some(home))?;
        let account = account::parse(&session.call(ACCOUNT_READ, Value::Object(Map::new()))?);
        let usage = if is_true(get(&account, "present")) {
            Some(session.call(USAGE_READ, Value::Object(Map::new()))?)
        } else {
            None
        };
        Ok((account, usage))
    });
    let (account, usage) = match read {
        Ok(read) => read,
        Err(_) => {
            // A read that broke after Codex refreshed the tokens there: the newer copy is kept all the same.
            let mut changes = vec![("unread_at", stamp_of(store, now))];
            if let Some(after) = scratch.after.as_ref().filter(|after| **after != auth) {
                changes.push(("auth", bytes_value(after)));
            }
            let changes = pairs(changes);
            let kept = locked(store, profiles::KEEP_SECONDS, || {
                Ok(store.update(profile_id, &changes)?)
            });
            if let Err(fault) = kept
                && !fault.is_os()
            {
                return Err(fault);
            }
            return Ok(found);
        }
    };
    let present = get(&account, "present").cloned().unwrap_or(Value::Null);
    found.insert(Str::new("present"), present.clone());
    let own = match profile.get("email") {
        Some(Value::Str(saved)) if pyval::truthy(&present) => {
            let lowered = car_policy::classify::text::lower(saved);
            let saved = Str::from_code_points(lowered).map_or(Value::Null, Value::Str);
            Value::Bool(account::identity(&account)?.is_some_and(|text| pyval::eq(&text, &saved)))
        }
        _ => Value::Null,
    };
    found.insert(Str::new("own"), own);
    found.insert(
        Str::new("plan"),
        get(&account, "plan_word").cloned().unwrap_or(Value::Null),
    );
    if let Some(usage) = &usage {
        for (key, value) in usage_of(usage)? {
            found.insert(key, value);
        }
    }
    let noted = locked(store, profiles::KEEP_SECONDS, || {
        note_read(
            store,
            profile_id,
            &auth,
            scratch.after.as_deref(),
            &found,
            now,
        )
    });
    if let Err(fault) = noted
        && !fault.is_os()
    {
        return Err(fault);
    }
    Ok(found)
}

/// `_note_read(...)`: what one read found, kept in the profile.
fn note_read(
    store: &Profiles,
    profile_id: &Value,
    auth: &[u8],
    after: Option<&[u8]>,
    found: &Map,
    now: Option<f64>,
) -> Result<(), Fault> {
    if is_false(found.get("present")) || is_false(found.get("own")) {
        store.update(
            profile_id,
            &pairs(vec![("failed_at", stamp_of(store, now))]),
        )?;
        return Ok(());
    }
    let mut changes = Vec::new();
    if let Some(after) = after.filter(|after| *after != auth) {
        changes.push(("auth", bytes_value(after)));
    }
    if truthy(found.get("full_until")) {
        let until = field(found, "full_until");
        let until = match &until {
            Value::Float(x) if x.is_finite() => Value::from(x.trunc() as i64),
            Value::Float(_) => {
                return Err(Fault::of(FaultKind::InvalidValue, "cannot convert float"));
            }
            Value::Bool(on) => Value::from(i64::from(*on)),
            other => other.clone(),
        };
        changes.push(("exhausted_until", until));
    }
    if is_true(found.get("present")) && !matches!(found.get("available"), None | Some(Value::Null))
    {
        let mut usage = Map::new();
        usage.insert(Str::new("read_at"), stamp_of(store, now));
        for key in ["available", "most_used", "five_hour", "weekly"] {
            usage.insert(Str::new(key), field(found, key));
        }
        changes.push(("usage", Value::Object(usage)));
        changes.push(("unread_at", Value::Null));
    }
    if !changes.is_empty() {
        store.update(profile_id, &pairs(changes))?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------ switching
/// `known(found)`: whether an account read is a definite answer - signed out, or an account told apart.
pub fn known(found: &Value) -> Result<bool, Fault> {
    if !matches!(found, Value::Object(_)) {
        return Ok(false);
    }
    Ok(is_false(get(found, "present")) || account::identity(found)?.is_some())
}

/// `read_answer(read_real, tries=)`: the account read until it gives a definite answer, `tries` reads at most,
/// AFTER_PAUSE seconds apart: the last read.
pub fn read_answer(
    world: &World,
    read_real: &dyn Fn() -> Value,
    tries: usize,
) -> Result<Value, Fault> {
    read_answer_reading(world, &|| Ok(read_real()), tries)
}

/// An account read that can raise, as the reference's `read_real` can (MSWAP's reads a session on the real home, whose
/// open or call may raise AdapterError): what it raises leaves the function that made the read, unguarded.
pub type Reading<'a> = dyn Fn() -> Result<Value, Fault> + 'a;

/// [`read_answer`] over a read that may raise: the raise leaves at once, no further read and no pause.
pub fn read_answer_reading(
    world: &World,
    read_real: &Reading,
    tries: usize,
) -> Result<Value, Fault> {
    let mut found = read_real()?;
    for _ in 0..tries.saturating_sub(1) {
        if known(&found)? {
            break;
        }
        (world.sleep)(AFTER_PAUSE);
        found = read_real()?;
    }
    Ok(found)
}

/// What one switch knew as it went (`done`).
#[derive(Default)]
struct Done {
    swapped: bool,
    changed: bool,
    engines: bool,
    kept: bool,
}

/// `switch(paths, store, codex_home, target_id, restart=, read_real=, now=)`: the saved account `target_id` put in as
/// Codex's sign-in at `codex_home`. One of OUTCOMES - LOCKED, and nothing done, where another switch, put-back, save or
/// delete holds the saved accounts.
pub fn switch(
    world: &World,
    store: &Profiles,
    codex_home: &Path,
    target_id: &Value,
    restart: &mut Restart,
    read_real: &dyn Fn() -> Value,
    now: Option<f64>,
) -> Result<&'static str, Fault> {
    switch_reading(
        world,
        store,
        codex_home,
        target_id,
        restart,
        &|| Ok(read_real()),
        now,
    )
}

/// [`switch`] over an account read that may raise (MSWAP's, on the real home): a raise out of the read before the
/// restart leaves no intent. After replacement, a failure leaves the intent for recovery.
pub fn switch_reading(
    world: &World,
    store: &Profiles,
    codex_home: &Path,
    target_id: &Value,
    restart: &mut Restart,
    read_real: &Reading,
    now: Option<f64>,
) -> Result<&'static str, Fault> {
    match locked(store, 0.0, || {
        switch_held(world, store, codex_home, target_id, restart, read_real, now)
    }) {
        Err(fault) if fault.is(Kind::Locked) => Ok(LOCKED),
        other => other,
    }
}

fn switch_held(
    world: &World,
    store: &Profiles,
    codex_home: &Path,
    target_id: &Value,
    restart: &mut Restart,
    read_real: &Reading,
    now: Option<f64>,
) -> Result<&'static str, Fault> {
    if !matches!(store.intent()?, Value::Null) {
        return Ok(LOCKED); // another switch left something to settle: it is not written over
    }
    if authfile::usable(codex_home)? != authfile::USABLE {
        return Ok(NOT_USABLE);
    }
    let (target, current) = match (|| -> Result<(Map, Vec<u8>), Fault> {
        let target = store.get(target_id)?;
        Ok((target, authfile::read(codex_home)?))
    })() {
        Ok(found) => found,
        Err(fault) if fault.is_os() => return Ok(FAILED),
        Err(fault) => return Err(fault),
    };
    let stamp = stamp_of(store, now);
    let before = read_real()?;
    if !matches!(before, Value::Object(_)) {
        return Err(no_attribute("get"));
    }
    if !is_true(get(&before, "present")) || !truthy(get(&before, "email")) {
        return Ok(NOT_USABLE); // an account that cannot be told apart is never swapped out
    }
    let email = get(&before, "email").cloned().unwrap_or(Value::Null);
    let source_id = match (|| -> Result<String, Fault> {
        // The account in use is kept first - saved now if it never was - so its sign-in is never lost by the swap.
        match store.find(&email)? {
            Some(found) => Ok(found),
            None => Ok(store.save(
                &current,
                &email,
                &get(&before, "plan_word").cloned().unwrap_or(Value::Null),
            )?),
        }
    })() {
        Ok(found) => found,
        Err(fault) if fault.is_os() => return Ok(FAILED),
        Err(fault) => return Err(fault),
    };
    let source = text(&source_id);
    if pyval::eq(&source, target_id) {
        return Ok(FAILED);
    }
    let target_auth = auth_of(&target);
    // The switch written down with its own copies: what is saved or deleted meanwhile takes nothing from a put-back.
    let to_email = field(&target, "email");
    let begin = |step: &str, previous: &[u8]| {
        store.begin(
            &source,
            target_id,
            &text(step),
            &Value::from(0),
            &bytes_value(&target_auth),
            &bytes_value(previous),
            &to_email,
        )
    };
    let mut done = Done::default();
    let between = |done: &mut Done| -> Result<(), Fault> {
        // The app is gone: the file in use goes back into its own profile, then the target's copy takes its place -
        // unless another engine that may use this home still runs (or that cannot be told): then nothing is written.
        if !engines_gone(world, ENGINES_SETTLE)? {
            done.engines = true;
            return Ok(());
        }
        let mut latest = authfile::read(codex_home)?;
        if latest != current {
            if account::identity(&read_real()?)? != account::identity(&before)? {
                done.changed = true; // not the account being saved back: nothing is written
                return Ok(());
            }
            // That read may have refreshed the tokens and written the file: what is sealed is what is there now.
            latest = authfile::read(codex_home)?;
        }
        store.update(
            &source,
            &pairs(vec![
                ("auth", bytes_value(&latest)),
                ("used_at", stamp.clone()),
            ]),
        )?;
        if latest != current {
            begin(SWAP, &latest)?;
        }
        authfile::replace(codex_home, &target_auth, world.tokens)?;
        done.swapped = true;
        Ok(())
    };
    begin(SWAP, &current)?;
    let outcome = (|| -> Result<&'static str, Fault> {
        let found = {
            let mut hand = || between(&mut done);
            restart(&mut hand)?
        };
        let Some((outcome, _how)) = found else {
            return Ok(HELD); // its hands said no at the last look: nothing was closed
        };
        if word(&outcome, restarts::NOT_RUNNING) {
            between(&mut done)?; // Codex is closed: the next start reads the new file
        } else if (word(&outcome, restarts::NOT_ENDED) || word(&outcome, restarts::FAILED))
            && !done.swapped
        {
            return Ok(NOT_CLOSED);
        }
        if done.changed {
            return Ok(CHANGED);
        }
        if done.engines {
            return Ok(ENGINE_ALIVE);
        }
        if !done.swapped {
            return Ok(FAILED);
        }
        let after = read_answer_reading(world, read_real, AFTER_TRIES)?;
        let wanted = match target.get("email") {
            Some(found) if pyval::truthy(found) => match found {
                Value::Str(email) => {
                    Str::from_code_points(car_policy::classify::text::lower(email))
                        .map_or(Value::Null, Value::Str)
                }
                _ => {
                    return Err(no_attribute("lower"));
                }
            },
            _ => text(""),
        };
        let identity = account::identity(&after)?;
        if identity
            .as_ref()
            .is_some_and(|found| pyval::eq(found, &wanted))
        {
            store.update(
                target_id,
                &pairs(vec![("used_at", stamp.clone()), ("seen_at", stamp.clone())]),
            )?;
            let _ = in_use(store, Some(target_id), &stamp);
            let email = pyval::text(&field(&target, "email"))
                .unwrap_or_default()
                .to_owned();
            store.mark_switched(&email)?;
            // The app that did not come back is said as such: nothing is released early into a closed app.
            return Ok(if word(&outcome, restarts::NOT_STARTED) {
                NOT_STARTED
            } else {
                SWITCHED
            });
        }
        if !known(&after)? {
            // R1: no answer is not "not signed in": the intent keeps what a put-back needs; the next look reads again.
            let previous = auth_of(&store.get(&source)?);
            begin(VERIFY, &previous)?;
            done.kept = true;
            return Ok(UNVERIFIED);
        }
        // Not the target: the previous file back, Codex started on it once more, and the target set aside.
        store.update(target_id, &pairs(vec![("failed_at", stamp.clone())]))?;
        let previous = auth_of(&store.get(&source)?);
        if put_back(
            world,
            codex_home,
            &Copy::Bytes(target_auth.clone()),
            &previous,
            Some(&mut *restart),
        )? {
            return Ok(NOT_SIGNED_IN);
        }
        let previous = auth_of(&store.get(&source)?);
        begin(BACK, &previous)?;
        done.kept = true;
        Ok(NOT_PUT_BACK)
    })();
    if !done.kept && (!done.swapped || outcome.is_ok()) {
        store.end();
    }
    match outcome {
        Err(fault) if fault.is_os() => Ok(FAILED),
        other => other,
    }
}

// ------------------------------------------------------------------------------------------------ the product's world
/// The product's own world for the switch: random names from the system, the private access list, real pauses, core's
/// process list read afresh, Windows through car-codex's Platform, the monotonic clock, and `pairing._OWN`'s pids
/// (car-codex `pairing::own_pids`, Integration 10): an app server this process holds is not another engine.
pub struct Live {
    pub system: std::sync::Arc<car_codex::system::Platform>,
    inventory: Box<dyn Fn() -> Option<Vec<Value>> + Send + Sync>,
    app_running: Box<dyn Fn() -> Option<bool> + Send + Sync>,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
}

impl Default for Live {
    fn default() -> Live {
        Live::new()
    }
}

fn pause(seconds: f64) {
    std::thread::sleep(std::time::Duration::from_secs_f64(seconds.max(0.0)));
}

fn private(directory: &Path) -> bool {
    authfile::private_dacl(directory)
}

impl Live {
    pub fn new() -> Live {
        let system = std::sync::Arc::new(car_codex::system::Platform::new());
        let (listing, asking) = (
            std::sync::Arc::clone(&system),
            std::sync::Arc::clone(&system),
        );
        let started = std::time::Instant::now();
        Live {
            system,
            inventory: Box::new(move || {
                car_codex::pairing::forget_inventory();
                car_codex::pairing::inventory(listing.as_ref()).ok()
            }),
            app_running: Box::new(move || car_codex::pairing::app_running_now(asking.as_ref())),
            clock: Box::new(move || started.elapsed().as_secs_f64()),
        }
    }

    /// The world this live switch hands every function here.
    pub fn world(&self) -> World<'_> {
        World {
            tokens: &crate::credentials::SystemTokens,
            private: &private,
            pause: &pause,
            inventory: self.inventory.as_ref(),
            own: &car_codex::pairing::own_pids,
            system: self.system.as_ref(),
            app_running: self.app_running.as_ref(),
            clock: self.clock.as_ref(),
            sleep: &pause,
        }
    }
}
