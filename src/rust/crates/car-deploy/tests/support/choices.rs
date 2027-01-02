//! The answer about the start at sign-in, from the run that was cut short to the one that finishes: whatever keeps the
//! file beside the pending line from being written, and whatever the later run is told.
use super::answers::cut;
use super::*;
use crate::records::{CHOICE, Choice, PENDING, State};

const DATA: &str = r"home\config\state.sqlite";

fn first(answered: bool) -> Case {
    let mut case = scenario(true);
    case.answered = answered;
    case
}
fn retry(answered: bool) -> Case {
    Case {
        recover: true,
        running: 1,
        answered,
        ..Default::default()
    }
}
fn saved(s: &Scratch) -> State {
    records::pending(&Folder::open(&s.path("home")).unwrap(), "").unwrap()
}
/// What the last setup of this run was asked for: keep, skip the start at sign-in, stopped.
fn asked(case: &Case) -> (bool, bool, bool) {
    let last = case.calls.iter().rev().find_map(|role| match role {
        Role::Setup {
            keep,
            skip_startup,
            stopped,
            ..
        } => Some((*keep, *skip_startup, *stopped)),
        _ => None,
    });
    last.unwrap_or_else(|| panic!("{:?}", case.calls))
}

#[test]
fn a_saved_choice_survives_a_side_file_that_cannot_be_written_and_a_silent_retry() {
    let cases: [(&str, bool, bool, &[&str], Choice, _); 4] = [
        (
            "keep",
            true,
            false,
            &["-Silent"],
            Choice::Keep,
            (true, false, true),
        ),
        ("on", true, true, &[], Choice::Set, (false, false, false)),
        (
            "off",
            true,
            true,
            &["-SkipStartup"],
            Choice::Set,
            (false, true, false),
        ),
        (
            "fresh",
            false,
            false,
            &[],
            Choice::New,
            (false, false, false),
        ),
    ];
    for side in ["free", "held", "stale", "folder"] {
        for (name, data, answered, args, choice, want) in cases {
            let s = seed(true);
            if data {
                s.put(DATA, "partial");
            }
            let path = mapped(&s, "home", CHOICE);
            let held = match side {
                "folder" => {
                    fs::create_dir(&path).unwrap();
                    None
                }
                "held" | "stale" => {
                    s.put(&format!(r"home\{CHOICE}"), "keep 1");
                    let share = if side == "held" { 0 } else { 1 };
                    let mut open = fs::OpenOptions::new();
                    Some(open.read(true).share_mode(share).open(&path).unwrap())
                }
                _ => None,
            };
            let at = Checkpoint::Completed;
            cut(&s, &mut first(answered), args, Phase::IntentRecorded, at);
            let told = format!("{side} {name}");
            let State::Interrupted(line, kept) = saved(&s) else {
                panic!("{told}")
            };
            assert_eq!(kept, Some(choice), "{told}");
            assert_eq!((line.skip, line.running), (want.1, false), "{told}");
            // The data the first run made says nothing about the answer.
            s.put(DATA, "partial");
            let mut case = retry(false);
            let answer = case.run_install(&s, &["-Silent"], false);
            assert!(answer.is_ok(), "{told} {answer:?} {:?}", case.lines);
            assert_eq!(asked(&case), want, "{told}");
            assert!(!mapped(&s, "home", PENDING).exists(), "{told}");
            assert_eq!(path.exists(), side != "free", "{told}");
            drop(held);
        }
    }
}

/// The later answer is the one that counts, before the first run set anything up and after it, and a silent run after a
/// second cut goes on with it.
#[test]
fn turning_the_start_at_sign_in_around_after_a_cut_reaches_setup() {
    for phase in [
        Phase::Verified,
        Phase::IntentRecorded,
        Phase::Copying,
        Phase::SetupStarting,
        Phase::SetupAccepted,
        Phase::Checking,
    ] {
        for off in [true, false] {
            for again in [false, true] {
                let told = format!("{phase:?} {off} {again}");
                let args = |skip: bool| if skip { &["-SkipStartup"][..] } else { &[] };
                let s = seed(true);
                s.put(DATA, "partial");
                let at = Checkpoint::Completed;
                cut(&s, &mut first(true), args(!off), phase, at);
                let mut case = retry(true);
                if again {
                    // Past what puts the first run back, which goes over its own phases again.
                    let next = Phase::MovePlanned;
                    cut(&s, &mut case, args(off), next, at);
                    let State::Interrupted(line, choice) = saved(&s) else {
                        panic!("{told}")
                    };
                    assert_eq!((line.skip, choice), (off, Some(Choice::Set)), "{told}");
                    case = retry(false);
                    let answer = case.run_install(&s, &["-Silent"], false);
                    assert!(answer.is_ok(), "{told} {answer:?} {:?}", case.lines);
                } else {
                    let answer = case.run_install(&s, args(off), false);
                    assert!(answer.is_ok(), "{told} {answer:?} {:?}", case.lines);
                }
                assert_eq!(asked(&case), (false, off, false), "{told}");
                assert_eq!(fs::read(s.path("disabled")).unwrap(), [u8::from(off)]);
                assert!(!mapped(&s, "home", PHASE).exists(), "{told}");
            }
        }
    }
}

/// An older version's installer leaves its line and no record of ours.
#[test]
fn an_answer_against_the_line_of_an_older_installer_reaches_setup() {
    for off in [true, false] {
        let s = seed(true);
        s.put(DATA, "partial");
        s.put(
            &format!(r"home\{PENDING}"),
            format!("first stopped-set {} ", if off { "on" } else { "off" }),
        );
        let mut case = retry(true);
        let args: &[&str] = if off { &["-SkipStartup"] } else { &[] };
        let answer = case.run_install(&s, args, false);
        assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
        assert_eq!(asked(&case), (false, off, false));
    }
}

/// An update keeps what it finds. Only a run that is told to skip the start at sign-in changes it.
#[test]
fn an_update_told_to_skip_the_start_after_a_cut_does() {
    let s = seed(false);
    let mut before = scenario(false);
    let at = Checkpoint::Completed;
    cut(
        &s,
        &mut before,
        &["-AllowEditionChange"],
        Phase::SetupAccepted,
        at,
    );
    for (args, want) in [
        (&["-AllowEditionChange", "-SkipStartup"][..], true),
        (&["-AllowEditionChange"], false),
    ] {
        let mut case = retry(!want);
        case.problem = "later";
        let answer = case.run_install(&s, args, false);
        assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
        assert_eq!(asked(&case).1, want);
        assert!(asked(&case).0);
    }
}
