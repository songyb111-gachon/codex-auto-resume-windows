//! Which saved account a look switches to: every one but the account in use read, one after another.

use car_machine::json::{Str, Value};
use car_machine::pyval;

use super::{Fault, Inner, text};
use crate::codex::authfile::Kind;
use crate::codex::{account, swap};
use crate::control::autoswitch::choice::best;
use crate::profiles::{self, KEEP_SECONDS};

/// What a look found among the saved accounts.
pub enum Pick {
    /// The one with the most room, ties to the least recently used.
    Account(Value),
    /// None has room, or who is signed in cannot be told.
    NoRoom,
    /// Another switch was made meanwhile, or the saved accounts were held: nobody knows whose limit was read.
    Moved,
}

/// Nothing where another holds the saved accounts.
fn held<T>(fault: Fault) -> Result<Option<T>, Fault> {
    if fault.is(Kind::Locked) {
        Ok(None)
    } else {
        Err(fault)
    }
}

/// `choose(store, now)`: the saved account to switch to; how many saved accounts other than the one in use there are is
/// kept in `others`.
///
/// Each account is read while no switch was made since it was asked who is signed in: the account in use is never opened
/// a second time on a scratch home.
pub fn choose(inner: &mut Inner, now: f64) -> Result<Pick, Fault> {
    inner.others = 0;
    let store = &inner.seams.store;
    let Some(swap::Current { found, switched }) =
        swap::who(store, &|| (inner.seams.read_real)()).or_else(held)?
    else {
        return Ok(Pick::Moved);
    };
    let current = account::identity(&found)?;
    let mut in_use = None;
    let mut others = Vec::new();
    for profile_id in store.ids() {
        let id = text(&profile_id);
        let profile = match store.get(&id) {
            Ok(profile) => profile,
            Err(error) => {
                let fault = Fault::from(error);
                if fault.is_profile() {
                    continue;
                }
                return Err(fault);
            }
        };
        let email = match profile.get("email") {
            Some(found) if pyval::truthy(found) => match found {
                Value::Str(email) => {
                    Str::from_code_points(car_policy::classify::text::lower(email))
                        .map_or(Value::Null, Value::Str)
                }
                _ => {
                    return Err(Fault::new(
                        "AttributeError",
                        "object has no attribute 'lower'",
                    ));
                }
            },
            _ => text(""),
        };
        if current
            .as_ref()
            .is_some_and(|current| pyval::eq(&email, current))
        {
            in_use = Some(id);
        } else {
            others.push((id, profile));
        }
    }
    // What was just read of the account signed in is what the saved accounts say of it, where it is told apart at all.
    if swap::known(&found)? {
        let seen = Value::from(now.trunc() as i64);
        let noted = swap::locked(store, KEEP_SECONDS, || {
            let unmoved = swap::unmoved(store, &switched)?;
            if unmoved {
                let _ = swap::in_use(store, in_use.as_ref(), &seen);
            }
            Ok(Some(unmoved))
        });
        if noted.or_else(held)? != Some(true) {
            return Ok(Pick::Moved);
        }
    }
    if current.is_none() {
        return Ok(Pick::NoRoom); // nothing is read or switched
    }
    let mut candidates: Vec<(Value, Value, Value)> = Vec::new();
    for (id, profile) in others {
        inner.others += 1;
        if store.state(&profile, Some(now)) != profiles::READY {
            continue;
        }
        let world = inner.seams.world.world();
        let read = swap::locked(store, KEEP_SECONDS, || {
            if !swap::unmoved(store, &switched)? {
                return Ok(None);
            }
            let opener = inner.seams.session_for.as_ref();
            swap::read_profile(&world, store, &id, opener, Some(now)).map(Some)
        });
        let Some(found) = read.or_else(held)? else {
            return Ok(Pick::Moved);
        };
        candidates.push((
            id,
            Value::Object(found),
            profile.get("used_at").cloned().unwrap_or(Value::Null),
        ));
    }
    Ok(best(&candidates)?.map_or(Pick::NoRoom, Pick::Account))
}
