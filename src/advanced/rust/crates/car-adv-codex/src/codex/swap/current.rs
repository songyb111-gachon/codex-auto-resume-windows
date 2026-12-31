//! Which saved account is in use: what was last read of the account signed in, and nothing else.

use super::*;

/// An address as [`account::identity`] tells accounts apart by it.
pub fn lowered(email: &Str) -> Value {
    Str::from_code_points(car_policy::classify::text::lower(email)).map_or(Value::Null, Value::Str)
}

/// The account in use is the saved account `current`, or none of them where it is none (signed out, or an account that is
/// not saved). That one alone keeps the time it was seen at, so a clock that was set back changes nothing. The caller
/// holds the saved accounts.
pub fn in_use(store: &Profiles, current: Option<&Value>, seen: &Value) -> profiles::Result<()> {
    for id in store.ids() {
        let id = text(&id);
        let Ok(found) = store.get(&id) else {
            continue; // one that cannot be opened is shown as in use by nobody
        };
        let seen = if current.is_some_and(|current| pyval::eq(current, &id)) {
            seen.clone()
        } else {
            Value::Null
        };
        if !pyval::eq(&field(&found, "seen_at"), &seen) {
            store.update(&id, &pairs(vec![("seen_at", seen)]))?;
        }
    }
    Ok(())
}

/// What an account read says of the saved accounts, noted where it says something else than the last one did. An answer
/// that tells no account apart changes nothing. Never fatal: accounts that are held are noted at the next read.
pub fn observed(store: &Profiles, found: &Value, now: f64) {
    if store.ids().is_empty() || !known(found).unwrap_or(false) {
        return;
    }
    let _ = locked(store, 0.0, || {
        let current = match account::identity(found)? {
            Some(identity) => store.find(&identity)?.map(|id| text(&id)),
            None => None,
        };
        let had = |id: &String| {
            let id = text(id);
            let found = store.get(&id).ok()?;
            matches!(field(&found, "seen_at"), Value::Int(_)).then_some(id)
        };
        let had: Vec<Value> = store.ids().iter().filter_map(had).collect();
        if had == Vec::from_iter(current.clone()) {
            return Ok(());
        }
        let seen = Value::from(now.trunc() as i64);
        Ok(in_use(store, current.as_ref(), &seen)?)
    });
}

/// When the account was last switched, as the saved accounts keep it: it only tells whether it was again since.
#[derive(Clone)]
pub struct Switched(Value);

impl Switched {
    /// The caller holds the saved accounts.
    pub fn last(store: &Profiles) -> profiles::Result<Switched> {
        store.last_switch_at().map(Switched)
    }
}

/// Who is signed in, and when the account was last switched before that was asked.
pub struct Current {
    pub found: Value,
    pub switched: Switched,
}

/// Whether no switch was made since `switched` and none waits to be settled. The caller holds the saved accounts.
pub fn unmoved(store: &Profiles, switched: &Switched) -> profiles::Result<bool> {
    Ok(is_null(&store.intent()?) && pyval::eq(&Switched::last(store)?.0, &switched.0))
}

/// Who is signed in, read while the saved accounts are held, so no switch is made meanwhile; None where one was, or waits
/// to be settled. The account of the answer is the one in use for as long as [`unmoved`] says so.
pub fn who(store: &Profiles, read_real: &dyn Fn() -> Value) -> Result<Option<Current>, Fault> {
    locked(store, profiles::KEEP_SECONDS, || {
        let switched = Switched::last(store)?;
        let found = read_real();
        Ok(unmoved(store, &switched)?.then_some(Current { found, switched }))
    })
}
