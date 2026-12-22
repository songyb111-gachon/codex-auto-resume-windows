//! `plugin_setup`'s commands where something is in the way: a folder that is somebody's is not claimed, a switch that
//! was not made is not said to be, and an edition that could not be entered starts nothing (REV-INST-1, WCORE-1,
//! REV-INST-3, and `enter-edition` for REV-INST-2). In process on tests/twin_machine's host, outside and private
//! registry, as twin_cli.rs runs the command line.

mod twin_machine;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use car_bin::cli::{Io, Machine};
use twin_machine::{Knobs, Recording, fresh, guards, machine, registry};

fn held() -> std::sync::MutexGuard<'static, ()> {
    twin_machine::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A machine whose runtime home is `home`.
fn on(host: &Arc<Knobs>, home: &Path, factory: car_watcher::api::Factory) -> Machine {
    let home = home.to_string_lossy().into_owned();
    machine(
        Arc::clone(host),
        Recording::new(),
        factory,
        &[
            (car_bin::setup::ENV_RUNTIME_HOME, &home),
            (car_bin::setup::ENV_ENGLISH, "1"),
        ],
    )
}

/// `codex-auto-resume <words>` as the installer and the skill start it: (code, stdout, stderr).
fn asked(machine: &Machine, words: &[&str]) -> (i32, String, String) {
    let all: Vec<String> = words.iter().map(|each| (*each).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = {
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            silent: false,
        };
        car_bin::roles::dispatch(machine, &[], &all, &mut io, &mut std::io::empty())
    };
    (
        code,
        String::from_utf8_lossy(&out).replace("\r\n", "\n"),
        String::from_utf8_lossy(&err).replace("\r\n", "\n"),
    )
}

/// What an installation has where `setup` looks for one, and nothing that could run.
fn laid_out(place: &Path, name: &str) -> PathBuf {
    let home = fresh(place, name);
    for file in [
        "runtime/python.exe",
        "runtime/pythonw.exe",
        "app/bin/CodexAutoResume.exe",
        "app/src/codex_auto_resume/__init__.py",
    ] {
        let file = home.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"").unwrap();
    }
    home
}

#[test]
fn a_folder_with_somebodys_app_in_it_is_not_claimed_however_it_is_spelled() {
    let _one = held();
    let place = guards("refusals");
    let host = Knobs::new();
    for name in ["app", "App", "Runtime", "runtimes", "Accounts", "LOGS"] {
        let home = fresh(&place, "claimed");
        let theirs = home.join(name).join("notes.txt");
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, b"somebody's").unwrap();
        let (code, out, _) = asked(&on(&host, &home, car_watcher::api::null), &["claim-home"]);
        assert_eq!(code, 1, "{name}: {out}");
        assert!(out.starts_with("not-owned\n"), "{name}: {out}");
        assert!(out.ends_with(&format!("\n{name}\n")), "{name}: {out}");
        assert!(!home.join(".owned-by-codex-auto-resume").exists(), "{name}");
    }
    // A folder with files of somebody's that no installation touches is claimed, as before.
    let home = fresh(&place, "claimed");
    std::fs::write(home.join("notes.txt"), b"somebody's").unwrap();
    let (code, out, _) = asked(&on(&host, &home, car_watcher::api::null), &["claim-home"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("claimed\n"), "{out}");
}
