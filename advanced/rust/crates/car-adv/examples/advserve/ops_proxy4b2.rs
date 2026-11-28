//! advserve's worlds of seat proxy4b2 (proxy completion part 4, the REST families, continued).
//!
//! **The Codex home, asked** (safety first): car-adv's `supervise::codex_home` - the told home, else CODEX_HOME's - is
//! what `follow::view`, the saved accounts' cards (`surfaces.bridge`), chat, conversations, powertasks and steer read
//! Codex's files under. Under the proxy that would be this PC's own Codex home wherever a test names none, so advserve
//! installs [`home`] at its start: the runtime of the request being answered is asked (worlds.py seam `p4b2_home`, the
//! reference's `inuse.home(runtime.paths)` as the test stands, its patches included), and the answer is believed only
//! when it lies inside the scratch tree - this process's temporary folder - and outside every real home of this PC
//! (`%USERPROFILE%\.codex`, `%USERPROFILE%\.codex-auto-resume`). Anything else, no request, a thread of car-adv's own,
//! or a raise, is refused as the reference's `ConfigError` (no Codex home): car-adv then reads nothing.

use std::path::{Component, Path, PathBuf};

use car_adv::capabilities::Raised;
use car_machine::json::Value;

use crate::wire::{self, field, text};

/// What the refusal raises: core's `ConfigError`, as `config.codex_home()` raises where it can name none.
const REFUSED: &str = "ConfigError";

/// `path` made absolute as Windows names it: its nearest existing folder resolved (8.3 names, links, case), the rest
/// appended as given; `..` is never left to climb out of what it was compared with.
fn resolved(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut at = path.to_path_buf();
    loop {
        if let Ok(found) = std::fs::canonicalize(&at) {
            let mut out = found;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return Some(out);
        }
        let name = at.file_name()?.to_owned();
        rest.push(name);
        if !at.pop() {
            return None;
        }
    }
}

fn lowered(path: &Path) -> Option<String> {
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return None;
    }
    Some(path.to_string_lossy().to_lowercase())
}

/// Whether `path` is `root` or inside it, both resolved.
fn inside(path: &Path, root: &Path) -> bool {
    let (Some(path), Some(root)) = (resolved(path), resolved(root)) else {
        return false;
    };
    let (Some(path), Some(root)) = (lowered(&path), lowered(&root)) else {
        return false;
    };
    let root = root.trim_end_matches(['\\', '/']).to_owned();
    path == root || path.starts_with(&(root.clone() + "\\")) || path.starts_with(&(root + "/"))
}

/// The real homes of this PC no test may be answered with, whatever the scratch tree is.
fn real_homes() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for name in ["USERPROFILE", "HOME"] {
        if let Some(profile) = std::env::var_os(name).filter(|value| !value.is_empty()) {
            let profile = PathBuf::from(profile);
            found.push(profile.join(".codex"));
            found.push(profile.join(".codex-auto-resume"));
        }
    }
    found
}

/// The answer `home` believed: inside `scratch` and inside none of `real`; else the refusal.
pub fn admit(home: &Value, scratch: &Path, real: &[PathBuf]) -> Result<String, Raised> {
    let Value::Str(found) = home else {
        return Err(Raised::new(REFUSED));
    };
    let Some(found) = found.as_str().map(str::to_owned) else {
        return Err(Raised::new(REFUSED));
    };
    let path = Path::new(&found);
    if found.is_empty() || !inside(path, scratch) || real.iter().any(|each| inside(path, each)) {
        return Err(Raised::new(REFUSED));
    }
    Ok(found)
}

/// car-adv's `supervise::codex_home` here: asked of the request's runtime, believed only inside the scratch tree.
fn home(paths: &car_config::Paths) -> Result<String, Raised> {
    let Some(session) = crate::ops_proxy4b::current() else {
        return Err(Raised::new(REFUSED));
    };
    let answer = wire::ask(
        "world",
        vec![
            ("session", session),
            ("capability", text("prompt_queue")),
            ("seam", text("p4b2_home")),
            ("args", Value::Array(vec![text(&paths.home)])),
        ],
    )
    .map_err(|_| Raised::new(REFUSED))?;
    admit(field(&answer, "home"), &std::env::temp_dir(), &real_homes())
}

/// What advserve installs at its start (main).
pub fn install() {
    car_adv::engine::supervise::install_codex_home(Box::new(home));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let made = std::env::temp_dir().join(format!("car-advserve-home-{}", std::process::id()));
        std::fs::create_dir_all(made.join("codex")).expect("scratch");
        made
    }

    #[test]
    fn only_a_home_inside_the_scratch_tree_is_believed() {
        let root = scratch();
        let inner = root.join("codex");
        let real = vec![root.join("real").join(".codex")];
        let said = |path: &Path| Value::Str(path.to_string_lossy().as_ref().into());
        assert_eq!(
            admit(&said(&inner), &root, &real).ok(),
            Some(inner.to_string_lossy().into_owned())
        );
        // a home not made yet, under the scratch tree, is the test's too
        assert!(admit(&said(&inner.join("later")), &root, &real).is_ok());
        for refused in [
            // outside the scratch tree: this PC's
            said(&std::env::temp_dir().join("..").join("elsewhere")),
            said(&root.join("codex").join("..").join("..").join("up")),
            said(Path::new("C:\\")),
            // a real home, even where it lies inside the scratch tree
            said(&real[0]),
            said(&real[0].join("sessions")),
            // not a path
            Value::Null,
            Value::Bool(true),
            said(Path::new("")),
            said(Path::new("relative\\codex")),
        ] {
            let got = admit(&refused, &root, &real);
            assert_eq!(
                got.as_ref().map_err(|raised| raised.class.as_str()),
                Err(REFUSED),
                "{refused:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn this_pc_s_codex_home_is_never_believed() {
        for home in real_homes() {
            let said = Value::Str(home.to_string_lossy().as_ref().into());
            assert!(
                admit(&said, Path::new("C:\\"), &real_homes()).is_err(),
                "{home:?}"
            );
        }
    }

    #[test]
    fn with_no_request_nothing_is_asked_and_the_home_is_refused() {
        let root = std::env::temp_dir().join("car-advserve-no-request-unused");
        let home_text = root.to_string_lossy().into_owned();
        let paths = car_config::Paths::new(
            Some(&home_text),
            &home_text,
            &|_| None,
            car_config::Os::here(false, std::sync::Arc::new(crate::Links)),
        )
        .expect("scratch paths");
        assert_eq!(
            home(&paths).map_err(|raised| raised.class),
            Err(REFUSED.to_owned())
        );
    }

    #[test]
    fn the_asked_home_reaches_nothing_of_this_pc() {
        let source = include_str!("ops_proxy4b2.rs");
        let start = source.find("fn home(paths").expect("home");
        let end = start + source[start..].find("\n}\n").expect("its end");
        let body = &source[start..end];
        for reach in [
            "codex_home(",
            "inuse::home(",
            "CODEX_HOME",
            "car_config::codex",
            "std::env::var(",
            "read_dir(",
            "File::open(",
        ] {
            assert!(!body.contains(reach), "the asked home reaches {reach}");
        }
        assert!(
            body.contains("wire::ask(") && body.contains("admit("),
            "it asks the test and admits"
        );
    }
}
