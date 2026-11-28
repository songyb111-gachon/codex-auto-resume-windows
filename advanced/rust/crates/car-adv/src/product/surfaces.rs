//! The cards' live world (`surfaces::World`, seat S7.3d): what the courier's, the remote's and the accounts' cards
//! reach of Windows in an installed edition, for the home the process runs (the reference's module defaults, each
//! read off `runtime.paths`, which in one process is always this home).
//!
//! Live here: Credential Manager, the pairing code (`"%06d" % secrets.randbelow(10**6)`), the courier's start and run
//! (`courier.launch`), the resident's mutex, the watcher's probe (`control(paths).watcher_running()`), this PC's
//! addresses, a new token (`secrets.token_urlsafe(32)`), the account read on account_switch's own session, the busy
//! rule of a person's switch, the job thread and Windows' preferred languages. Still bare (GROUNDWORK "S7.3d"): the
//! account switch, Add an account, a saved account's read and a person's put-in (they need gh-style runners and
//! scratch-home sessions the cards hand), the restart's busy rule without the usage wait and the restart itself, and
//! another engine's look - those answer as `World::bare` does.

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
    let host = Arc::new(car_control::host::SystemHost::new(
        &project_root.to_string_lossy(),
    ));
    let languages = Arc::clone(&host);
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
        windows_languages: Arc::new(move || {
            car_control::host::Host::windows_languages(&*languages)
        }),
        accounts_busy: Arc::new(|paths: &Paths| {
            !crate::engine::autoswitch::live_busy(paths).is_empty()
        }),
        measuring: Some({
            let root = project_root.to_path_buf();
            Arc::new(move || super::measuring::measuring(&root))
        }),
        ..bare
    }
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
