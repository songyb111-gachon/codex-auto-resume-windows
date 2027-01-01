//! The answers an installation takes in its own process are the ones its archive's core gives when it is started.

use std::ffi::OsString;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use car_bin::questions::answer;
use car_deploy::cores::Asked;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Scratch {
    fn new(name: &str) -> Self {
        let root = car_platform::setup::temp()
            .join(format!("car-questions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in [r"archive\payload\app\bin", "home", "local"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::copy(env!("CARGO_BIN_EXE_codex-auto-resume"), Self::core(&root)).unwrap();
        Self(root)
    }
    fn core(root: &Path) -> PathBuf {
        root.join(r"archive\payload\app\bin\codex-auto-resume.exe")
    }
    fn environment(&self) -> Vec<(OsString, OsString)> {
        let own = [
            ("CODEX_AUTO_RESUME_PLUGIN_HOME", self.0.join("home")),
            ("USERPROFILE", self.0.clone()),
            ("LOCALAPPDATA", self.0.join("local")),
            ("APPDATA", self.0.join("local")),
            ("CODEX_AUTO_RESUME_SETUP_ENGLISH", "1".into()),
        ];
        std::env::vars_os()
            .filter(|(name, _)| !own.iter().any(|(each, _)| name.eq_ignore_ascii_case(each)))
            .chain(
                own.iter()
                    .map(|(name, value)| ((*name).into(), value.clone().into())),
            )
            .collect()
    }
    fn both(&self, words: &[&str]) -> [(i32, String); 2] {
        let environment = self.environment();
        let started = std::process::Command::new(Self::core(&self.0))
            .args(words)
            .env_clear()
            .envs(environment.iter().map(|(name, value)| (name, value)))
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        let here = answer(&Asked {
            app: &self.0.join(r"archive\payload\app"),
            home: None,
            words: &words,
            environment: &environment,
        })
        .unwrap();
        [
            (
                started.status.code().unwrap(),
                String::from_utf8_lossy(&started.stdout).into_owned(),
            ),
            (here.code, here.out),
        ]
    }
}

#[test]
fn the_answers_are_the_cores_own() {
    let s = Scratch::new("same");
    let engine = s.0.join("codex.exe");
    std::fs::write(&engine, b"no engine").unwrap();
    let engine = engine.to_str().unwrap();
    let [started, here] = s.both(&["verify-home"]);
    assert_eq!((started.0, &started), (1, &here));
    assert!(here.1.starts_with("not-owned"), "{here:?}");
    std::fs::write(
        s.0.join(r"home\.owned-by-codex-auto-resume"),
        "Created by codex-auto-resume.\n",
    )
    .unwrap();
    for (words, code) in [
        (&["verify-home"][..], 0),
        (&["claim-home"], 0),
        (&["watcher-running"], 1),
        (&["stop"], 0),
        (&["engine-trusted", engine], 1),
        (&["engine-trusted"], 2),
    ] {
        let [started, here] = s.both(words);
        assert_eq!(here.0, code, "{words:?} {here:?}");
        if words == ["watcher-running"] {
            // Its line is for a person, in the language of whoever is asked. Only its code is an answer.
            assert_eq!(started.0, code);
        } else {
            assert_eq!(started, here, "{words:?}");
        }
    }
}

/// Another edition's part is not in the setup program, and what writes a state for another version is its core's work.
#[test]
fn what_needs_the_program_is_left_to_it() {
    for words in [
        &["enter-edition", "standard"][..],
        &["prepare-change", "edition"],
        &["prepare-change", "schema5"],
        &["downgrade-state", "--to", "4", "--stop-watcher"],
        &["setup"],
        &["uninstall"],
        &[],
    ] {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        let asked = Asked {
            app: Path::new(r"C:\no\such\app"),
            home: None,
            words: &words,
            environment: &[],
        };
        assert!(answer(&asked).is_none(), "{words:?}");
    }
}
