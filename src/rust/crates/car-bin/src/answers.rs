//! The questions of [`car_platform::setup::answers`], as the archive's own setup program asks them: before install.ps1
//! starts, and for `-Answers`, whose four lines are what a program that starts this one with that switch is told.
use std::path::Path;

pub use car_platform::setup::answers::*;

use crate::setup::EXIT_OK;

/// The switch with which this program asks and says the answer, and installs nothing: four lines on standard output
/// ([`ANSWERED`], the home, the core, the token). The one-file Setup asked so up to v0.6.30.
pub const ANSWERS_SWITCH: &str = "-Answers";
pub const ANSWERED: &str = "answers: home, core, token";

pub(crate) fn ask(
    root: &Path,
    home: Option<&Path>,
    update: bool,
    asks: Option<crate::deploy::Asks>,
) -> Answers {
    let here = asks.map(|asks| move |word: &str| crate::questions::ask(asks, root, word));
    let question = Question {
        root,
        home,
        update,
        env: None,
        here: here.as_ref().map(|here| here as _),
    };
    question.ask(&|| false)
}

/// `codex-auto-resume-setup.exe -Answers`: the answer, on standard output. Its code: 0, with
/// four lines where there is an answer and none where there is not; [`crate::FAILED`] with the sentence where the new core
/// did not run.
pub fn say_answers(root: &Path, home: Option<&Path>, asks: Option<crate::deploy::Asks>) -> i32 {
    let (lines, code) = match ask(root, home, false, asks) {
        Answers::Claimed { home, core, token } => {
            (vec![ANSWERED.to_owned(), home, core, token], EXIT_OK)
        }
        Answers::Unasked => (Vec::new(), EXIT_OK),
        Answers::Blocked(lines) => (lines, crate::FAILED),
    };
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    for line in lines {
        let _ = writeln!(out, "{line}");
    }
    let _ = out.flush();
    code
}
