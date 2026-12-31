//! A limit that a banked reset is about to lift.
use super::*;
use crate::codex::cloud_apart::Apart;
use crate::codex::{account, credits, inuse};
use crate::engine::credits::Opener;
use crate::engine::usage::Bound;

/// Whether a conversation of Codex Cloud that waits for its limit is a reason to use a banked reset, as one of this PC is.
pub const USES_A_CREDIT: bool = false;

/// Whether one waits that is such a reason.
pub fn uses_a_credit(state: &AdvancedState) -> bool {
    let waits =
        |(_, row): &(String, Recovery)| matches!(row.state, Stage::LimitSeen | Stage::ResetKnown);
    USES_A_CREDIT
        && state.cloud_armed().is_ok_and(|armed| armed.is_some())
        && state
            .cloud_kept(None)
            .is_ok_and(|rows| rows.iter().any(waits))
}

/// Before the limit is lifted: the closed time is in the history of these steps, while they are on. Their own readings are
/// up to a minute apart and could miss it, and then no conversation would be known to have stopped at it. A reading that
/// fails holds nothing up.
pub fn keep_closing(bound: &Bound, paths: &Paths, open: &Opener) {
    let on = bound.with(|scoped| {
        scoped
            .state
            .cloud_armed()
            .is_ok_and(|armed| armed.is_some())
    });
    let Some((_, home)) = inuse::told(Some(&paths.home)).filter(|_| on == Some(true)) else {
        return;
    };
    // A session of the Cloud steps' own: the reset's may not ask who is signed in.
    let asked = Apart::new(Path::new(&paths.home)).reading(|| {
        let mut session = open(paths, ID).ok()?;
        let asked = session.enter().and_then(|()| {
            let account = session.call(account::READ, Some(credits::detailed()))?;
            Ok((
                account,
                session.call(credits::READ, Some(credits::detailed()))?,
            ))
        });
        session.exit();
        asked.ok()
    });
    let Some((account, usage)) = asked else {
        return;
    };
    let (signed_in, metered) = scopes(&account, &usage);
    let owner = signed_in
        .as_ref()
        .and_then(|scope| Owner::new(scope, &home.to_lowercase()));
    let Some(owner) = owner else {
        return;
    };
    bound.with(|scoped| {
        let at = scoped.now() as i64;
        let seen = observe(&owner, signed_in.as_ref(), metered.as_ref(), &usage, at);
        if let Ok(seen) = seen
            && seen.reading.usage == Usage::Closed
        {
            // No row ends for its day here: whether something holds the messages back is not known.
            let _ = scoped.state.note_cloud_usage(seen.reading, at);
        }
    });
}
