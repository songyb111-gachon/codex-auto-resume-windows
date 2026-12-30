//! What the two Cloud commands start with. Neither takes a `-c` setting, so what protects them is here: the engine this
//! PC trusts, an environment without an API key, and an empty folder outside every repository.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use car_adv_policy::cloud::KEPT_BY_ENVIRONMENT;
use car_codex::{pairing, system::System};

/// A working folder of one start's own. Nothing of ours is ever written into it.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// None where nothing may be started. The caller's start asks for the engine's trust again and holds the file.
pub(super) fn prepare(
    system: &dyn System,
    program: &str,
    home: &Path,
) -> Option<(Vec<(OsString, OsString)>, Folder)> {
    let path = Path::new(program);
    if !path.is_absolute()
        || !path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("codex.exe"))
        || !home.is_absolute()
        || !home.is_dir()
        || car_platform::realengine::refused(cfg!(test), program)
        || !pairing::official_engine(system, program).0
    {
        return None;
    }
    let (switch, value) = KEPT_BY_ENVIRONMENT;
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| {
            !["OPENAI_API_KEY", "CODEX_API_KEY", "CODEX_HOME", switch]
                .iter()
                .any(|n| name.eq_ignore_ascii_case(n))
        })
        .collect();
    env.push(("CODEX_HOME".into(), home.into()));
    env.push((switch.into(), value.into()));
    let path = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
    if path
        .ancestors()
        .skip(1)
        .any(|p| p.join(".git").try_exists().unwrap_or(true))
    {
        return None;
    }
    std::fs::create_dir(&path).ok()?;
    Some((env, Folder(path)))
}
