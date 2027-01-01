//! A run that was cut short and then another one: another version, the other edition, another way in, other options.
//! Whoever comes next settles what was left and does what was asked of it, in one run.
use super::*;
use answers::cut;
use recover::leftovers;

const NEWER: &[u8] = br#"{"version":"1.3.0"}"#;
const ROUTES: [&str; 3] = ["first", "update", "change"];

fn points() -> impl Iterator<Item = (Phase, Checkpoint)> {
    INSTALL.0.iter().flat_map(|step| {
        [Checkpoint::Intent, Checkpoint::Completed].map(|point| (step.phase, point))
    })
}

fn asked(route: &str) -> &'static [&'static str] {
    match route {
        "first" => &[],
        "update" => &["-DesktopShortcut"],
        _ => ARGS,
    }
}

/// `seed` changes the edition. The plain update is of the edition that is there.
fn start(route: &str) -> Scratch {
    let s = seed(route == "first");
    if route == "update" {
        fs::remove_dir_all(s.path(&format!(r"home\app\src\{ADVANCED_PACKAGE}"))).unwrap();
    }
    s
}

fn cut_at(route: &str, phase: Phase, point: Checkpoint) -> Scratch {
    let s = start(route);
    cut(
        &s,
        &mut scenario(route == "first"),
        asked(route),
        phase,
        point,
    );
    s
}

fn accepted(phase: Phase, point: Checkpoint) -> bool {
    matches!(phase, Phase::Committing | Phase::Checking | Phase::Complete)
        || (phase, point) == (Phase::SetupAccepted, Checkpoint::Completed)
}

fn next(s: &Scratch, args: &[&str], handed: bool) -> (Result<(), i32>, Case) {
    let mut case = Case {
        recover: true,
        goes_on: true,
        running: 1,
        problem: if handed { "handed" } else { "later" },
        ..Default::default()
    };
    let answer = case.run_install(s, args, false);
    (answer.map(|_| ()).map_err(|stop| stop.code), case)
}

fn advanced(s: &Scratch, place: &str) -> bool {
    s.path(&format!(
        r"{place}\app\src\{ADVANCED_PACKAGE}\__init__.py"
    ))
    .exists()
}

/// One whole installation of that version, the person's own files, and nothing that waits.
fn whole(s: &Scratch, route: &str, manifest: &[u8], what: &str) {
    let get = |name: &str| fs::read(mapped(s, "home", name)).unwrap_or_default();
    let old = manifest == OLD;
    assert_eq!(get(MANIFEST), manifest, "{what}");
    assert_eq!(fs::read(s.path("registration")).unwrap(), manifest, "{what}");
    for (name, before, after) in [
        (REQUIRED[0], &b"old core"[..], &b"content"[..]),
        (REQUIRED[1], b"old runtime", b"content"),
        (REQUIRED[4], b"old", b"content"),
        (REQUIRED[5], b"old", b"content"),
        (DLL, b"old", b"new"),
        (records::KEPT, b"old installer", b"this installer"),
    ] {
        assert_eq!(get(name), if old { before } else { after }, "{what} {name}");
    }
    for name in [PHASE, JOURNAL, records::pick::PICK] {
        assert!(!mapped(s, "home", name).exists(), "{what} {name}");
    }
    assert_eq!(leftovers(s), [""; 0], "{what}");
    assert_eq!(
        fs::read(s.path("untouched")).unwrap(),
        b"not part of the installation"
    );
    if route != "first" {
        assert_eq!(get(r"config\keep"), b"data", "{what}");
        let settings = format!(r"{}\advanced.sqlite", records::backup::SETTINGS);
        assert_eq!(get(&settings), b"history", "{what}");
    }
}

fn nothing_waits(s: &Scratch, what: &str) {
    for name in [records::PENDING, records::TAG] {
        assert!(!mapped(s, "home", name).exists(), "{what} {name}");
    }
}

struct Retry {
    name: &'static str,
    args: &'static [&'static str],
    newer: bool,
    advanced: bool,
    handed: bool,
}
const RETRIES: [Retry; 6] = [
    Retry {
        name: "a later version",
        args: &["-AllowEditionChange"],
        newer: true,
        advanced: false,
        handed: false,
    },
    Retry {
        name: "the other edition",
        args: &["-AllowEditionChange"],
        newer: false,
        advanced: true,
        handed: false,
    },
    Retry {
        name: "the other edition unasked",
        args: &[],
        newer: false,
        advanced: true,
        handed: false,
    },
    Retry {
        name: "another way in",
        args: &["-AllowEditionChange", "-DeleteSavedAccounts"],
        newer: false,
        advanced: false,
        handed: true,
    },
    Retry {
        name: "another shortcut",
        args: &["-AllowEditionChange", "-NoDesktopShortcut"],
        newer: false,
        advanced: false,
        handed: false,
    },
    Retry {
        name: "another plugin",
        args: &["-AllowEditionChange", "-PluginName", "custom"],
        newer: false,
        advanced: false,
        handed: false,
    },
];

/// What is asked after a cut is done whatever the cut run had been, or refused as it is refused of the version that stands.
#[test]
fn another_run_settles_every_cut_and_does_what_it_was_asked() {
    for route in ROUTES {
        for (phase, point) in points() {
            for retry in &RETRIES {
                let what = format!("{route} {phase:?} {point:?} {}", retry.name);
                let s = cut_at(route, phase, point);
                if retry.newer {
                    s.put(&format!(r"payload\{MANIFEST}"), NEWER);
                }
                if retry.advanced {
                    s.put(
                        &format!(r"payload\app\src\{ADVANCED_PACKAGE}\__init__.py"),
                        b"module",
                    );
                }
                let gone = !s.path(r"home\accounts\scratch").exists()
                    && !fs::read_dir(s.path("home")).unwrap().any(|entry| {
                        let name = entry.unwrap().file_name().into_string().unwrap();
                        name.starts_with(".accounts-")
                    });
                let (answer, case) = next(&s, retry.args, retry.handed);
                let what = format!("{what} {:?}", case.lines);
                let accepted = accepted(phase, point);
                // What stands when this run is looked at: its edition is what a change is asked about.
                let stands = match route {
                    _ if accepted => Some((NEW, false)),
                    "first" => None,
                    "update" => Some((OLD, false)),
                    _ => Some((OLD, true)),
                };
                if let Some((manifest, was)) = stands
                    && was != retry.advanced
                    && !retry.args.contains(&"-AllowEditionChange")
                {
                    assert_eq!(answer, Err(14), "{what}");
                    whole(&s, route, manifest, &what);
                    assert_eq!(advanced(&s, "home"), was, "{what}");
                    // Its plugin may still have to be registered: the line says so to the run that repairs it.
                    if !accepted {
                        nothing_waits(&s, &what);
                    }
                    if route != "first" || accepted {
                        assert_eq!(case.running, 0, "{what} {:?}", case.calls);
                    }
                } else {
                    assert_eq!(answer, Ok(()), "{what}");
                    let manifest = if retry.newer { NEWER } else { NEW };
                    whole(&s, route, manifest, &what);
                    nothing_waits(&s, &what);
                    assert_eq!(advanced(&s, "home"), retry.advanced, "{what}");
                }
                if route != "first" {
                    // Only this run's own approval deletes them, and only for a change that is one now.
                    let deletes = retry.args.contains(&"-DeleteSavedAccounts")
                        && stands == Some((OLD, true));
                    assert_eq!(
                        s.path(r"home\accounts\scratch").exists(),
                        !gone && !deletes,
                        "{what}"
                    );
                }
            }
        }
    }
}
