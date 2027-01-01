//! A handed-over installation inside an app installed as a package: the Codex app, Claude. Windows keeps what such a run
//! registers - the entry in Settings > Apps, the start at sign-in, the link handler - inside that app, where nothing else
//! reads it. The bootstrap of a published version starts the setup program right there, so the way out is taken here,
//! with the archive's own script: it runs again outside the app and starts the setup program there ([`crate::script`]).

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc;

use car_platform::kernel::{HostState, host_app};
use car_platform::pwsh;
use car_platform::spawn::{Spawn, Stream, SystemStarter};

use crate::deploy::{self, Call};
use crate::{FAILED, Own};

/// What a run that left an app's package marks its follower with (install.ps1's Resolve-OutsideRun, the bootstrap's).
pub(crate) const OUTSIDE: &str = "CODEX_AUTO_RESUME_OUTSIDE";

/// Installs outside the app this run is in, and says every line; its code, or `None` where nothing was started.
pub type Leaves = fn(&Call, &mut dyn FnMut(&str)) -> Option<i32>;

/// The app Windows takes this run for a part of - a parent of it is one installed as a package. None for a run that has
/// left one already; the mark goes no further than this run.
pub fn inside_an_app(environment: &mut Vec<(OsString, OsString)>) -> Option<String> {
    let mark = |name: &OsString| name.eq_ignore_ascii_case(OUTSIDE);
    let marked = environment
        .iter()
        .any(|(name, value)| mark(name) && value == "1");
    environment.retain(|(name, _)| !mark(name));
    if marked {
        return None;
    }
    let found = host_app(None, None);
    (found.state == HostState::Inside)
        .then(|| found.app.unwrap_or_else(|| "another app".to_owned()))
}

/// The installation: in this process, or outside `app`. Where that cannot be started it is done here all the same, and
/// said once.
pub(crate) fn installs(
    app: Option<String>,
    call: &Call,
    own: Own,
    said: &mut dyn FnMut(&str),
) -> i32 {
    if let Some(app) = app {
        if let Some(code) = (own.outside)(call, said) {
            return code;
        }
        said(&deploy::inside(&app).text);
    }
    (own.install)(call, said)
}

/// The archive's `install\install.ps1` in Windows PowerShell, with both its streams.
pub fn by_script(call: &Call, said: &mut dyn FnMut(&str)) -> Option<i32> {
    let shell = pwsh::under(std::env::var_os("SystemRoot")?);
    let switches: Vec<&str> = call.switches.iter().map(String::as_str).collect();
    let line = pwsh::Switches {
        no_logo: true,
        non_interactive: true,
    };
    let script = call.script.to_str()?;
    let argv = pwsh::argv(shell.to_str()?, line, pwsh::Run::File(script, &switches));
    let spawn = Spawn::new(argv)
        .with_env(call.environment.clone())
        .with_cwd(call.script.parent()?.parent()?)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let mut child = SystemStarter.start_listed(&spawn).ok()?;
    let (send, lines) = mpsc::channel();
    if let Some(pipe) = child.stdout.take() {
        read(pipe, send.clone());
    }
    if let Some(pipe) = child.stderr.take() {
        read(pipe, send.clone());
    }
    drop(send);
    for line in lines {
        said(&line);
    }
    let ended = child.wait().ok().and_then(|status| status.code());
    Some(ended.unwrap_or(FAILED))
}

fn read(pipe: impl Read + Send + 'static, send: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        let _ = car_machine::caught::catch(|| {
            for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line);
                if send.send(line.trim_end_matches('\r').to_owned()).is_err() {
                    return;
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(outside: Leaves) -> Own {
        Own {
            install: |_, said| {
                said("installed here");
                0
            },
            script: |_, _, _| FAILED,
            outside,
            asks: None,
        }
    }

    fn call(script: &str) -> Call {
        Call {
            script: script.into(),
            switches: vec!["-Silent".into(), "-SkipStartup".into()],
            environment: std::env::vars_os()
                .chain([("CAR_SAID".into(), "\u{ac00}".into())])
                .collect(),
        }
    }

    #[test]
    fn a_run_inside_an_app_is_done_outside_it_and_here_only_where_that_cannot_start() {
        let run = |app: Option<&str>, leaves: Leaves| {
            let mut lines = Vec::new();
            let app = app.map(str::to_owned);
            let code = installs(
                app,
                &call(r"x\install\install.ps1"),
                own(leaves),
                &mut |l| {
                    lines.push(l.to_owned());
                },
            );
            (code, lines)
        };
        let gone: Leaves = |_, said| {
            said("installed outside");
            Some(14)
        };
        assert_eq!(run(None, gone), (0, vec!["installed here".into()]));
        assert_eq!(
            run(Some("Sample"), gone),
            (14, vec!["installed outside".into()])
        );
        let (code, lines) = run(Some("Sample"), |_, _| None);
        assert_eq!((code, lines.len()), (0, 2));
        assert!(
            lines[0].contains("may be running inside Sample."),
            "{lines:?}"
        );
        assert_eq!(lines[1], "installed here");
    }

    #[test]
    fn the_archives_script_is_run_with_its_switches_and_heard_on_both_streams() {
        let root = std::env::temp_dir().join(format!("car-bin-outside-{}", std::process::id()));
        let script = root.join("install").join("install.ps1");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(
            &script,
            "param([switch]$Silent, [switch]$SkipStartup)\r\n\
             [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false\r\n\
             Write-Host \"$Silent $SkipStartup $env:CAR_SAID\"\r\n\
             [Console]::Error.WriteLine('an error')\r\nexit 14\r\n",
        )
        .unwrap();
        let mut lines = Vec::new();
        let code = by_script(&call(script.to_str().unwrap()), &mut |line| {
            lines.push(line.to_owned());
        });
        lines.sort();
        assert_eq!(code, Some(14), "{lines:?}");
        assert_eq!(lines, ["True True \u{ac00}", "an error"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
