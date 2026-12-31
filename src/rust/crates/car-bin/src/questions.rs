//! What an installation asks of its archive's own core, answered in this process: whose the home is, whether its watcher
//! runs or stops, whether an engine is Codex. The archive stands in a temporary folder, and a program nobody knows that
//! starts out of one is what a security program stops first; all it would do there is what this library does.
//!
//! What only the archive's own edition can do - to enter it, to settle it for another, to write its state for an older
//! one - stays a start of its core: another edition's part is not in this program.

use std::path::Path;
use std::sync::Arc;

use car_deploy::cores::{Asked, Asks, Reply};

use crate::cli::Io;

/// The first words that are answered here.
const HERE: [&str; 6] = [
    "claim-home",
    "verify-home",
    "watcher-running",
    "stop",
    "engine-trusted",
    "setup-answers",
];

/// The core of `asked.app` as it would answer `asked.words`, or `None` for words that need the program itself.
pub fn answer(asked: &Asked<'_>) -> Option<Reply> {
    if !asked
        .words
        .first()
        .is_some_and(|word| HERE.contains(&word.as_str()))
    {
        return None;
    }
    Some(car_machine::caught::catch(|| answered(asked)).unwrap_or_else(|_| Reply::failed()))
}

fn answered(asked: &Asked<'_>) -> Reply {
    // The language a core is asked to speak is a whole process's. This one has its own.
    let given: Vec<(String, String)> = asked
        .environment
        .iter()
        .filter_map(|(name, value)| Some((name.to_str()?.to_owned(), value.to_str()?.to_owned())))
        .filter(|(name, _)| !name.eq_ignore_ascii_case(crate::setup::ENV_ENGLISH))
        .collect();
    let machine = crate::roles::machine_at(
        crate::setup::resolved_root(&asked.app.to_string_lossy()),
        Arc::new(move |name: &str| {
            given
                .iter()
                .find(|(each, _)| each.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.clone())
        }),
        car_watcher::api::null,
    );
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut errors,
        silent: false,
    };
    let code = crate::roles::dispatch(&machine, &[], asked.words, &mut io, &mut std::io::empty());
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    Reply {
        code,
        out: text(out),
        errors: text(errors),
    }
}

/// `word` asked of the archive at `root`, with this process's own variables, by its setup program: its code and lines.
pub(crate) fn ask(asks: Asks, root: &Path, word: &str) -> Option<(i32, String)> {
    let environment: Vec<_> = std::env::vars_os().collect();
    let reply = asks(&Asked {
        app: &root.join("payload").join("app"),
        words: &[word.to_owned()],
        environment: &environment,
    })?;
    Some((reply.code, reply.out))
}
