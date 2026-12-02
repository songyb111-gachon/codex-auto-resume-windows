//! Seat nur (a reproducing review of nu-a, nu-b and nu-c before beta.2): NU8 (seat nu-c, `pairing::official_engine`'s
//! `package_signer`) - which codex.exe outside the official folder, NOT signed "OpenAI OpCo, LLC", is trusted.
//!
//! The stand-in is seat nu-c's own (`tests/nu8_package_signer.rs`, copied): every file a scratch file of this test, every
//! signer, package folder and environment value the stand-in's - nothing of this PC's packages or signatures is read.
//! The first test holds what must not change (v0.6.26's exact name first); the others FAIL where NU8 trusts more than
//! "the same publisher as the Codex app this person installed from the Store".

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use car_codex::errors::{Error, Result};
use car_codex::pairing::{self, OPENAI_SIGNER};
use car_codex::system::System;
use car_machine::json::Value;

const PUBLISHER: &str = "2p2nqsd0c76g0";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct World {
    program_files: String,
    roots: std::result::Result<Vec<String>, &'static str>,
    signers: HashMap<String, std::result::Result<String, Option<&'static str>>>,
    resolved: HashMap<String, String>,
    clock: f64,
    asked: Vec<String>,
    roots_asked: usize,
}

struct Stand(Mutex<World>);

impl Stand {
    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl System for Stand {
    fn env(&self, name: &str) -> Option<String> {
        name.eq_ignore_ascii_case("ProgramW6432")
            .then(|| self.world().program_files.clone())
    }
    fn processes_named(&self, _names: &[&str], _families: &[&str]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn resource_users(&self, _paths: &[String]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn process_identity(&self, _pid: &Value) -> Result<Value> {
        Err(Error::Os)
    }
    fn signer(&self, path: &str) -> std::result::Result<String, Option<&'static str>> {
        let mut world = self.world();
        world.asked.push(path.to_lowercase());
        world
            .signers
            .get(&path.to_lowercase())
            .cloned()
            .unwrap_or(Err(Some("unsigned")))
    }
    fn own_pid(&self) -> i64 {
        4242
    }
    fn monotonic(&self) -> f64 {
        self.world().clock
    }
    fn resolve(&self, text: &str) -> Option<String> {
        let world = self.world();
        Some(
            world
                .resolved
                .get(&text.to_lowercase())
                .cloned()
                .unwrap_or_else(|| text.to_owned()),
        )
    }
    fn restart_manager_available(&self) -> bool {
        false
    }
    fn package_roots(&self, _family: &str) -> Result<Vec<String>> {
        let mut world = self.world();
        world.roots_asked += 1;
        world.roots.clone().map_err(Error::Adapter)
    }
}

struct Scratch {
    root: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn file(path: &Path, bytes: &[u8]) -> String {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(path, bytes).expect("the file");
    text(path)
}

/// A scratch world: an engine outside the official folder, and one installed package whose main is a file.
fn world(name: &str) -> (Scratch, Stand, String, String, String) {
    let root =
        std::env::temp_dir().join(format!("car-v0627-nur-nu8-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let program_files = root.join("pf");
    let package = program_files
        .join("WindowsApps")
        .join(format!("OpenAI.Codex_26.1200.1.0_x64__{PUBLISHER}"));
    let main = file(&package.join("app").join("ChatGPT.exe"), b"main");
    let engine = file(&root.join("elsewhere").join("codex.exe"), b"engine");
    let stand = Stand(Mutex::new(World {
        program_files: text(&program_files),
        roots: Ok(vec![text(&package)]),
        signers: HashMap::new(),
        resolved: HashMap::new(),
        clock: 1000.0,
        asked: Vec::new(),
        roots_asked: 0,
    }));
    pairing::reset();
    (Scratch { root }, stand, text(&package), main, engine)
}

fn sign(stand: &Stand, path: &str, signer: std::result::Result<&str, Option<&'static str>>) {
    stand
        .world()
        .signers
        .insert(path.to_lowercase(), signer.map(str::to_owned));
}

fn official(stand: &Stand, engine: &str) -> (bool, String) {
    pairing::official_engine(stand, engine)
}

/// Holds (no finding): the exact OpenAI name is the first answer and asks nothing of any package; a resembling name on
/// the engine alone is the wrong signer.
#[test]
fn the_exact_openai_rule_is_first_and_unchanged() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    let (_scratch, stand, _package, main, engine) = world("exact");
    sign(&stand, &main, Ok("Someone Else"));
    sign(&stand, &engine, Ok(OPENAI_SIGNER));
    stand.world().roots = Err("package_query_failed");
    assert_eq!(
        official(&stand, &engine),
        (true, "openai_signature".to_owned())
    );
    assert_eq!(stand.world().roots_asked, 0);
    for near in [
        "OpenAI OpCo LLC",
        "OpenAI OpCo, LLC ",
        "openai opco, llc",
        "OpenAI OpCo, LLC.",
    ] {
        pairing::reset();
        stand.world().roots = Ok(Vec::new());
        sign(&stand, &engine, Ok(near));
        assert_eq!(
            official(&stand, &engine),
            (false, "wrong_signer".to_owned()),
            "{near}"
        );
    }
}

/// FINDING (NOTE): the trust NU8 adds rests on two things this process does not verify: that `WindowsApps` is the one
/// `ProgramW6432` names (an environment variable; `pairing::windows_apps`) and that every package `package_roots`
/// lists is a Store-installed one (car-platform `kernel::package_roots` asks `GetPackagesByPackageFamily`, which also
/// lists a developer-mode or sideloaded registration of the family). The installer already asks both
/// (build/rust_install/install.ps1:995-996: `SignatureKind -eq 'Store' -and -not $_.IsDevelopmentMode`). Here a
/// "package" in a folder outside the real Program Files, named by the environment, makes a codex.exe signed by anyone
/// with a trusted certificate official.
#[test]
#[ignore = "NUR-N1: fails today; run with --include-ignored"]
fn a_package_folder_named_only_by_the_environment_does_not_make_any_signer_official() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    let (_scratch, stand, _package, main, engine) = world("environment");
    // The stand-in's ProgramW6432 is a scratch folder (a per-user, writable one in the product's terms).
    sign(&stand, &main, Ok("Any Code Signing Customer Ltd"));
    sign(&stand, &engine, Ok("Any Code Signing Customer Ltd"));
    let program_files = stand.world().program_files.clone();
    assert!(
        !program_files
            .to_lowercase()
            .starts_with(r"c:\program files")
    );
    assert_eq!(
        official(&stand, &engine),
        (false, "wrong_signer".to_owned()),
        "trusted through a WindowsApps folder that only the environment names ({program_files})"
    );
}

/// FINDING (NOTE): the comparison is the certificate's subject common name only (car-platform `authenticode::signer`),
/// so whoever signs the app package's `app\ChatGPT.exe` becomes a trusted engine signer. Where that main carries a
/// platform signer (the measurement session's live look, seat nu-c's "For later seats", has not been made), every file
/// that signer ever signed and that is renamed codex.exe is official.
#[test]
#[ignore = "NUR-N2: fails today; run with --include-ignored"]
fn a_main_signed_by_a_platform_signer_does_not_make_that_signers_files_official() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    let (scratch, _stand, package, main, _engine) = world("platform");
    let renamed = file(
        &scratch.root.join("tools").join("codex.exe"),
        b"a renamed platform tool",
    );
    let stand = Stand(Mutex::new(World {
        program_files: text(&scratch.root.join("pf")),
        roots: Ok(vec![package]),
        signers: HashMap::new(),
        resolved: HashMap::new(),
        clock: 1000.0,
        asked: Vec::new(),
        roots_asked: 0,
    }));
    sign(&stand, &main, Ok("Microsoft Corporation"));
    sign(&stand, &renamed, Ok("Microsoft Corporation"));
    assert_eq!(
        official(&stand, &renamed),
        (false, "wrong_signer".to_owned()),
        "a renamed file of the main's signer is an official Codex engine"
    );
}
