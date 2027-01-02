//! What is asked before an installation starts, and handed on: the home's claim, and whether this PC runs the new core at
//! all, in one deliberate start of that core by the program that installs - not by PowerShell out of a temporary folder,
//! which security programs take for an attack (issue #80).
//!
//! The question is the archive's own core's `setup-answers` (car-bin's roles): Codex first, as install.ps1 looks for it,
//! and then `claim-home`, so the rule stays in one place, and a core that a security program stops is found out here,
//! before a file of the installation has moved. A block ends the run with the sentence install.ps1 says
//! ([`start_refusal`], [`no_answer`]). An answer goes on in two variables ([`CLAIMED_HOME`], [`CLAIMED_CORE`]), which
//! install.ps1 believes only where its own look agrees (Get-SetupClaim) and only for this program's own run: a third,
//! [`CLAIMED_TOKEN`], must be what this program wrote beside the home's marker ([`TOKEN_FILE`]), which install.ps1 takes
//! away whatever it finds - so a pair a person's shell or a bootstrap inherited is never an answer. Everything else - no
//! Codex, a Codex without plugins, a home that is not ours, an answer that is not one - hands nothing on, and install.ps1
//! asks and refuses at its own places and in its own words, as it does for every run without this program.
//!
//! What is found about Codex is NOT handed on - it would choose which `codex.exe` runs, and a variable must not:
//! install.ps1 finds the engine itself, and asks the installed core whether the Store package's is OpenAI's, once the
//! files are in place.
//!
//! Two programs ask: the archive's own setup program and the one-file Setup, each in its own process. The one-file Setup
//! once started the archive's setup program for it, a second setup program out of the temporary folder.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use crate::job::run_tree_until;
use crate::spawn::{Spawn, SpawnError, Stream};

const CORE: &str = "codex-auto-resume.exe";
const EXIT_OK: i32 = 0;

/// The installation root the new core said is ours (`claim-home`'s second line).
pub const CLAIMED_HOME: &str = "CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME";
/// The program that said so, by its full path: the archive's own core, which has started and answered on this PC.
pub const CLAIMED_CORE: &str = "CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE";
/// This run's token: 32 random hexadecimal digits, also written to [`TOKEN_FILE`] in the home.
pub const CLAIMED_TOKEN: &str = "CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN";
/// Beside the home's marker; install.ps1 reads it once and removes it, whatever the variables say.
pub const TOKEN_FILE: &str = ".setup-claim";
/// How long the core may take to answer, the minute it gives `codex plugin --help` within it. Past it nothing is handed
/// on, and install.ps1 asks as it always did.
const ANSWER_LIMIT: Duration = Duration::from_secs(180);

/// Whether `name` is one of the two variables an answer goes on in: never passed on from outside.
pub fn is_answer(name: &str) -> bool {
    [CLAIMED_HOME, CLAIMED_CORE, CLAIMED_TOKEN]
        .iter()
        .any(|each| name.eq_ignore_ascii_case(each))
}

/// What [`Question::ask`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answers {
    /// The new core ran and the home is ours: the three variables' values.
    Claimed {
        home: String,
        core: String,
        token: String,
    },
    /// Nothing to hand on: install.ps1 asks for itself.
    Unasked,
    /// The new core did not run: these lines, and the run ends with nothing changed.
    Blocked(Vec<String>),
}

impl Answers {
    /// The variables for install.ps1, or the lines that end the run.
    pub fn handed(self) -> Result<Vec<(OsString, OsString)>, Vec<String>> {
        match self {
            Answers::Claimed { home, core, token } => Ok(vec![
                (CLAIMED_HOME.into(), home.into()),
                (CLAIMED_CORE.into(), core.into()),
                (CLAIMED_TOKEN.into(), token.into()),
            ]),
            Answers::Unasked => Ok(Vec::new()),
            Answers::Blocked(lines) => Err(lines),
        }
    }
}

/// What the watcher runs from, beside the core in app\bin: its host, which the sign-in entry starts, and the library it
/// loads (install.ps1's Get-MissingWatcherFile, #81). The core answers every command without them, so an installation that
/// lacks one was told only that its watcher could not be seen running.
const WATCHER_FILES: [&str; 2] = ["CodexAutoResume.exe", "car_core.dll"];

/// The questions, for the archive at `root` and the installation home `home` (install.ps1's own reading of it).
pub struct Question<'a> {
    pub root: &'a Path,
    pub home: Option<&'a Path>,
    /// Over an installation: whose the home is and whether the core runs, but nothing is claimed.
    pub update: bool,
    /// The core's environment, where it is not this program's own.
    pub env: Option<Vec<(OsString, OsString)>>,
    /// The core answered without a start of it, where the caller can: its code and its lines.
    pub here: Option<&'a Here<'a>>,
}
/// The core's word in, its code and what it says out; `None` where it has to be started after all.
pub type Here<'a> = dyn Fn(&str) -> Option<(i32, String)> + 'a;

impl Question<'_> {
    /// `stopped` gives the question up, as its time does: the core ends, and nothing is handed on.
    pub fn ask(self, stopped: &dyn Fn() -> bool) -> Answers {
        let bin = self.root.join("payload").join("app").join("bin");
        let core = bin.join(CORE);
        // Another installation holds the lock: install.ps1 says so, and nothing is claimed beside it.
        if !core.is_file() || crate::homelock::install_in_progress() {
            return Answers::Unasked;
        }
        let installed = self.home.is_some_and(|home| home.join("app").exists());
        let there = standing(self.home);
        // Before the claim: a home is not made for an archive that cannot watch.
        if let Some(why) = watcher_file_refusal(&bin) {
            return Answers::Blocked(refusal(&why, &there));
        }
        claim(self, &core.to_string_lossy(), installed, &there, stopped)
    }
}

/// Exercise the new core even on update, but never create a removed home before the locked check.
fn claim(
    question: Question<'_>,
    core: &str,
    installed: bool,
    there: &[&str],
    stopped: &dyn Fn() -> bool,
) -> Answers {
    let query = if question.update {
        "verify-home"
    } else {
        "setup-answers"
    };
    if let Some((code, said)) = question.here.and_then(|here| here(query)) {
        return heard(
            question.update,
            core,
            installed,
            there,
            code,
            &said,
            stopped,
        );
    }
    let mut spawn = Spawn::new([core, query])
        .with_cwd(question.root)
        .with_streams(Stream::Null, Stream::Piped, Stream::Null);
    if let Some(env) = question.env {
        spawn = spawn.with_env(env);
    }
    let output = match run_tree_until(&spawn, ANSWER_LIMIT, stopped) {
        Ok(Some(output)) => output,
        Ok(None) => return Answers::Unasked,
        Err(SpawnError::Os(error)) => {
            let code = match error.raw_os_error() {
                None if error.kind() == std::io::ErrorKind::NotFound => Some(2),
                code => code,
            };
            return Answers::Blocked(refusal(&start_refusal(core, code), there));
        }
        Err(SpawnError::Timeout) => return Answers::Unasked,
    };
    let code = output.status.code().unwrap_or(1);
    let said = String::from_utf8_lossy(&output.stdout);
    heard(
        question.update,
        core,
        installed,
        there,
        code,
        &said,
        stopped,
    )
}

/// What the core said, made into what is handed on.
fn heard(
    update: bool,
    core: &str,
    installed: bool,
    there: &[&str],
    code: i32,
    said: &str,
    stopped: &dyn Fn() -> bool,
) -> Answers {
    let lines: Vec<&str> = said.lines().collect();
    if code != EXIT_OK && lines.len() < 2 {
        return Answers::Blocked(refusal(&no_answer(core, code), there));
    }
    if stopped() || update && !installed {
        return Answers::Unasked;
    }
    match lines[..] {
        ["owned" | "claimed", home] if code == EXIT_OK && !home.is_empty() => {
            // The token beside the marker: where it cannot be written, there is no answer, and install.ps1 asks itself.
            let Ok(token) = crate::random::token_hex(16) else {
                return Answers::Unasked;
            };
            if std::fs::write(Path::new(home).join(TOKEN_FILE), &token).is_err() {
                return Answers::Unasked;
            }
            Answers::Claimed {
                home: home.to_owned(),
                core: core.to_owned(),
                token,
            }
        }
        // No Codex, not ours, or words this program does not know: install.ps1 asks, and refuses where it always did.
        _ => Answers::Unasked,
    }
}

fn leaf(program: &str) -> &str {
    program.rsplit(['\\', '/']).next().unwrap_or(program)
}

/// Why `program` did not start, as install.ps1's Get-StartRefusal says it - the one text of tests/data/start_refusals.json,
/// which install.ps1, the bootstrap and the window are held to as well. `code` is Windows' own error; none is a start
/// that failed without one. "A security program" is certain only where Windows says so.
pub fn start_refusal(program: &str, code: Option<i32>) -> String {
    let name = leaf(program);
    match code {
        Some(code @ (225 | 226)) => {
            format!(
                "A security program on this PC stopped or removed {name} (Windows error {code})."
            )
        }
        Some(code @ (1260 | 4551)) => format!(
            "A security program on this PC, or a policy set on it, stopped or removed {name} (Windows error {code})."
        ),
        other => {
            let why = match other {
                Some(2 | 3) => "the file was there and is gone.".to_owned(),
                Some(5) => "Windows did not allow it to start (access denied).".to_owned(),
                None | Some(0) => "Windows could not start it.".to_owned(),
                Some(code) => format!("Windows could not start it (error {code})."),
            };
            may_have(name, &why)
        }
    }
}

/// A program that started and ended before it said a word of its answer (Get-NoAnswer).
pub fn no_answer(program: &str, code: i32) -> String {
    may_have(
        leaf(program),
        &format!("it ended without an answer (exit code {code})."),
    )
}

/// Why the archive's `bin` cannot give a watcher - a file of its is not there, empty, a folder or a link - or none
/// (Write-MissingWatcherFile's sentence).
fn watcher_file_refusal(bin: &Path) -> Option<String> {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    let whole = |name: &&str| {
        std::fs::symlink_metadata(bin.join(name)).is_ok_and(|found| {
            found.is_file() && found.len() > 0 && found.file_attributes() & REPARSE_POINT == 0
        })
    };
    let name = WATCHER_FILES.iter().find(|name| !whole(name))?;
    Some(may_have(
        name,
        "this installer came with it, and it is missing or not a whole file.",
    ))
}

fn may_have(name: &str, why: &str) -> String {
    format!("A security program on this PC may have stopped or removed {name}: {why}")
}

/// What is true of `home` for a run that ends before it did anything. An installation that was cut short has left its
/// record there: its watcher is off, and where the version before stands aside another one is in its place.
pub fn standing(home: Option<&Path>) -> Vec<&'static str> {
    let Some(home) = home.filter(|home| UNFINISHED.iter().any(|name| home.join(name).is_file()))
    else {
        return vec![match home.is_some_and(|home| home.join("app").exists()) {
            true => "Nothing was changed: the version installed here is as it was and goes on.",
            false => "Nothing was installed or changed.",
        }];
    };
    let moved = std::fs::read_dir(home).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            let stamp = name.to_str().and_then(|name| name.strip_prefix("app.old-"));
            stamp.is_some_and(|s| s.len() == 14 && s.bytes().all(|b| b.is_ascii_digit()))
        })
    });
    let replaced =
        "The installed version had already been replaced, so nothing is being recovered now.";
    let again =
        "Your settings and pending recoveries were kept. Run this installer again to finish it.";
    moved
        .then_some(replaced)
        .into_iter()
        .chain([again])
        .collect()
}

/// What an installation writes before it changes anything, and takes away at its end (car-deploy's PHASE and JOURNAL).
const UNFINISHED: [&str; 2] = [
    ".codex-auto-resume-deploy",
    ".codex-auto-resume-install-journal.json",
];

/// Write-StartRefusal's lines: the sentence, what it means here - nothing has moved yet - and where to read more.
fn refusal(why: &str, there: &[&str]) -> Vec<String> {
    let mut lines = vec![format!("  [x]  {why}")];
    lines.extend(there.iter().map(|line| format!("       {line}")));
    lines.extend([
        "       Nothing we build is signed, which some security programs take as a reason to stop it. Read more under"
            .to_owned(),
        "       \"Code signing\" in docs/VERIFY.md: https://github.com/songyb111-gachon/codex-auto-resume-windows/blob/main/docs/VERIFY.md#code-signing"
            .to_owned(),
    ]);
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_run_that_did_nothing_says_what_a_cut_before_it_has_left() {
        let home = std::env::temp_dir().join(format!("car-answers-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let said = |last: &str| {
            let there = super::standing(Some(&home));
            assert!(there.last().unwrap().ends_with(last), "{there:?}");
            there.len()
        };
        assert_eq!(said("Nothing was installed or changed."), 1);
        std::fs::create_dir_all(home.join("app")).expect("a scratch folder");
        // What an update has left to be swept is no cut.
        std::fs::create_dir(home.join("app.old-20261222101500")).expect("an aside");
        assert_eq!(said("is as it was and goes on."), 1);
        for name in super::UNFINISHED {
            std::fs::write(home.join(name), "").expect("a record");
            assert_eq!(said("Run this installer again to finish it."), 2, "{name}");
            std::fs::remove_file(home.join(name)).expect("the record");
        }
        std::fs::remove_dir(home.join("app.old-20261222101500")).expect("the aside");
        std::fs::write(home.join(super::UNFINISHED[0]), "").expect("a record");
        assert_eq!(said("Run this installer again to finish it."), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// A core given up on at the time limit ends with everything it started. The
    /// stand-in is a hidden cmd.exe that starts a child holding a file open and then waits far past the limit: once the
    /// limit has passed, nothing holds the file. Killing the one process left that child running (the file stayed held).
    #[test]
    fn a_core_given_up_on_ends_with_everything_it_started() {
        let folder = std::env::temp_dir().join(format!("car-answers-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let held = folder.join("held.txt");
        // Each word its own argument, so `start /b`, `>` and `&` reach cmd.exe as they are: a background ping whose output
        // goes to the file (it holds it open), and a foreground one that waits.
        let held_text = held.to_string_lossy().into_owned();
        let words = [
            "cmd.exe",
            "/d",
            "/c",
            "start",
            "/b",
            "ping",
            "-n",
            "120",
            "127.0.0.1",
            ">",
            &held_text,
            "&",
            "ping",
            "-n",
            "120",
            "127.0.0.1",
            ">",
            "nul",
        ];
        let spawn = super::Spawn::new(words).with_cwd(&folder).with_streams(
            super::Stream::Null,
            super::Stream::Piped,
            super::Stream::Null,
        );
        let given = std::time::Instant::now();
        let ran = super::run_tree_until(&spawn, super::Duration::from_secs(90), &|| held.is_file())
            .expect("cmd.exe starts");
        assert!(ran.is_none(), "it was given up on");
        assert!(
            given.elapsed() < super::Duration::from_secs(90),
            "given up on before its limit"
        );
        assert!(held.is_file(), "the child had started");
        // Windows lets go of an ended process's files a moment after it ends.
        let free = (0..100).any(|_| {
            let gone = std::fs::remove_file(&held).is_ok();
            if !gone {
                std::thread::sleep(super::Duration::from_millis(100));
            }
            gone
        });
        let _ = std::fs::remove_dir_all(&folder);
        assert!(free, "a process the core started still holds its file");
    }

    #[test]
    fn a_core_that_runs_past_its_limit_is_no_answer() {
        let given = std::time::Instant::now();
        let spawn = super::Spawn::new(["ping.exe", "-n", "120", "127.0.0.1"]).with_streams(
            super::Stream::Null,
            super::Stream::Piped,
            super::Stream::Null,
        );
        let limit = super::Duration::from_secs(1);
        let ran = super::run_tree_until(&spawn, limit, &|| false);
        assert!(ran.expect("ping.exe starts").is_none());
        assert!(given.elapsed() < super::Duration::from_secs(60));
    }

    use car_machine::json::{Value, from_str};

    use super::*;

    /// tests/data/start_refusals.json: the table every copy of the sentence is held to.
    fn table() -> Value {
        from_str(include_str!(
            "../../../../../../tests/data/start_refusals.json"
        ))
        .expect("the table")
    }

    fn text(value: Option<&Value>) -> String {
        match value {
            Some(Value::Str(text)) => text.as_str().expect("text").to_owned(),
            other => panic!("no text: {other:?}"),
        }
    }

    #[test]
    fn every_refusal_is_the_one_text() {
        let Value::Object(table) = &table() else {
            panic!("an object")
        };
        let program = r"C:\scratch\app\bin\codex-auto-resume.exe";
        let Some(Value::Object(started)) = table.get("not_started") else {
            panic!("not_started")
        };
        let mut seen = 0;
        for (code, said) in started.iter() {
            let code = match code.as_str().expect("a key") {
                "none" => None,
                code => Some(code.parse().expect("a code")),
            };
            assert_eq!(start_refusal(program, code), text(Some(said)), "{code:?}");
            seen += 1;
        }
        assert!(seen >= 8, "the table has {seen} refusals");
        let Some(Value::Object(silent)) = table.get("no_answer") else {
            panic!("no_answer")
        };
        for (code, said) in silent.iter() {
            let code: i32 = code.as_str().expect("a key").parse().expect("a code");
            assert_eq!(no_answer(program, code), text(Some(said)), "{code}");
        }
        let bin = std::env::temp_dir().join(format!("car-came-with-{}", std::process::id()));
        std::fs::create_dir_all(&bin).expect("a scratch folder");
        for name in WATCHER_FILES {
            let said = text(table.get("came_with")).replace("codex-auto-resume.exe", name);
            let file = bin.join(name);
            assert_eq!(watcher_file_refusal(&bin), Some(said.clone()), "not there");
            std::fs::write(&file, b"").expect("an empty file");
            assert_eq!(watcher_file_refusal(&bin), Some(said.clone()), "empty");
            std::fs::remove_file(&file).expect("the file");
            std::fs::create_dir(&file).expect("a folder of its name");
            assert_eq!(watcher_file_refusal(&bin), Some(said), "a folder");
            std::fs::remove_dir(&file).expect("the folder");
            std::fs::write(&file, b"MZ").expect("the file");
        }
        assert_eq!(watcher_file_refusal(&bin), None);
        let Some(Value::Array(more)) = table.get("more") else {
            panic!("more")
        };
        let more: Vec<String> = more.iter().map(|line| text(Some(line))).collect();
        for (installed, key) in [(false, "nothing_installed"), (true, "nothing_changed")] {
            let mut want = vec!["  [x]  why".to_owned(), text(table.get(key))];
            want.extend(more.iter().cloned());
            if installed {
                std::fs::create_dir(bin.join("app")).expect("an installed version");
            }
            assert_eq!(refusal("why", &super::standing(Some(&bin))), want);
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// A run's token as setup-answers makes it: 32 lower-case hexadecimal digits.
    const RUN_DIGITS: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn an_answer_goes_on_in_three_variables_and_a_block_in_lines() {
        let claimed = Answers::Claimed {
            home: r"C:\scratch\home".into(),
            core: r"C:\scratch\core.exe".into(),
            token: RUN_DIGITS.into(),
        };
        assert_eq!(
            claimed.handed(),
            Ok(vec![
                (CLAIMED_HOME.into(), r"C:\scratch\home".into()),
                (CLAIMED_CORE.into(), r"C:\scratch\core.exe".into()),
                (CLAIMED_TOKEN.into(), RUN_DIGITS.into()),
            ])
        );
        assert_eq!(Answers::Unasked.handed(), Ok(Vec::new()));
        assert_eq!(
            Answers::Blocked(vec!["why".into()]).handed(),
            Err(vec!["why".to_owned()])
        );
        assert!(is_answer("codex_auto_resume_setup_claimed_HOME") && is_answer(CLAIMED_CORE));
        assert!(is_answer("Codex_Auto_Resume_Setup_Claimed_Token"));
        assert!(!is_answer("CODEX_AUTO_RESUME_PROGRESS_LINES"));
    }
}
