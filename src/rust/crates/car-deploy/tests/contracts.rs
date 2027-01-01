use car_deploy::outcome::{Failure, Outcome, Rollback, SetupResult, Success, Watcher};
use car_deploy::output::{
    Detail, Message, Name, Progress, Revision, Step, Stream, Window, is_count, refusal,
};
use car_deploy::plan::{Fact, INSTALL, REMOVE};
use car_deploy::request::*;

fn ready<'a>(bound: Bound<'a, '_>) -> Result<Asked<'a>, Refusal<'a>> {
    bound
        .after_checks(|_| Ok(()))
        .map_err(|outcome| match outcome {
            Outcome::Refused(reason) => reason,
            other => panic!("unexpected failure {other:?}"),
        })
}

fn parse<'a>(args: &[&'a str], now: &ObservedHome<'_>) -> Result<Asked<'a>, Refusal<'a>> {
    Request::parse(
        Origin::Script {
            expected: None,
            updating: false,
            confirmation: None,
        },
        args,
        Archive {
            edition: Edition::Standard,
            version: "2",
        },
        now,
        Answers::default(),
    )
    .and_then(ready)
}

#[test]
fn entry_points_and_defaults() {
    let now = ObservedHome::default();
    let Asked::Transaction(r) = parse(&[], &now).unwrap() else {
        panic!()
    };
    assert_eq!(r.operation(), Operation::Install(Edition::Standard));
    assert_eq!(r.plugin(), "codex-auto-resume");
    assert!(!r.skip_startup());
    assert_eq!(r.desktop(), Desktop::Preserve);
    for words in [&["-SkipStartup"][..], &["-PluginName", "-skipstartup"]] {
        let Asked::Transaction(r) = parse(words, &now).unwrap() else {
            panic!()
        };
        assert!(r.skip_startup());
        assert_eq!(r.plugin(), "codex-auto-resume");
    }
    let Asked::Transaction(r) =
        parse(&["-Silent", "-Purge", "-DeleteSavedAccounts"], &now).unwrap()
    else {
        panic!()
    };
    assert!(r.warn_accounts());
    assert_eq!(r.operation(), Operation::Install(Edition::Standard));
    let d = r.display();
    assert!(!d.prompt() && !d.pause() && !d.window() && !d.open_after_success());
    for (words, mode) in [
        (&["-UNINSTALL"][..], Removal::Keep),
        (&["-Uninstall", "-Purge", "-Silent"], Removal::Purge),
    ] {
        let Asked::Transaction(r) = parse(words, &now).unwrap() else {
            panic!()
        };
        assert_eq!(r.operation(), Operation::Remove(mode));
    }
    for (version, expected) in [
        ("2", Operation::Repair(Edition::Standard)),
        ("1", Operation::Update(Edition::Standard)),
    ] {
        let home = ObservedHome {
            version,
            edition: Some(Edition::Standard),
            ..Default::default()
        };
        let Asked::Transaction(r) = parse(&[], &home).unwrap() else {
            panic!()
        };
        assert_eq!(r.operation(), expected);
    }
    let other = ObservedHome {
        edition: Some(Edition::Advanced),
        ..Default::default()
    };
    let Asked::Transaction(r) =
        parse(&["-AllowEditionChange", "-DeleteSavedAccounts"], &other).unwrap()
    else {
        panic!()
    };
    assert_eq!(
        r.operation(),
        Operation::ToStandard {
            delete_accounts: true
        }
    );
}

#[test]
fn every_refusal_code() {
    let other = ObservedHome {
        edition: Some(Edition::Advanced),
        ..Default::default()
    };
    for (words, expected, code) in [
        (
            &["-DesktopShortcut", "-NoDesktopShortcut"][..],
            Refusal::Desktop,
            1,
        ),
        (&["-MarketplaceName", "wrong"], Refusal::Marketplace, 1),
        (&["-Quiet"], Refusal::Parameter("Quiet"), 1),
        (&["-Force"], Refusal::Parameter("Force"), 1),
        (&["-Silent", "-SILENT"], Refusal::Duplicate("Silent"), 1),
        (&["-PluginName"], Refusal::Missing("PluginName"), 1),
        (
            &["-MarketplaceName", "-Silent"],
            Refusal::Missing("MarketplaceName"),
            1,
        ),
        (&["a", "b", "c"], Refusal::Positional("c"), 1),
        (&["-S"], Refusal::Ambiguous("S", "-SkipStartup -Silent"), 1),
        (&[], Refusal::Change(Edition::Standard), 14),
    ] {
        let refusal = parse(words, &other).err().unwrap();
        assert_eq!(refusal, expected);
        assert_eq!(Outcome::Refused(refusal).code(), code);
    }
    assert_eq!(Refusal::Busy.code(), 1);
    assert_eq!(Refusal::Changed.code(), 1);
    assert_eq!(Refusal::RemovalChanged.code(), 1);
    for (words, id) in [
        (&["-Silent", "-Silent"][..], "ParameterAlreadyBound"),
        (&["-MarketplaceName", "-Silent"], "MissingArgument"),
        (&["-S"], "AmbiguousParameter"),
        (&["one", "two", "three"], "PositionalParameterNotFound"),
    ] {
        let messages = parse(words, &other).err().unwrap().messages();
        assert_eq!(messages.len(), 2);
        assert!(messages.iter().all(|m| m.line().stream == Stream::Error));
        assert_eq!(messages[1].line().text, format!("{id},install.ps1"));
    }
    assert_eq!(
        Refusal::Desktop.messages()[0].line().text,
        "  [x]  -DesktopShortcut and -NoDesktopShortcut ask for opposite things; nothing was changed."
    );
    assert_eq!(
        Refusal::Marketplace.messages()[0].line().text,
        "Only the Codex Auto Resume marketplace can be installed or removed."
    );
}

fn setup<'a>(args: &[&'a str]) -> Result<Asked<'a>, Refusal<'a>> {
    Request::parse(
        Origin::Setup { expected: None },
        args,
        Archive {
            edition: Edition::Standard,
            version: "1",
        },
        &ObservedHome::default(),
        Answers::default(),
    )
    .and_then(ready)
}

#[test]
fn handover_is_not_a_script() {
    for args in [
        &[][..],
        &["-Answers", "-Handover", "update"],
        &["-Handover"],
        &["-Handover", "bad"],
        &["-Edition", "bad"],
        &["-Answers", "-Uninstall"],
    ] {
        assert_eq!(setup(args).err().unwrap().code(), 2);
    }
    assert_eq!(
        setup(&["-Answers", "-Edition", "Advanced"])
            .err()
            .unwrap()
            .code(),
        14
    );
    assert!(matches!(setup(&["-Answers"]), Ok(Asked::AnswersOnly)));
    assert!(matches!(
        setup(&["-Handover", "another"]),
        Err(Refusal::Changed)
    ));
    assert!(matches!(
        setup(&["-HANDOVER", "Install"]),
        Ok(Asked::Transaction(_))
    ));
}

#[test]
fn confirmation_and_expected_home() {
    let now = ObservedHome {
        edition: Some(Edition::Standard),
        version: "1",
        manifest: "1",
        ..Default::default()
    };
    let e = ExpectedHome {
        edition: now.edition,
        version: "1",
        manifest: Some("1"),
        pending: None,
    };
    assert!(e.matches(&now));
    assert!(
        !ExpectedHome {
            pending: Some("changed"),
            ..e
        }
        .matches(&now)
    );
    for (proof, ok) in [
        ("1-2-3|0|0|standard|1|0|1", true),
        ("1-2|0|0|standard|1|0|1", false),
        ("1-2-3|0|0|standard|1|0|0", false),
    ] {
        let result = Request::parse(
            Origin::Script {
                updating: false,
                expected: None,
                confirmation: Some(proof),
            },
            &["-Uninstall", "-Purge"],
            Archive {
                version: "2",
                edition: Edition::Standard,
            },
            &now,
            Answers::default(),
        );
        assert_eq!(result.is_ok(), ok);
    }
}

/// An updater that names no version found nothing it could read. Only one that says what it saw instead is believed.
#[test]
fn an_update_of_a_home_without_a_version_needs_to_say_what_was_there() {
    let line = "standard stopped on 0.6.28";
    let now = ObservedHome {
        edition: Some(Edition::Standard),
        pending: Some(line),
        ..Default::default()
    };
    let saw = |manifest, pending| {
        Some(ExpectedHome {
            edition: Some(Edition::Standard),
            version: "",
            manifest,
            pending,
        })
    };
    for (expected, ok) in [
        (None, false),
        (saw(None, None), false),
        (saw(Some(""), None), false),
        (saw(None, Some(line)), true),
        (saw(Some(""), Some(line)), true),
    ] {
        let said = format!("{expected:?}");
        let result = Request::parse(
            Origin::Script {
                updating: true,
                expected,
                confirmation: None,
            },
            &["-Silent"],
            Archive {
                version: "2",
                edition: Edition::Standard,
            },
            &now,
            Answers::default(),
        );
        assert_eq!(result.is_ok(), ok, "{said}");
    }
}

/// An updater tells what it saw as it began. An older one tells nothing, and then there must be an installation; one that
/// found no engine tells the version of the folder's manifest beside an empty one.
#[test]
fn an_update_goes_on_only_over_the_installation_it_began_for() {
    let home = |version: &'static str, manifest: &'static str| ObservedHome {
        edition: (!manifest.is_empty()).then_some(Edition::Standard),
        version,
        manifest,
        ..Default::default()
    };
    let saw = || {
        Some(ExpectedHome {
            edition: Some(Edition::Standard),
            version: "",
            manifest: Some("0.6.29"),
            pending: None,
        })
    };
    for (updating, expected, now, ok) in [
        (true, None, home("", ""), false),
        (false, None, home("", ""), true),
        (true, None, home("0.6.29", "0.6.29"), true),
        (true, saw(), home("", "0.6.29"), true),
        (false, saw(), home("", "0.6.29"), true),
        (true, saw(), home("", "0.6.28"), false),
        (false, saw(), home("", "0.6.28"), false),
        (true, saw(), home("0.6.29", "0.6.29"), false),
        (false, saw(), home("0.6.29", "0.6.29"), false),
    ] {
        let told = format!("{updating} {expected:?} {now:?}");
        let asked = Request::parse(
            Origin::Script {
                updating,
                expected,
                confirmation: None,
            },
            &["-Silent"],
            Archive {
                version: "0.6.31",
                edition: Edition::Standard,
            },
            &now,
            Answers::default(),
        );
        assert_eq!(asked.is_ok(), ok, "{told}");
    }
}

#[test]
fn answers_are_consumed_once() {
    let t = "0123456789abcdef0123456789abcdef";
    let reply = format!("answers: home, core, token\r\nhome\r\ncore\r\n{t}\r\n");
    let matches = |home: &str, core: &str| home == "home" && core == "core";
    for bad in [
        reply.replace("answers:", "x:"),
        reply.replace("\nhome", "\nelse"),
        reply.replace("\ncore", "\nother"),
        format!("{reply}extra"),
    ] {
        assert!(Claim::from_reply(&bad, t, matches).is_none());
    }
    assert!(Claim::from_reply(&reply, "", matches).is_none());
    let upper = t.to_uppercase();
    assert!(Claim::from_reply(&reply.replace(t, &upper), &upper, matches).is_none());
    let answers = Answers {
        claim: Claim::from_reply(&reply, t, matches),
        progress: true,
        sign_in_answered: true,
    };
    let Asked::Transaction(mut r) = Request::parse(
        Origin::Setup { expected: None },
        &["-Handover", "install", "-Silent"],
        Archive {
            version: "1",
            edition: Edition::Standard,
        },
        &ObservedHome::default(),
        answers,
    )
    .and_then(ready)
    .unwrap() else {
        panic!()
    };
    assert!(r.display().progress);
    assert_eq!(r.answers().unwrap().claim.unwrap().consume(), t.as_bytes());
    assert!(r.answers().is_none());
}

#[test]
fn phase_neighbours() {
    for (plan, count, end) in [
        (&INSTALL, 14, Fact::Settled),
        (&REMOVE, 10, Fact::ProvenanceRetired),
    ] {
        assert_eq!(plan.0.len(), count);
        assert_eq!(plan.0.first().unwrap().before, Fact::Locked);
        for pair in plan.0.windows(2) {
            assert_eq!(pair[0].after, pair[1].before);
        }
        assert_eq!(plan.0.last().unwrap().after, end);
    }
}

#[test]
fn counts_are_bounded_and_do_not_reach_the_log() {
    let mut p = Progress::default();
    for step in [
        Step::Files,
        Step::Plugin,
        Step::Setup,
        Step::Doctor,
        Step::RemoveFiles,
    ] {
        assert!(p.count(false, step, 10, 10).is_none());
        assert!(p.count(true, step, 1, 0).is_none());
        let events: Vec<_> = (-1..=1001)
            .filter_map(|d| p.count(true, step, d, 1000))
            .collect();
        assert_eq!(events.len(), 100);
        assert!(events.iter().all(|e| e.line().log().is_none()));
        assert!(p.count(true, step, 2, 1).is_none());
    }
    assert!(is_count("    progress: setup 0/3"));
    for bad in ["3/0", "-1/3", "4/3", "1/3 extra", "1//2", "1/ 2"] {
        assert!(!is_count(&format!("progress: setup {bad}")));
    }
    let line = Message::Engine(Detail("한글 🦀")).line();
    assert_eq!(line.stream, Stream::Out);
    assert_eq!(line.wire().as_bytes(), "    한글 🦀\r\n".as_bytes());
    assert_eq!(line.log().unwrap(), "    한글 🦀\n");
    assert_eq!(Message::Binding(Name("Quiet")).line().stream, Stream::Error);
}

#[test]
fn engine_counts_are_relayed_with_the_engine_indent() {
    for (step, name) in [(Step::Setup, "setup"), (Step::Doctor, "doctor")] {
        let line = Progress::default().count(true, step, 1, 3).unwrap().line();
        assert_eq!(line.text, format!("    progress: {name} 1/3"));
    }
}

#[test]
fn repair_uses_the_manifest_even_if_the_program_is_missing() {
    let now = ObservedHome {
        edition: Some(Edition::Standard),
        manifest: "2",
        ..Default::default()
    };
    let Asked::Transaction(r) = parse(&[], &now).unwrap() else {
        panic!()
    };
    assert_eq!(r.operation(), Operation::Repair(Edition::Standard));
}

#[test]
fn retry_uses_the_original_install_and_a_new_answer_wins() {
    let mut now = ObservedHome {
        edition: Some(Edition::Standard),
        manifest: "2",
        resume: Some(Previous::First { skip_startup: true }),
        ..Default::default()
    };
    let Asked::Transaction(r) = parse(&[], &now).unwrap() else {
        panic!()
    };
    assert!(r.skip_startup());
    assert_eq!(r.operation(), Operation::Install(Edition::Standard));
    let Asked::Transaction(r) = Request::parse(
        Origin::Setup { expected: None },
        &["-Handover", "install"],
        Archive {
            edition: Edition::Standard,
            version: "2",
        },
        &now,
        Answers {
            sign_in_answered: true,
            ..Default::default()
        },
    )
    .and_then(ready)
    .unwrap() else {
        panic!()
    };
    assert!(!r.skip_startup());
    now.resume = Some(Previous::Existing {
        edition: Edition::Advanced,
        version: "1",
    });
    assert_eq!(
        parse(&[], &now).err(),
        Some(Refusal::Change(Edition::Standard))
    );
}

#[test]
fn the_two_log_writers_keep_their_own_endings_and_count_widths() {
    let plain = Message::Exception(Detail("한글")).line();
    assert_eq!(plain.log().unwrap().as_bytes(), "한글\n".as_bytes());
    assert_eq!(
        plain.carrier_log().unwrap().as_bytes(),
        "한글\r\n".as_bytes()
    );
    let large = Message::Engine(Detail("progress: setup 0/2147483648")).line();
    assert_eq!(large.log(), None);
    assert_eq!(large.carrier_log(), Some(large.wire()));
    let small = Message::Engine(Detail("progress: setup 0/2147483647")).line();
    assert_eq!(small.carrier_log(), None);
    for (message, prefix) in [
        (Message::ShortcutTaken, reader::TAKEN),
        (Message::ShortcutFailed, reader::FAILED),
        (Message::WindowEnd(0), reader::END),
    ] {
        assert!(message.line().text.trim().starts_with(prefix));
    }
}

#[test]
fn reader_protocols() {
    let source = include_str!("../../car-installer/src/progress.rs");
    for (mode, window) in [
        ("Install", Window::Install),
        ("Update", Window::Update),
        ("Uninstall", Window::Uninstall),
    ] {
        let table = source
            .split(&format!("Mode::{mode} => &["))
            .nth(1)
            .unwrap()
            .split("],")
            .next()
            .unwrap();
        let mut quoted = table.split('"');
        quoted.next();
        for (prefix, at, key) in window.prefixes() {
            assert_eq!(quoted.next(), Some(*prefix));
            let fraction = quoted
                .next()
                .unwrap()
                .trim_matches(|c: char| c == ',' || c.is_whitespace());
            assert_eq!(fraction, format!("0.{at:02}"));
            assert_eq!(quoted.next(), Some(*key));
            quoted.next().unwrap();
        }
        assert!(quoted.next().is_none());
    }
    assert_eq!(
        Window::Update
            .milestone("  Installing program files")
            .unwrap()
            .1,
        35
    );
    assert_eq!(
        Message::WindowEnd(14).line().text,
        "codex-auto-resume-setup: ended 14"
    );
    assert_eq!(
        Message::Ended(1).line().text,
        "The installer ended with code 1."
    );
}

#[test]
fn handed_log_protocol() {
    let source = include_str!("../../car-bin/src/handed.rs");
    let marker = source
        .split("pub const PROGRESS_END: &str = \"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let end = source
        .split("told.keep(&format!(\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    for code in [0, 1, 2, 14] {
        assert_eq!(
            Message::WindowEnd(code).line().text,
            format!("{marker}{code}")
        );
        assert_eq!(
            Message::Ended(code).line().text,
            end.replace("{code}", &code.to_string())
        );
    }
    let body = source
        .split("pub fn is_progress_line")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    for rule in [
        "trim().strip_prefix(\"progress: \")",
        "split(' ')",
        "split_once('/')",
        "is_ascii_digit()",
        "is_ascii_lowercase()",
        "byte == b'_'",
        "parse::<u64>()",
        "t > 0 && d <= t",
    ] {
        assert!(body.contains(rule), "{rule}");
    }
    for line in [
        "progress: setup 1/1",
        "progress: remove_files 0/18446744073709551615",
    ] {
        assert!(is_count(line));
    }
    for line in [
        "progress: Setup 1/1",
        "progress:  1/1",
        "progress: a2 1/1",
        "progress: setup 1/18446744073709551616",
        "progress: setup 1/1 extra",
    ] {
        assert!(!is_count(line));
    }
}

#[test]
fn failures_keep_their_last_lines_and_streams() {
    use car_deploy::outcome::{RecordFault, Stage, Start};
    let first = Failure::MissingCore(Stage::First);
    let existing = Failure::EngineStart(Start::Refused(Name("app.exe"), 5), Stage::Existing);
    let removal = Failure::EngineStart(Start::NoAnswer(Name("app.exe"), 3), Stage::Removal);
    for (failure, word) in [
        (first, "Nothing was installed"),
        (existing, "Nothing was changed"),
        (removal, "Nothing was removed"),
    ] {
        let end = Outcome::Failed(failure);
        let lines = end.last();
        assert_eq!(end.code(), 1);
        assert!(!end.needs_repair());
        assert!(lines[lines.len() - 3].line().text.trim().starts_with(word));
        assert!(lines.last().unwrap().line().text.ends_with("#code-signing"));
    }
    for fault in [
        RecordFault::Pending,
        RecordFault::Journal,
        RecordFault::MissingMoves,
        RecordFault::Move,
    ] {
        let end = Outcome::Failed(Failure::InvalidRecord(fault));
        assert_eq!(end.code(), 1);
        assert!(end.needs_repair());
        assert_eq!(end.last().last().unwrap().line().stream, Stream::Error);
    }
    for runtime_kept in [true, false] {
        let end = Outcome::Failed(Failure::ProgramsHeld { runtime_kept });
        assert_eq!(
            end.last().last().unwrap().line().text.contains("runtime"),
            runtime_kept
        );
    }
}

#[allow(dead_code)]
#[path = "../../car-installer/src/lines.rs"]
mod reader;

#[test]
fn qualified_results_and_notices() {
    for code in [0, 2, 4, 5] {
        assert!(SetupResult::try_from(code).is_ok());
    }
    assert!(SetupResult::try_from(3).is_err());
    for code in [0, 2, 3, 5, 225, 226, 1260, 4551, 555] {
        let actual = refusal(Name("a.exe"), code).line().text;
        assert_eq!(actual, reader::refusal("a.exe", code, false)[0]);
    }
    for (watch, need) in [
        (Watcher::Running, false),
        (Watcher::Unconfirmed, true),
        (Watcher::LeftStopped, false),
        (Watcher::StartedAgain, false),
        (Watcher::PreviousFinishing, true),
    ] {
        let end = Outcome::Installed(Success::Existing(Revision::Update, watch), None);
        assert_eq!(end.code(), 0);
        assert_eq!(end.needs_repair(), need);
        let mut notices = reader::Notices::default();
        for message in end.last() {
            notices.read(&message.line().text);
        }
        assert_eq!(notices.unconfirmed, matches!(watch, Watcher::Unconfirmed));
        assert_eq!(
            notices.previous_running,
            matches!(watch, Watcher::PreviousFinishing)
        );
        assert_eq!(notices.left_stopped, matches!(watch, Watcher::LeftStopped));
        assert_eq!(
            notices.started_again,
            matches!(watch, Watcher::StartedAgain)
        );
    }
    for (revision, kept, action) in [
        (Revision::Update, "Updated", "update"),
        (Revision::Repair, "Repaired", "repair"),
    ] {
        let end = Outcome::Installed(Success::Existing(revision, Watcher::StartedAgain), None);
        let said: Vec<_> = end
            .last()
            .iter()
            .map(|m| m.line().text.trim().to_owned())
            .collect();
        let said = said.join("\n");
        assert!(
            said.contains(&format!(
                "{kept}. Your settings and pending recoveries were kept."
            )),
            "{said}"
        );
        assert!(said.contains(&format!("The watcher had ended unexpectedly before this {action} (in this sign-in, not by a stop or a restart), so it was started again and is running.")), "{said}");
        assert!(!said.contains("The watcher was not running") && !said.contains("left stopped"));
    }
    for result in [
        Rollback::Restored,
        Rollback::KeptNew,
        Rollback::Partial,
        Rollback::Unregistered,
    ] {
        let end = Outcome::Failed(Failure::Rollback(result));
        assert_eq!(end.code(), 1);
        assert_eq!(end.needs_repair(), !matches!(result, Rollback::Restored));
    }
}
