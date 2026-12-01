//! car-bin's `SystemOutside`, in process, on the seams seat coreport2 handed in (the reference's answer for each is
//! tests/rustdiff/diffs_coreport2.py's). One test in a file of its own: it sets this process's environment first -
//! the real-engine guard (CAR_NO_REAL_ENGINE: this PC's Codex app and engine are left out of every process list), a
//! private registry (CAR_NO_REAL_REGISTRY, put in place before anything reads it), the toast, launch and power guards,
//! scratch homes, and the engine's path at a missing file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use car_bin::cli::{Io, Machine};
use car_bin::seam::{Outside, SystemOutside};
use car_control::host::Host;

fn project_root() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository")
        .to_string_lossy()
        .into_owned()
}

/// `codex-auto-resume <words>` in process, as car-core-stub runs it: (code, stdout, stderr).
fn cli(words: &[&str]) -> (i32, String, String) {
    let root = project_root();
    let host: Arc<dyn Host> = Arc::new(car_control::host::SystemHost::new(&root));
    let machine = Machine {
        host,
        outside: Arc::new(SystemOutside),
        project_root: root,
        env: Arc::new(|name: &str| std::env::var(name).ok()),
        plugs: car_bin::cli::Plugs::null(),
    };
    let words: Vec<String> = words.iter().map(|each| (*each).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = {
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            silent: false,
        };
        match car_bin::argparse::parse_args(
            car_bin::parsers_gen::PARSERS,
            car_bin::parsers_gen::CLI,
            &words,
        ) {
            Ok(args) => car_bin::cli::run(&machine, &args, &mut io),
            Err(exit) => car_bin::roles::shown(exit, &mut io),
        }
    };
    (
        code,
        String::from_utf8_lossy(&out).replace("\r\n", "\n"),
        String::from_utf8_lossy(&err).replace("\r\n", "\n"),
    )
}

/// `codex-auto-resume engine-trusted <words>` in process: its exit code.
fn trusted(words: &[&str]) -> i32 {
    let root = project_root();
    let machine = Machine {
        host: Arc::new(car_control::host::SystemHost::new(&root)),
        outside: Arc::new(SystemOutside),
        project_root: root,
        env: Arc::new(|name: &str| std::env::var(name).ok()),
        plugs: car_bin::cli::Plugs::null(),
    };
    let words: Vec<String> = words.iter().map(|each| (*each).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        silent: false,
    };
    car_bin::roles::engine_trusted(&machine, &words, &mut io, &mut std::io::empty())
}

fn scratch() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("car-coreport2-seams-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_command_line_s_outside_answers_as_v0_6_26_does() {
    let place = scratch();
    let codex_home = place.join("codex");
    std::fs::create_dir_all(&codex_home).unwrap();
    // SAFETY: this file's one test, before anything else runs; nothing else reads the environment meanwhile.
    unsafe {
        std::env::set_var("CAR_NO_REAL_ENGINE", "1");
        std::env::set_var("CAR_NO_REAL_IPC", "1");
        std::env::set_var("CAR_NO_POWER_ACTION", "1");
        std::env::set_var("CAR_NO_REAL_POWER", place.join("power.txt"));
        std::env::set_var("CAR_NO_REAL_LAUNCH", place.join("launches.txt"));
        std::env::set_var("CAR_NO_REAL_TOAST", place.join("toasts.txt"));
        std::env::set_var("CAR_NO_REAL_REGISTRY", place.join("registry"));
        std::env::set_var(
            "CODEX_AUTO_RESUME_CODEX_EXE",
            place.join("no-codex").join("codex.exe"),
        );
        for name in ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "HOME"] {
            std::env::set_var(name, &place);
        }
        std::env::set_var("CODEX_HOME", &codex_home);
        std::env::set_var("CODEX_AUTO_RESUME_HOME", place.join("home"));
    }
    assert_eq!(car_platform::registry::private_for_this_process(), Ok(true));
    let outside = SystemOutside;
    let home = place.join("home");
    let home_text = home.to_string_lossy().into_owned();
    let codex_text = codex_home.to_string_lossy().into_owned();
    let doctor = || {
        cli(&[
            "--home",
            &home_text,
            "--quiet",
            "--codex-home",
            &codex_text,
            "doctor",
        ])
    };

    // (b) `app_running_now()`: this PC's app is left out under the guard, so it reads closed - never "cannot tell".
    assert_eq!(outside.app_running_now(), Some(false));
    // ... and a doctor with no engine says the engine waits for the closed app, never "codex.exe : FAIL".
    let (_, said, _) = doctor();
    assert!(
        said.contains("codex.exe        : not found while the ChatGPT app is closed (not a problem: it is looked for again when the app opens)\n"),
        "{said}"
    );

    // (c) `resource_users(path)`: the Restart Manager answers for a lock file nobody holds, and a doctor whose Codex
    // home has the coordination lock says so.
    let lock = codex_home.join("thread-writer-locks");
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(lock.join(".coordination.lock"), b"").unwrap();
    assert_eq!(
        outside.resource_users(&lock.join(".coordination.lock")),
        None
    );
    let (_, said, _) = doctor();
    assert!(
        said.contains(
            "restart manager  : ok
"
        ),
        "{said}"
    );

    // (d) `app.source().latest_failures(now - 60)`: read, not refused as unported. A Codex home with no state database
    // at all is v0.6.26's SourceError (only a state database holding no conversation makes it HistoryNotYet; the
    // diff's HistoryDiff has that home and a readable one).
    let (_, said, _) = doctor();
    assert!(
        said.contains(
            "local history    : FAIL (SourceError)
"
        ),
        "{said}"
    );

    // (e) `official_engine(path)` and `engine-trusted PATH` (install.ps1, #58): answered, never "cannot tell". Trusted
    // (0) only by OpenAI's signature: a file at the official location is official but not trusted this way (1), as
    // install.ps1's probe `official_engine(p) == (True, 'openai_signature')` answers.
    let missing = place.join("nothing").join("codex.exe");
    assert_eq!(
        outside.official_engine(&missing),
        Some((false, "engine_unreadable".to_owned()))
    );
    let official = place
        .join("OpenAI")
        .join("Codex")
        .join("bin")
        .join("abcdef0123456789");
    std::fs::create_dir_all(&official).unwrap();
    std::fs::write(official.join("codex.exe"), b"MZ").unwrap();
    assert_eq!(
        outside.official_engine(&official.join("codex.exe")),
        Some((true, "official_location".to_owned()))
    );
    let unsigned = place.join("unsigned.exe");
    std::fs::write(&unsigned, b"MZ not signed").unwrap();
    let (found, why) = outside.official_engine(&unsigned).expect("answered");
    assert!(!found, "{why}");
    for path in [&missing, &official.join("codex.exe"), &unsigned] {
        assert_eq!(trusted(&[&path.to_string_lossy()]), 1, "{}", path.display());
    }
    assert_eq!(trusted(&[]), 2);

    let _ = std::fs::remove_dir_all(&place);
}
