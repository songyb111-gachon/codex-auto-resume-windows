//! Saved accounts made: one added by Codex's own sign-in, and the account in use kept.

use super::*;

/// `default_backend_for(paths)`'s and `session_for`'s hands: a backend on a Codex home, or why it could not be made.
pub trait BackendFor {
    fn backend(&self, home: &Path) -> Result<Box<dyn account::Backend + '_>, Fault>;
}

/// `add_by_login(paths, store, ...)`: Codex's own `codex login` on a scratch home, then that home's sign-in file sealed
/// as a profile with the address and plan account/read answers there; the scratch home removed whatever happened. The
/// profile's id, or None.
pub fn add_by_login(
    world: &World,
    store: &Profiles,
    backend_for: &dyn BackendFor,
    session_for: &dyn Opener,
    runner: &dyn Runner,
    seconds: Option<f64>,
) -> Result<Option<String>, Fault> {
    let mut scratch = Scratch::new(&store.directory, None);
    let read = scratch.with(world.tokens, world.private, world.pause, |home| {
        let backend = backend_for.backend(home)?;
        let mut argv = backend.argv()?;
        argv.push("login".to_owned());
        let seconds = seconds
            .filter(|seconds| *seconds != 0.0)
            .unwrap_or(account::LOGIN_SECONDS);
        let code = account::run_codex(runner, &argv, backend.as_ref(), seconds)?;
        if !matches!(&code, account::Exit::Code(code) if pyval::eq(code, &Value::from(0))) {
            return Ok(None);
        }
        let mut session = session_for.open(Some(home))?;
        let found = account::parse(&session.call(ACCOUNT_READ, Value::Object(Map::new()))?);
        drop(session);
        let data = authfile::read(home)?;
        Ok(Some((found, data)))
    });
    let Ok(Some((found, data))) = read else {
        return Ok(None);
    };
    if !is_true(get(&found, "present")) || !truthy(get(&found, "email")) {
        return Ok(None);
    }
    let email = get(&found, "email").cloned().unwrap_or(Value::Null);
    let plan = get(&found, "plan_word").cloned().unwrap_or(Value::Null);
    match locked(store, profiles::LOCK_SECONDS, || {
        carry(store)?;
        Ok(store.save(&data, &email, &plan)?)
    }) {
        Ok(saved) => Ok(Some(saved)),
        Err(fault) if fault.is_os() => Ok(None),
        Err(fault) => Err(fault),
    }
}

/// How often Save asks again who is signed in, where the sign-in file changed meanwhile.
const SAVE_ROUNDS: usize = 3;

/// `save_current(paths, store, codex_home, read_real=)`: the account in use saved - the real sign-in file sealed as
/// its profile. Its id, or None where the sign-in is not a file or the account cannot be told apart.
///
/// The address and the file are one observation: read while the saved accounts are held, and the file the same before
/// Codex was asked who it is and after.
pub fn save_current(
    store: &Profiles,
    codex_home: &Path,
    read_real: &dyn Fn() -> Value,
) -> Result<Option<String>, Fault> {
    let saved = locked(store, profiles::LOCK_SECONDS, || {
        for _ in 0..SAVE_ROUNDS {
            if authfile::usable(codex_home)? != authfile::USABLE {
                return Ok(None);
            }
            let data = authfile::read(codex_home)?;
            let found = read_real();
            let Value::Object(_) = &found else {
                return Err(no_attribute("get"));
            };
            if !is_true(get(&found, "present")) || !truthy(get(&found, "email")) {
                return Ok(None);
            }
            if authfile::read(codex_home)? != data {
                continue; // whose it is was asked of another file
            }
            let email = get(&found, "email").cloned().unwrap_or(Value::Null);
            let plan = get(&found, "plan_word").cloned().unwrap_or(Value::Null);
            carry(store)?;
            let saved = store.save(&data, &email, &plan)?;
            let seen = Value::from(clock(store).trunc() as i64);
            store.update(&text(&saved), &pairs(vec![("seen_at", seen)]))?;
            return Ok(Some(saved));
        }
        Ok(None)
    });
    match saved {
        Err(fault) if fault.is_os() => Ok(None),
        other => other,
    }
}
