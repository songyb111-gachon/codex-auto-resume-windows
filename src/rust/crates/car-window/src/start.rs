//! SettingsApp.Program.Main. Validate the complete command line before touching a peer.
use crate::reopen::{self, Request};
use car_platform::{cmdline, kernel, ui::peer};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Identity,
    Faults,
    Pointer,
    Remove,
    SetupProgress,
    RenderJob,
    HandOver,
    Outside,
    CheckCore,
    Look,
    Monitor,
    Text,
    Bridge,
    FollowFaults,
    Day,
    Behind,
    Build,
    Front,
    Run,
}

// The CLR's JIT profile, font warmup and WinForms switches have no Rust counterpart.
pub const ORDER: &[Step] = {
    use Step::*;
    &[
        Identity,
        Faults,
        Pointer,
        Remove,
        SetupProgress,
        RenderJob,
        HandOver,
        Outside,
        CheckCore,
        Look,
        Monitor,
        Text,
        Bridge,
        FollowFaults,
        Day,
        Behind,
        Build,
        Front,
        Run,
    ]
};

pub fn core(root: &Path) -> PathBuf {
    root.join("app").join("bin").join("codex-auto-resume.exe")
}

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    // W4 car-installer takes these before rendering or looking for a peer.
    Uninstall { root: String, parent: Option<i32> },
    Progress(String),
    Window(Request),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unknown(pub String);

pub fn parse(args: &[String]) -> Result<Start, Unknown> {
    parse_with(args, |_, _| false)
}

pub fn parse_with(
    args: &[String],
    mut edition: impl FnMut(&str, &mut Request) -> bool,
) -> Result<Start, Unknown> {
    match args {
        [a, root] if a == "--uninstall" => {
            return Ok(Start::Uninstall {
                root: root.clone(),
                parent: None,
            });
        }
        [a, root, pid] if a == "--uninstall-from" && pid.bytes().all(|b| b.is_ascii_digit()) => {
            let parent = pid.parse().map_err(|_| Unknown(pid.clone()))?;
            return Ok(Start::Uninstall {
                root: root.clone(),
                parent: Some(parent),
            });
        }
        [a, mode]
            if a == "--setup-progress"
                && matches!(mode.as_str(), "update" | "another" | "install") =>
        {
            return Ok(Start::Progress(mode.clone()));
        }
        _ => {}
    }
    let mut request = Request::default();
    for arg in args {
        let known = request.take(arg);
        if !edition(arg, &mut request) && !known {
            return Err(Unknown(arg.clone()));
        }
    }
    if request.row.is_some() {
        request.page = Some("pending".into());
    }
    Ok(Start::Window(request))
}

pub fn hand_over(args: &[String], request: &Request, capture: bool) -> Option<peer::Request> {
    if capture
        || !(request.after_update
            || args.iter().all(|arg| {
                matches!(arg.as_str(), "" | "--settings" | "--outside")
                    || arg.strip_prefix("--page=").is_some_and(reopen::page)
                    || arg.strip_prefix("--dialog=").is_some_and(reopen::row)
            }))
    {
        return None;
    }
    Some(peer::Request {
        page: request.page.clone().filter(|p| reopen::page(p)),
        row: request.row.clone(),
    })
}

pub fn ask_peer(exe: &Path, ask: &peer::Request) -> bool {
    peer::to_an_open_one(
        &exe.to_string_lossy(),
        ask.page.as_deref(),
        ask.row.as_deref(),
    )
}

#[derive(Debug, PartialEq, Eq)]
pub enum View {
    Outside,
    Relaunched,
    Stuck(String),
}

pub fn host() -> Option<String> {
    kernel::host_app(None, None).family
}

/// HostApp.Inside / Arguments / Relaunch. The platform owns foreground permission
/// and the Shell then WMI launch. Never retry a marked run, even on failure.
pub fn outside(
    args: &[String],
    capture: bool,
    inside: impl FnOnce() -> Option<String>,
    relaunch: impl FnOnce(&str) -> bool,
) -> View {
    let Some(family) = (!capture).then(inside).flatten() else {
        return View::Outside;
    };
    if !args.iter().any(|a| a == "--outside") {
        let mut line = cmdline::quote_all(args);
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str("--outside");
        if relaunch(&line) {
            return View::Relaunched;
        }
    }
    View::Stuck(family)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    #[test]
    fn dispatch_before_peer_and_core() {
        use Step::*;
        assert_eq!(
            &ORDER[3..10],
            &[
                Remove,
                SetupProgress,
                RenderJob,
                HandOver,
                Outside,
                CheckCore,
                Look
            ]
        );
        assert_eq!(
            core(Path::new("root")),
            Path::new("root/app/bin/codex-auto-resume.exe")
        );
        assert!(matches!(
            parse(&args("--uninstall root")),
            Ok(Start::Uninstall { parent: None, .. })
        ));
        assert!(matches!(
            parse(&args("--uninstall-from root 10")),
            Ok(Start::Uninstall {
                parent: Some(10),
                ..
            })
        ));
        assert!(matches!(
            parse(&args("--setup-progress another")),
            Ok(Start::Progress(_))
        ));
        for bad in [
            "--setup-progress x",
            "--uninstall-from root -1",
            "--settings --new",
            "--after-update --new",
            "--uninstall root --new",
        ] {
            assert!(parse(&args(bad)).is_err());
        }
    }
    #[test]
    fn only_complete_requests_are_handed_over() {
        for (line, can) in [
            ("", true),
            ("--outside --settings", true),
            ("--page=x", false),
            ("--reopened=1", false),
            ("--reopened=1 --after-update", true),
            ("--maximized", false),
        ] {
            let a = args(line);
            let Start::Window(r) = parse(&a).unwrap() else {
                panic!()
            };
            assert_eq!(hand_over(&a, &r, false).is_some(), can);
            assert!(hand_over(&a, &r, true).is_none());
            assert_eq!(r.behind(false), line.ends_with("--after-update"));
            assert!(!r.behind(true));
        }
    }
    #[test]
    fn once_outside_or_keep_the_family() {
        let inside = || Some("family".to_owned());
        assert_eq!(
            outside(&args("--settings"), false, inside, |s| s
                == r#""--settings" --outside"#),
            View::Relaunched
        );
        assert_eq!(
            outside(&args("--outside"), false, inside, |_| panic!()),
            View::Stuck("family".into())
        );
        assert_eq!(
            outside(&[], false, inside, |_| false),
            View::Stuck("family".into())
        );
        assert_eq!(outside(&[], true, || panic!(), |_| panic!()), View::Outside);
        assert_eq!(outside(&[], false, || None, |_| panic!()), View::Outside);
    }
}
