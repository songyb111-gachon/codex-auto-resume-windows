//! Whether a Codex of somebody else may still use the sign-in file.

use super::*;

/// Whether another engine than the open app's own and our servers runs now, or it cannot be told.
pub fn another(world: &World) -> Result<bool, Fault> {
    let rows = (world.inventory)();
    other_engines(rows.as_deref(), true, &(world.own)(), world.system)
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
