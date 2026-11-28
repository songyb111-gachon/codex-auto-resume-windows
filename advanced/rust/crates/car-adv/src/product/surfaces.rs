//! The cards' live world (`surfaces::World`, seat S7.3d): what the courier's, the remote's and the accounts' cards
//! reach of Windows in an installed edition, for the home the process runs (the reference's module defaults, each
//! read off `runtime.paths`, which in one process is always this home).
//!
//! Live here: Credential Manager, the pairing code (`"%06d" % secrets.randbelow(10**6)`), the courier's start and run
//! (`courier.launch`), the resident's mutex, the watcher's probe (`control(paths).watcher_running()`), this PC's
//! addresses, a new token (`secrets.token_urlsafe(32)`), the account read on account_switch's own session, the switch
//! (`codex/account.switch`), the restart's busy rule (`usage_waiting_ok=False`) and the restart, Add an account, a
//! saved account's read, a person's put-in (`AutoSwitch.put_in` over `autoswitch::live_seams`), the busy rule of a
//! person's switch, another engine's look, the measurements' seams (`product::measuring`), the job thread and
//! Windows' preferred UI languages (`product::windows_languages`, the reader the entry point installs). Where the reference lets an
//! exception out of the switch, the restart or another engine's look, these answer the failed word (`failed`,
//! `restart_failed`, another engine running): the cards say the same thing they say for a failure (AUDIT "S7.3d2").

use std::path::Path;
use std::sync::Arc;

use car_config::Paths;

use crate::surfaces::World;

/// `secrets.randbelow(n)`: uniform in `0..n` from Windows' random source (rejection, as CPython's `_randbelow`); None
/// where no random bytes can be had.
pub fn randbelow(n: u64) -> Option<u64> {
    if n == 0 {
        return None;
    }
    let bits = 64 - (n - 1).leading_zeros().min(63);
    let mask = if bits >= 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    loop {
        let bytes = car_platform::random::bytes(8).ok()?;
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes);
        let candidate = u64::from_le_bytes(word) & mask;
        if candidate < n {
            return Some(candidate);
        }
    }
}

/// `"%06d" % secrets.randbelow(10 ** 6)`: the one-time pairing code.
pub fn pairing_code() -> String {
    randbelow(1_000_000).map_or_else(String::new, |code| format!("{code:06}"))
}

/// `secrets.token_urlsafe(count)`: `count` random bytes in URL-safe base64, no padding.
pub fn token_urlsafe(count: usize) -> String {
    car_platform::random::bytes(count).map_or_else(|_| String::new(), |bytes| urlsafe(&bytes))
}

/// base64 with `-` and `_`, the padding stripped (`base64.urlsafe_b64encode(...).rstrip(b"=")`).
pub fn urlsafe(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = match chunk.len() {
            3 => (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]),
            2 => (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8),
            _ => u32::from(chunk[0]) << 16,
        };
        let keep = chunk.len() + 1;
        for at in 0..keep {
            out.push(char::from(LETTERS[((n >> (18 - 6 * at)) & 63) as usize]));
        }
    }
    out
}

/// The cards' world for the home `paths`, in the installation whose `app` is `project_root`.
pub fn world(paths: &Paths, project_root: &Path) -> World {
    let bare = World::bare();
    let (starting, running, resident, watching, busying) = (
        paths.clone(),
        paths.clone(),
        paths.clone(),
        paths.clone(),
        project_root.to_path_buf(),
    );
    World {
        backend: Arc::new(car_platform::credman::Windows {
            prefix: crate::credentials::TARGET_PREFIX,
        }),
        code: Arc::new(pairing_code),
        start: Arc::new(move |extra: &[&str]| crate::courier::launch::start(&starting, extra)),
        run: Arc::new(move |extra: &[&str], timeout: i64| {
            crate::courier::launch::run(&running, extra, timeout)
        }),
        running: Arc::new(move || crate::courier::resident::running(&resident)),
        watcher: Arc::new(move || {
            let host: Arc<dyn car_control::host::Host> = Arc::new(
                car_control::host::SystemHost::new(&busying.to_string_lossy()),
            );
            car_control::Control::new(
                watching.clone(),
                host,
                Arc::new(car_policy::plug::Guarded::null()),
            )
            .watcher_running()
                == Some(true)
        }),
        addresses: Some(Arc::new(crate::courier::api::lan_addresses)),
        token: Arc::new(|| token_urlsafe(32)),
        account_read: Arc::new(|paths: &Paths| {
            crate::codex::account::read(&crate::codex::account::Live::new(paths))
        }),
        windows_languages: Arc::new(super::windows_languages),
        accounts_busy: Arc::new(|paths: &Paths| {
            !crate::engine::autoswitch::live_busy(paths).is_empty()
        }),
        account_switch: Arc::new(account_switch),
        restart_busy: Arc::new(|paths: &Paths| {
            crate::engine::autoswitch::live_busy_with(paths, false)
        }),
        restart_run: Arc::new(restart_run),
        accounts_add: Arc::new(accounts_add),
        accounts_read_one: Arc::new(accounts_read_one),
        accounts_put_in: Arc::new(accounts_put_in),
        other_engine: Arc::new(other_engine),
        measuring: Some({
            let root = project_root.to_path_buf();
            Arc::new(move || super::measuring::measuring(&root))
        }),
        ..bare
    }
}

/// `swap.default_backend_for(paths)`: core's Backend on a Codex home with the engine the installation drives, checked.
impl crate::codex::swap::BackendFor for crate::codex::account::Live {
    fn backend(
        &self,
        home: &Path,
    ) -> Result<Box<dyn crate::codex::account::Backend + '_>, crate::codex::authfile::Fault> {
        crate::codex::account::Live::backend(self, Some(home))
            .map(|made| Box::new(made) as Box<dyn crate::codex::account::Backend>)
    }
}

fn runner() -> crate::report::github::ProcessRunner {
    crate::report::github::ProcessRunner {
        jobs: Arc::new(crate::report::github::SystemJobs),
    }
}

/// `codex/account.switch(paths)`: Codex's own sign-out and sign-in on the installation's Codex, through the job
/// object's runner, read back on account_switch's own session. What it lets out is a failed switch.
pub fn account_switch(paths: &Paths) -> &'static str {
    use crate::codex::account;
    let live = account::Live::new(paths);
    let backend = live.backend(None);
    let process = runner();
    let reader = || account::read(&live);
    account::switch(
        backend
            .as_ref()
            .map(|made| made as &dyn account::Backend)
            .map_err(Clone::clone),
        &account::ProcessRunner(&process),
        &reader,
        account::LOGIN_SECONDS,
    )
    .unwrap_or(account::FAILED)
}

/// `codex/restart.restart(paths)` with the product's own hands; what it lets out is a failed restart.
pub fn restart_run(paths: &Paths) -> crate::surfaces::Restarted {
    let hands = crate::codex::restart::LiveHands::new(paths);
    crate::codex::restart::restart(&hands, None).unwrap_or((crate::codex::restart::FAILED, None))
}

/// The saved accounts' sessions and their world: account_auto_switch's own sessions on any home (`default_session_for`).
fn saved_sessions(paths: &Paths) -> crate::codex::account::Live {
    crate::codex::account::Live::for_capability(paths, crate::codex::swap::CAPABILITY)
}

/// `swap.add_by_login(paths, store)`.
pub fn accounts_add(
    paths: &Paths,
    store: &crate::profiles::Profiles,
) -> Result<Option<String>, crate::codex::authfile::Fault> {
    let sessions = saved_sessions(paths);
    let live = crate::codex::swap::Live::new();
    let process = runner();
    crate::codex::swap::add_by_login(
        &live.world(),
        store,
        &sessions,
        &sessions,
        &crate::codex::account::ProcessRunner(&process),
        None,
    )
}

/// `swap.read_profile(paths, store, profile_id, now=now)`.
pub fn accounts_read_one(
    paths: &Paths,
    store: &crate::profiles::Profiles,
    profile_id: &str,
    now: i64,
) -> Result<car_machine::json::Map, crate::codex::authfile::Fault> {
    let sessions = saved_sessions(paths);
    let live = crate::codex::swap::Live::new();
    crate::codex::swap::read_profile(
        &live.world(),
        store,
        &car_machine::json::Value::Str(profile_id.into()),
        &sessions,
        Some(now as f64),
    )
}

/// `AutoSwitch(paths, store=, home=).put_in(profile_id, at, manual=True)`: the switch's outcome.
pub fn accounts_put_in(
    paths: &Paths,
    codex_home: &Path,
    profile_id: &str,
    at: i64,
) -> Result<&'static str, crate::codex::authfile::Fault> {
    let mut seams = crate::engine::autoswitch::live_seams(paths);
    let home = codex_home.to_path_buf();
    seams.home = Box::new(move || Ok(home.clone()));
    crate::engine::autoswitch::AutoSwitch::new(seams)
        .put_in(
            &car_machine::json::Value::Str(profile_id.into()),
            at as f64,
            true,
        )
        .map(|(word, _)| word)
}

/// `swap.other_engines(swap._inventory(), app_open=True)`.
pub fn other_engine() -> bool {
    let live = crate::codex::swap::Live::new();
    let world = live.world();
    let rows = (world.inventory)();
    crate::codex::swap::other_engines(rows.as_deref(), true, &(world.own)(), world.system)
        .unwrap_or(true)
}

/// The entry points' worlds, installed once for the process's home: the cards' (`surfaces::install_world`). The usage
/// meter's world keeps its product defaults (`engine::usage::World::installed`).
pub fn install(paths: &Paths, project_root: &Path) {
    let _ = crate::surfaces::install_world(world(paths, project_root));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urlsafe_is_python_base64_without_padding() {
        assert_eq!(urlsafe(b""), "");
        assert_eq!(urlsafe(b"f"), "Zg");
        assert_eq!(urlsafe(b"fo"), "Zm8");
        assert_eq!(urlsafe(b"foo"), "Zm9v");
        assert_eq!(urlsafe(&[0xfb, 0xff, 0xfe]), "-__-");
        assert_eq!(token_urlsafe(32).len(), 43);
    }

    #[test]
    fn the_pairing_code_is_six_digits_below_a_million() {
        for _ in 0..50 {
            let code = pairing_code();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|each| each.is_ascii_digit()));
        }
        assert_eq!(randbelow(1), Some(0));
        assert_eq!(randbelow(0), None);
        assert!(randbelow(3).is_some_and(|found| found < 3));
    }
}
