//! `codex-auto-resume-setup.exe -Script [switches]`: what the archive's `install\\install.ps1` starts in its own place.
//!
//! The script stays what a person's Install.cmd and every published updater start; the installation is done here, in
//! this process. It answers on its output alone, a line each, UTF-8, the first character saying where the script puts
//! the rest: `0` its output, `1` its errors, `2` nowhere yet - this run is inside an app installed as a package, and the
//! line is what to say where the script cannot leave it. Then it ends with the installation's own code, or with
//! [`OUTSIDE_FIRST`].

use std::ffi::OsString;

use crate::deploy::{self, Call, Line, Stream};
use crate::{FAILED, Own, archive_root, inside_an_app};

const WORD: &str = "-Script";
/// The event the script waits for before it lets go of a lock its own thread may hold.
pub const LET_GO: &str = "CODEX_AUTO_RESUME_LET_GO_EVENT";
/// Nothing was done: the script has to run again outside the app first. No code of an installation.
pub const OUTSIDE_FIRST: i32 = 96;

pub type Installs = fn(&Call, &str, &mut dyn FnMut(&Line)) -> i32;

/// The installation under the installer's own lock.
pub(crate) fn installs(call: &Call, event: &str, said: &mut dyn FnMut(&Line)) -> i32 {
    let asks = Some(crate::questions::answer as deploy::Asks);
    deploy::handed(&deploy::Installer::default(), call, asks, event, said)
}

/// The script's switches, where these words come from it.
pub(crate) fn asked(words: &[String]) -> Option<&[String]> {
    let (first, rest) = words.split_first()?;
    first.eq_ignore_ascii_case(WORD).then_some(rest)
}

fn marked(mark: char, text: &str) -> String {
    text.lines()
        .chain(text.is_empty().then_some(""))
        .map(|line| format!("{mark}{line}\n"))
        .collect()
}

pub(crate) fn run(switches: &[String], own: Own) -> i32 {
    use std::io::Write;
    // A script that has gone never stops an installation.
    let say = |mark, text: &str| {
        let mut out = std::io::stdout().lock();
        let _ = out
            .write_all(marked(mark, text).as_bytes())
            .and_then(|()| out.flush());
    };
    let mut event = OsString::new();
    let mut environment: Vec<(OsString, OsString)> = Vec::new();
    for (name, value) in std::env::vars_os() {
        if name.eq_ignore_ascii_case(LET_GO) {
            event = value;
        } else {
            environment.push((name, value));
        }
    }
    if let Some(app) = inside_an_app(&mut environment) {
        say('2', &deploy::inside(&app).text);
        return OUTSIDE_FIRST;
    }
    // Taking the installation away is the script's own work. It asks only where it runs.
    if switches
        .iter()
        .any(|word| word.eq_ignore_ascii_case("-Uninstall"))
    {
        return 0;
    }
    let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|program| archive_root(&program))
    else {
        return FAILED;
    };
    let call = Call {
        script: root.join("install").join("install.ps1"),
        switches: switches.to_vec(),
        environment,
    };
    (own.script)(&call, &event.to_string_lossy(), &mut |line| {
        say(
            if line.stream == Stream::Error {
                '1'
            } else {
                '0'
            },
            &line.text,
        );
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_says_where_it_goes_and_an_empty_one_too() {
        assert_eq!(marked('0', ""), "0\n");
        assert_eq!(marked('1', "one\r\ntwo"), "1one\n1two\n");
        let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(
            asked(&words("-script -Silent")),
            Some(&words("-Silent")[..])
        );
        assert_eq!(asked(&words("-Handover update")), None);
        assert_eq!(asked(&[]), None);
    }
}
