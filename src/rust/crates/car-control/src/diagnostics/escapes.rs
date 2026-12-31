//! Whether a backslash in a log's words parts folders or writes out a line break: `Clients\notes.txt`, `failed\nretry`.

use super::paths::{before, is, word};

/// The ends of the names a log's paths have.
pub(super) const SUFFIXES: [&str; 14] = [
    ".txt", ".log", ".json", ".jsonl", ".toml", ".sqlite", ".db", ".csv", ".md", ".rs", ".py",
    ".ps1", ".exe", ".zip",
];

/// Whether a file operation right before `at` says that a name begins there, in a quote or not.
pub(super) fn operation(chars: &[char], at: usize) -> bool {
    let at = at - usize::from(matches!(before(chars, at), Some('\'' | '"')));
    ["open ", "file ", "path=", "folder "].iter().any(|prefix| {
        at.checked_sub(prefix.len())
            .is_some_and(|start| word(chars, start, prefix).is_some())
    })
}

/// Whether every backslash writes out a line break, a tab or a character: `failed\nretry`.
pub(super) fn written_out(text: &[char]) -> bool {
    text.iter().enumerate().all(|(at, c)| {
        let hex = |count: usize| {
            text.len() >= at + 2 + count
                && text[at + 2..at + 2 + count]
                    .iter()
                    .all(char::is_ascii_hexdigit)
        };
        *c != '\\'
            || match text.get(at + 1) {
                Some('n' | 'r' | 't' | 'b' | 'f' | '0') => true,
                Some('u') => hex(4),
                Some('x') => hex(2),
                _ => false,
            }
    })
}

/// Whether folders and a file say it is a path all the same, though each of their names begins as an escape does:
/// `Clients\notes.txt`. The words of a log before a line break are neither.
pub(super) fn named(chars: &[char], at: usize, end: usize) -> bool {
    let outcome = ["failed", "denied", "refused", "missing", "error"]
        .iter()
        .any(|text| word(chars, at, text).is_some_and(|next| is(chars, next, '\\')));
    (operation(chars, at) && !outcome)
        || chars[at..end].split(|c| *c == '\\').skip(1).any(|file| {
            SUFFIXES.iter().any(|ext| {
                file.len()
                    .checked_sub(ext.len())
                    .is_some_and(|start| start > 0 && word(file, start, ext).is_some())
            })
        })
}
