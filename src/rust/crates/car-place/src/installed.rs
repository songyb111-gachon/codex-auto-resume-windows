//! What an installation asks of its archive's core, asked of the installed one: no program of the archive starts before it
//! stands in its place. Both are of one edition, and the home is named in the variables, so the answer is the same.

use std::path::{Path, PathBuf};

use car_deploy::cores::{Asked, Reply};
use car_deploy::event::CORE_ANSWER_LIMIT;
use car_deploy::forward::app_version as version;
use car_platform::job::run_tree;
use car_platform::spawn::{Spawn, Stream};

use crate::HOME;

/// What another version may answer. The rest sets an installation up or changes its state: that is for the new core alone,
/// in its place.
const QUESTIONS: [&str; 6] = [
    "claim-home",
    "verify-home",
    "watcher-running",
    "stop",
    "engine-trusted",
    "setup-answers",
];

/// Always an answer, so that the archive's own core is never started for one. A core that does not start, or is not done
/// within the time a core has, ended without a word.
pub fn answer(asked: &Asked<'_>) -> Option<Reply> {
    let ours = asked
        .words
        .first()
        .is_some_and(|word| QUESTIONS.contains(&word.as_str()));
    let reply = ours.then(|| started(asked)).flatten();
    Some(reply.unwrap_or_else(Reply::failed))
}

fn started(asked: &Asked<'_>) -> Option<Reply> {
    let home = asked.home?;
    let core = core(home, asked.app)?;
    let mut environment: Vec<_> = asked
        .environment
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case(HOME))
        .cloned()
        .collect();
    environment.push((HOME.into(), home.into()));
    let words = [core.to_str()?].into_iter().map(str::to_owned);
    let question = Spawn::new(words.chain(asked.words.iter().cloned()))
        .with_env(environment)
        .with_cwd(home)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let output = run_tree(&question, CORE_ANSWER_LIMIT).ok()??;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Some(Reply {
        code: output.status.code()?,
        out: text(&output.stdout),
        errors: text(&output.stderr),
    })
}

/// The core of the version that was there before this run. While the archive's version, or a part of it, stands in `app`,
/// that is the one moved aside; the new one may be just what this PC does not run. Where nothing is aside any more, the one
/// in `app` has been accepted.
fn core(home: &Path, archive: &Path) -> Option<PathBuf> {
    let app = home.join("app");
    let old = version(&app).is_some_and(|there| version(archive).is_some_and(|new| new != there));
    let whole =
        |app: &Path| Some(app.join(r"bin\codex-auto-resume.exe")).filter(|core| core.is_file());
    whole(&app)
        .filter(|_| old)
        .or_else(|| aside(home).as_deref().and_then(whole))
        .or_else(|| whole(&app))
}

/// The newest `app.old-<stamp>` in `home`.
fn aside(home: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(home).ok()?.flatten();
    let stamped = entries.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let stamp = name.strip_prefix("app.old-")?;
        let digits = !stamp.is_empty() && stamp.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| entry.path())
    });
    stamped.max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;

    struct Pc(PathBuf);
    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Pc {
        fn new(name: &str) -> Self {
            let root = car_platform::setup::temp()
                .join(format!("car-place-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let pc = Self(root);
            pc.version(r"home\app", "0.6.31", true);
            pc.version("archive", "0.6.32", true);
            pc
        }
        /// Its core starts, or is no program.
        fn version(&self, app: &str, version: &str, runs: bool) {
            let app = self.0.join(app);
            for folder in ["bin", ".codex-plugin"] {
                fs::create_dir_all(app.join(folder)).unwrap();
            }
            let manifest = format!("{{\"version\": \"{version}\"}}");
            fs::write(app.join(".codex-plugin").join("plugin.json"), manifest).unwrap();
            let core = app.join("bin").join("codex-auto-resume.exe");
            let shell =
                Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            if runs {
                fs::copy(shell, core).unwrap();
            } else {
                fs::write(core, "not a program").unwrap();
            }
        }
        fn moved(&self, from: &str, to: &str) {
            fs::rename(self.0.join("home").join(from), self.0.join("home").join(to)).unwrap();
        }
        /// Which version was asked, by where it stands: the folder above its `bin`.
        fn stands(&self) -> Option<String> {
            let core = core(&self.0.join("home"), &self.0.join("archive"))?;
            let app = core.parent()?.parent()?;
            Some(app.file_name()?.to_str()?.to_owned())
        }
        fn asked<T>(&self, words: &[&str], of: impl Fn(&Asked<'_>) -> T) -> T {
            let environment: Vec<(OsString, OsString)> = std::env::vars_os()
                .filter(|(name, _)| !name.eq_ignore_ascii_case(HOME))
                .chain([("codex_auto_resume_plugin_home".into(), "another".into())])
                .collect();
            of(&Asked {
                app: &self.0.join("archive"),
                home: Some(&self.0.join("home")),
                words: &words
                    .iter()
                    .map(|word| (*word).to_owned())
                    .collect::<Vec<_>>(),
                environment: &environment,
            })
        }
        /// The home the asked core was started for.
        fn told(&self) -> Option<String> {
            let words = ["/d", "/c", "echo", "%CODEX_AUTO_RESUME_PLUGIN_HOME%"];
            let reply = self.asked(&words, started)?;
            (reply.code == 0).then(|| reply.out.trim().to_owned())
        }
    }

    #[test]
    fn the_installed_core_answers_with_the_home_it_is_asked_about() {
        let pc = Pc::new("asked");
        assert_eq!(pc.told().as_deref(), pc.0.join("home").to_str());
    }

    #[test]
    fn a_new_version_that_is_not_accepted_yet_is_never_asked() {
        let pc = Pc::new("aside");
        assert_eq!(pc.stands().as_deref(), Some("app"));
        // What an earlier run could not take away is not the version that was here.
        pc.version(r"home\app.old-20260101000000", "0.6.30", true);
        pc.version(r"home\app.old-20270101000000x", "0.6.30", true);
        assert_eq!(pc.stands().as_deref(), Some("app"));
        // Cut while the old one is aside and nothing, a part, or all of the new one is there.
        pc.moved("app", "app.old-20270101000000");
        assert_eq!(pc.stands().as_deref(), Some("app.old-20270101000000"));
        fs::create_dir_all(pc.0.join(r"home\app\bin")).unwrap();
        fs::write(pc.0.join(r"home\app\bin\codex-auto-resume.exe"), "a part").unwrap();
        assert_eq!(pc.stands().as_deref(), Some("app.old-20270101000000"));
        pc.version(r"home\app", "0.6.32", false);
        assert_eq!(pc.stands().as_deref(), Some("app.old-20270101000000"));
        assert!(pc.told().is_some());
        // The old one does not start either: nobody knows, and the archive's own is not asked instead.
        pc.version(r"home\app.old-20270101000000", "0.6.31", false);
        assert!(pc.told().is_none());
        let reply = pc.asked(&["watcher-running"], answer).unwrap();
        assert_eq!((reply.code, reply.out.as_str()), (1, ""));
        // Put back.
        fs::remove_dir_all(pc.0.join(r"home\app")).unwrap();
        pc.moved("app.old-20270101000000", "app");
        assert_eq!(pc.stands().as_deref(), Some("app"));
    }
    /// The shell takes any word, and says its version where it takes none of ours.
    #[test]
    fn what_changes_an_installation_is_asked_of_nobody() {
        let pc = Pc::new("words");
        for word in QUESTIONS {
            assert_ne!(pc.asked(&[word], answer).unwrap().out, "", "{word}");
        }
        for word in ["setup", "uninstall", "prepare-change", "downgrade-state"] {
            let reply = pc.asked(&[word], answer).unwrap();
            assert_eq!((reply.code, reply.out.as_str()), (1, ""), "{word}");
        }
    }
}
