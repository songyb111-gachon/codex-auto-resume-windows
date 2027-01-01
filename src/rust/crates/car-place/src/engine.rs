//! The start of Codex for an installation the Dashboard does: held as every start of an engine is, and trusted by what the
//! installed core says of it.

use std::path::Path;

use car_deploy::cores::Asked;
use car_platform::deployment::codex::in_official_bin;
use car_platform::spawn::{Child, Spawn, SpawnError, SystemStarter};

/// `app` is the archive's. Where another account could change the engine, it is held and looked at again until the process
/// is there (car-platform `engine`).
pub(crate) fn start(
    app: &Path,
    home: &Path,
    spawn: &Spawn,
    test: bool,
) -> Result<Child, SpawnError> {
    let trusted = |program: &str| {
        let asked = Asked {
            app,
            home: Some(home),
            words: &["engine-trusted".to_owned(), program.to_owned()],
            environment: &std::env::vars_os().collect::<Vec<_>>(),
        };
        in_official_bin(Path::new(program))
            || crate::installed::answer(&asked).is_some_and(|reply| reply.code == 0)
    };
    let _held = match spawn.argv().first() {
        Some(program) => Some(car_platform::engine::held(program, test, &trusted)?),
        None => None,
    };
    SystemStarter.start_listed_guarded(spawn, test)
}
