//! The switch itself, and the last looks before the Codex app is closed for it.

use super::*;

/// `_restart_now(between, away=)`: codex/restart.restart for a switch or a later look's put-back - None where it may
/// not restart now (something runs or is queued, someone uses this PC, or it is `still` wanted no more), looked at
/// again right before the close.
pub(super) fn restart_now(
    seams: &mut Hands,
    between: &mut dyn FnMut() -> Result<(), Fault>,
    away: bool,
    still: &mut dyn FnMut() -> bool,
) -> Result<Option<(Value, Value)>, Fault> {
    if (seams.busy)()? {
        return Ok(None);
    }
    let idle = if away {
        (seams.idle)()
    } else {
        Value::Float(IDLE)
    };
    if !number(Some(&idle)) || pyval::less(&idle, &Value::Float(IDLE)).unwrap_or(true) {
        return Ok(None);
    }
    if !still() {
        return Ok(None);
    }
    if let Some(restart) = seams.restart.as_mut() {
        return restart(between);
    }
    let hands = crate::codex::restart::LiveHands::new(&seams.paths);
    let mut adapter = || {
        let _ = between();
    };
    let (outcome, how) = crate::codex::restart::restart(&hands, Some(&mut adapter))?;
    Ok(Some((text(outcome), how.map_or(Value::Null, text))))
}

/// `put_in(target, now, manual=)`: the switch itself through this capability's restart hands; `begins`: whether it is
/// still wanted, asked once, right before the app is closed. The restart that puts the account before back is part of a
/// switch already made: it is never asked about. LOCKED too where another Codex had begun by then: nothing was done.
pub(super) fn put_in(
    inner: &mut Inner,
    target: &Value,
    now: f64,
    manual: bool,
    begins: &mut dyn FnMut(&Profiles) -> bool,
) -> Result<(&'static str, Vec<Value>), Fault> {
    let home = (inner.seams.home)()?;
    #[cfg(feature = "proxy-test")]
    if let Some(found) = replaced("swap.switch", &[target.clone(), Value::Float(now)]) {
        let found = found?;
        let outcome = outcome_word(&found).ok_or_else(|| Fault::new("TypeError", "an outcome"))?;
        return Ok((outcome, Vec::new()));
    }
    let mut closed: Vec<Value> = Vec::new();
    let Seams {
        store,
        world,
        read_real,
        hands,
        ..
    } = &mut inner.seams;
    let store: &Profiles = store;
    let world = world.world();
    let (mut begun, mut alive) = (false, false);
    let mut restart = |between: &mut dyn FnMut() -> Result<(), Fault>| {
        let found = restart_now(hands, between, !manual, &mut || {
            if std::mem::replace(&mut begun, true) {
                return true;
            }
            // A Codex that began while the accounts were read, one of ours too: the app is not closed for nothing.
            alive = swap::another(&world).unwrap_or(true);
            !alive && begins(store)
        })?;
        if let Some((_, how)) = &found
            && !matches!(how, Value::Null)
        {
            closed.push(how.clone());
        }
        Ok(found)
    };
    let outcome = swap::switch(
        &world,
        store,
        &home,
        target,
        &mut restart,
        &|| read_real(),
        Some(now),
    )?;
    Ok((if alive { swap::LOCKED } else { outcome }, closed))
}
