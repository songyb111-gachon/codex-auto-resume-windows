//! The supervisor owns both the disposable profile and the child process.
//! No Rust unwinding, catch handler or worker cleanup runs at a cut.
#[path = "script_cut.rs"]
mod script_cut;
use super::*;
use std::cell::RefCell;
use std::io::Write;
use std::mem::ManuallyDrop;
use std::process::Stdio;
use std::rc::Rc;
use std::time::Instant;

const CHILD: &str = "CAR_DEPLOY_TEST_FORWARD_CUT";
const ARGS: &[&str] = &[
    "-AllowEditionChange",
    "-DeleteSavedAccounts",
    "-SkipStartup",
    "-DesktopShortcut",
];
fn flags(fresh: bool) -> &'static [&'static str] {
    if fresh { &[] } else { ARGS }
}

fn seed(fresh: bool) -> Scratch {
    let s = Scratch::new();
    prepare(&s, if fresh { "first" } else { "update" });
    if !fresh {
        extras(&s);
        s.put("registration", OLD);
        s.put("disabled", [1]);
        for name in REQUIRED[2..4].iter().chain(WATCHER.iter()) {
            s.put(&format!(r"home\{name}"), "old");
        }
        s.put(r"home\app\src\codex_auto_resume\__init__.py", "old");
        s.put(r"home\accounts\scratch", b"test");
        s.put(
            &format!(r"home\app\src\{ADVANCED_PACKAGE}\__init__.py"),
            b"old",
        );
        s.put(
            &format!(r"home\{}\advanced.sqlite", records::backup::SETTINGS),
            b"history",
        );
        s.put(r"home\config\sign-in-left.txt", b"off");
        s.put(r"home\config\edition-left.txt", b"advanced");
        s.put(r"home\.owned-by-codex-auto-resume", records::owner::MARK);
        s.put(r"home\.setup-claim", TOKEN);
    }
    s.put("untouched", b"not part of the installation");
    s
}

fn scenario(fresh: bool) -> Case {
    Case {
        interactive: !fresh,
        setup: if fresh { 2 } else { 4 },
        running: 1,
        ..Case::default()
    }
}

fn trace(fresh: bool) -> Vec<String> {
    let s = seed(fresh);
    let log = Rc::new(RefCell::new(vec![]));
    let events = Rc::clone(&log);
    let guard = crate::points::observe(move |action, name| {
        events.borrow_mut().push(format!("{action}:{name}"));
        Ok(())
    });
    let mut case = scenario(fresh);
    let result = case.run_install(&s, flags(fresh), false);
    assert!(result.is_ok(), "{result:?} {:?}", case.lines);
    assert_eq!(case.lines.contains(&M::AccountsDeleted.line().text), !fresh);
    drop(guard);
    let events = Rc::try_unwrap(log).unwrap().into_inner();
    let count = |action: &str, name: &str| {
        events
            .iter()
            .filter(|key| **key == format!("{action}:{name}"))
            .count()
    };
    for action in ["created", "flushed", "published"] {
        assert!(count(action, PHASE) >= INSTALL.0.len() * 2);
        assert_eq!(count(action, records::PENDING), if fresh { 3 } else { 2 });
        assert_eq!(count(action, JOURNAL), if fresh { 0 } else { 2 });
    }
    assert_eq!(count("retired", PHASE), 1);
    assert_eq!(count("deleted", "accounts"), usize::from(!fresh));
    assert_eq!(count("published", records::CHOICE), usize::from(fresh));
    events
}

#[test]
fn worker() {
    let Ok(call) = std::env::var(CHILD) else {
        return;
    };
    let mut fields = call.split(' ');
    let cut: usize = fields.next().unwrap().parse().unwrap();
    let fresh: bool = fields.next().unwrap().parse().unwrap();
    let name = fields.next().unwrap();
    let again = fields.collect::<Vec<_>>().join(" ");
    let recovering = !again.is_empty();
    assert!(
        name.strip_prefix("car-deploy-")
            .unwrap()
            .split('-')
            .all(|word| word.parse::<u32>().is_ok())
    );
    let s = ManuallyDrop::new(Scratch(car_platform::setup::temp().join(name)));
    assert_eq!(
        fs::read(s.path("untouched")).unwrap(),
        b"not part of the installation"
    );
    let signal = s.path("paused");
    let mut next = 0;
    let _guard = crate::points::observe(move |action, name| {
        let current = next;
        next += 1;
        if (!recovering && current == cut) || (recovering && format!("{action}:{name}") == again) {
            let mut file = fs::File::create_new(&signal).unwrap();
            write!(file, "{action}:{name}").unwrap();
            file.sync_all().unwrap();
            drop(file);
            std::thread::sleep(Duration::from_secs(60));
            panic!("supervisor did not stop the worker");
        }
        Ok(())
    });
    if recovering {
        recover::recovered(&s, fresh);
        panic!("missed recovery cut");
    }
    panic!(
        "missed cut {cut}: {:?}",
        scenario(fresh).run_install(&s, flags(fresh), false)
    );
}

fn stop_at(s: &Scratch, fresh: bool, index: usize, expected: &str) {
    let signal = s.path("paused");
    let second = if signal.exists() {
        fs::remove_file(&signal).unwrap();
        expected
    } else {
        ""
    };
    let name = s.0.file_name().unwrap().to_str().unwrap();
    let lock = s.lock();
    drop(lock.enter(|_| Ok(())).unwrap());
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "home::tests::forward::replacement::cuts::worker",
            "--nocapture",
        ])
        .env(CHILD, format!("{index} {fresh} {name} {second}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut ready = false;
    while start.elapsed() < Duration::from_secs(90) {
        if fs::read_to_string(&signal).is_ok_and(|v| v == expected) {
            ready = true;
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let busy = matches!(
        lock.enter(|_| Ok(())),
        Err(crate::transaction::EnterError::Refused(_))
    );
    let _ = child.kill();
    child.wait().unwrap();
    assert!(
        ready && busy,
        "cut {index}: wanted {expected}, saw {:?}",
        fs::read_to_string(&signal)
    );
    drop(
        lock.enter(|abandoned| {
            assert!(abandoned);
            Ok(())
        })
        .unwrap(),
    );
}

fn intact(s: &Scratch, fresh: bool) {
    assert_eq!(
        fs::read(s.path("untouched")).unwrap(),
        b"not part of the installation"
    );
    if fresh {
        return;
    }
    assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
    assert_eq!(
        fs::read(s.path(&format!(
            r"home\{}\advanced.sqlite",
            records::backup::SETTINGS
        )))
        .unwrap(),
        b"history"
    );
    let home = s.path("home");
    let record = fs::read(home.join(PHASE))
        .ok()
        .map(|v| Coordinator::read(&v).unwrap());
    if let Some(c) = &record {
        assert!(c.intent.skip_startup);
        assert_eq!(c.intent.source.as_ref().unwrap().version, "1.1.0");
        if c.progress.result.is_none() {
            assert!(s.path(r"home\accounts\scratch").exists());
            for (tree, name, bytes) in [
                ("app", REQUIRED[0], &b"old core"[..]),
                ("runtime", REQUIRED[1], &b"old runtime"[..]),
            ] {
                let aside = home.join(format!("{tree}.old-20260101121314"));
                assert!(!aside.join(tree).exists());
                if aside.exists() {
                    assert!(home.join(JOURNAL).exists());
                    let (_, leaf) = name.split_once('\\').unwrap();
                    assert_eq!(fs::read(aside.join(leaf)).unwrap(), bytes);
                } else {
                    assert_eq!(fs::read(home.join(name)).unwrap(), bytes);
                }
            }
        } else {
            assert_eq!(fs::read(home.join(MANIFEST)).unwrap(), NEW);
            assert_eq!(fs::read(home.join(DLL)).unwrap(), b"new");
        }
    }
}

#[path = "another.rs"]
mod another;
#[path = "answers.rs"]
mod answers;
#[path = "choices.rs"]
mod choices;
#[path = "committed.rs"]
mod committed;
#[path = "endings.rs"]
mod endings;
#[path = "first_start.rs"]
mod first_start;
#[path = "older.rs"]
mod older;
#[path = "recover.rs"]
mod recover;
#[path = "unusual.rs"]
mod unusual;
fn restart(s: &Scratch, fresh: bool) {
    let before = collect(&s.path("home"));
    // Retain the refusal checks for the forward-only entry. Every retry that can
    // proceed immediately now also enters through the recovery gate.
    let retry = fs::read(mapped(s, "home", PHASE)).ok().is_none_or(|bytes| {
        let p = Coordinator::read(&bytes).unwrap().progress;
        p.phase == Phase::Verified
            || (p.phase == Phase::Complete && p.checkpoint == Checkpoint::Completed)
    });
    let settled = fs::read(mapped(s, "home", PHASE))
        .ok()
        .is_some_and(|bytes| {
            let p = Coordinator::read(&bytes).unwrap().progress;
            p.phase == Phase::Complete && p.checkpoint == Checkpoint::Completed
        });
    let mut case = Case {
        recover: retry,
        running: 1,
        ..Default::default()
    };
    let answer = case.run_install(s, flags(fresh), false);
    if let Err(stop) = answer {
        assert_eq!(stop.code, 1);
        let record = Coordinator::read(&fs::read(mapped(s, "home", PHASE)).unwrap()).unwrap();
        let recovery = match record.progress.phase {
            Phase::TreesMoving | Phase::Copying | Phase::TreesCopied => Recovery::UndoCopy,
            Phase::RootsReplacing => Recovery::UndoMigration,
            Phase::SetupStarting | Phase::SetupAccepted if record.progress.result.is_none() => {
                Recovery::ResolveChild
            }
            Phase::SetupAccepted | Phase::Committing | Phase::Checking | Phase::Complete => {
                Recovery::FinishCommit
            }
            _ => Recovery::Reconcile,
        };
        assert_eq!(stop.recovery, Some(recovery), "{stop:?} {:?}", case.lines);
        assert!(case.calls.is_empty());
        assert!(!case.lines.contains(&M::AccountsDeleted.line().text));
        let stable = |files: Vec<(PathBuf, Vec<u8>)>| {
            files
                .into_iter()
                .filter(|(path, _)| !path.to_string_lossy().ends_with(".writing"))
                .collect::<Vec<_>>()
        };
        assert_eq!(stable(before), stable(collect(&s.path("home"))));
        // Exercise genuine recovery on the other archive before restoring it.
        let unchanged = collect(&s.path("home"));
        case.recover = true;
        s.put(&format!(r"payload\{MANIFEST}"), br#"{"version":"1.3.0"}"#);
        assert!(
            case.run_install(s, &[], false)
                .unwrap_err()
                .recovery
                .is_some()
        );
        assert!(case.calls.is_empty());
        assert_eq!(unchanged, collect(&s.path("home")));
        assert!(
            case.lines
                .iter()
                .any(|l| l.contains("1.2.0") && l.contains("standard"))
        );
        assert!(!case.lines.contains(&M::AccountsDeleted.line().text));
    } else {
        recover::consistent(s, fresh, false);
        if settled && case.running != 0 {
            assert!(case.calls.contains(&Role::WatcherRunning));
            assert_eq!(
                records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
                records::State::OwedStart
            );
        }
        if settled {
            assert!(
                !case
                    .calls
                    .iter()
                    .any(|role| matches!(role, Role::Setup { .. }))
            );
            case.run_install(s, flags(fresh), false).unwrap();
        }
        assert!(!mapped(s, "home", PHASE).exists());
        assert_eq!(fs::read(mapped(s, "home", MANIFEST)).unwrap(), NEW);
        if !fresh {
            assert!(case.calls.iter().any(|role| matches!(
                role,
                Role::Setup {
                    skip_startup: true,
                    ..
                }
            )));
        }
    }
    intact(s, fresh);
    if mapped(s, "home", PHASE).exists() {
        s.put(&format!(r"payload\{MANIFEST}"), NEW);
        recover::recovered(s, fresh);
    }
}

#[test]
fn cuts_are_observable() {
    for fresh in [true, false] {
        let events = trace(fresh);
        eprintln!("fresh={fresh} {} events", events.len());
        for name in ["locked:", "launch:setup", "exit:setup", "doctor:"] {
            assert!(events.iter().any(|e| e == name));
        }
        let s = seed(fresh);
        let index = events.iter().position(|e| e == "launch:setup").unwrap();
        stop_at(&s, fresh, index, &events[index]);
        intact(&s, fresh);
        if !fresh {
            script_cut::compare(
                &s,
                &events[..index],
                &format!("published:{}", records::KEPT),
            );
        }
        restart(&s, fresh);
    }
}

#[test]
fn restart_at_every_publication_and_operation() {
    for fresh in [true, false] {
        let events = trace(fresh);
        for (i, event) in events.iter().enumerate() {
            if i % 20 == 0 {
                eprintln!("fresh={fresh} cut {i} of {}", events.len());
            }
            let s = seed(fresh);
            stop_at(&s, fresh, i, event);
            intact(&s, fresh);
            if !fresh {
                script_cut::compare(&s, &events[..i], event);
            }
            restart(&s, fresh);
        }
    }
}

#[test]
fn every_phase_refuses_a_failed_publication() {
    use std::cell::Cell;
    let positions = Rc::new(RefCell::new(Vec::new()));
    let saved = Rc::clone(&positions);
    let baseline = seed(false);
    let active = mapped(&baseline, "home", PHASE);
    let guard = crate::points::observe(move |action, name| {
        if action == "published" && name == PHASE {
            let c = Coordinator::read(&fs::read(&active).unwrap()).unwrap();
            saved
                .borrow_mut()
                .push((c.progress.phase, c.progress.checkpoint));
        }
        Ok(())
    });
    scenario(false).run_install(&baseline, ARGS, false).unwrap();
    drop(guard);
    for stage in INSTALL.0 {
        let s = seed(false);
        let index = positions
            .borrow()
            .iter()
            .position(|&pair| pair == (stage.phase, Checkpoint::Intent))
            .unwrap();
        let mut writes = 0;
        let phase = stage.phase;
        let failed = Rc::new(Cell::new(false));
        let indicator = Rc::clone(&failed);
        let guard = crate::points::observe(move |action, name| {
            if action == "flushed" && name == PHASE {
                writes += 1;
                if writes == index + 1 {
                    indicator.set(true);
                    return Err(Unreadable::System(112));
                }
            }
            Ok(())
        });
        let mut case = scenario(false);
        let stopped = case.run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        assert!(failed.get(), "{phase:?} {:?}", case.lines);
        assert_eq!(stopped.code, 1);
        intact(&s, false);
        if matches!(
            phase,
            Phase::Verified
                | Phase::IntentRecorded
                | Phase::Quiescing
                | Phase::Prepared
                | Phase::MovePlanned
                | Phase::TreesMoving
        ) {
            assert_eq!(
                fs::read(mapped(&s, "home", REQUIRED[0])).unwrap(),
                b"old core"
            );
        }
        if !matches!(phase, Phase::Checking | Phase::Complete) {
            assert!(s.path(r"home\accounts\scratch").exists());
        }
        restart(&s, false);
    }
}
