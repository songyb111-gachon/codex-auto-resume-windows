use super::*;

fn cut(s: &Scratch, case: &mut Case, args: &[&str], phase: Phase, point: Checkpoint) {
    let path = mapped(s, "home", PHASE);
    let flag = Rc::new(Cell::new(false));
    let seen = flag.clone();
    let _guard = crate::points::observe(move |action, name| {
        if action == "published" && name == PHASE {
            let p = Coordinator::read(&fs::read(&path).unwrap())
                .unwrap()
                .progress;
            if p.phase == phase && p.checkpoint == point {
                seen.set(true);
                return Err(Unreadable::Denied);
            }
        }
        Ok(())
    });
    case.run_install(s, args, false).unwrap_err();
    assert!(flag.get(), "{:?}", case.lines);
}

#[test]
fn off_is_durable_before_pending() {
    for point in [Checkpoint::Intent, Checkpoint::Completed] {
        let s = seed(true);
        cut(
            &s,
            &mut scenario(true),
            &["-SkipStartup"],
            Phase::IntentRecorded,
            point,
        );
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, &["-Silent"], false).unwrap();
        assert!(
            case.calls.iter().any(|r| matches!(
                r,
                Role::Setup {
                    skip_startup: true,
                    ..
                }
            )),
            "{:?}",
            case.calls
        );
    }
}

#[test]
fn accepted_setup_needs_current_watchership() {
    for phase in [
        Phase::SetupAccepted,
        Phase::Committing,
        Phase::Checking,
        Phase::Complete,
    ] {
        for status in [1, 2, 0] {
            let s = seed(false);
            let mut original = scenario(false);
            original.setup = 0;
            cut(&s, &mut original, ARGS, phase, Checkpoint::Completed);
            let mut case = Case {
                recover: true,
                running: status,
                ..Default::default()
            };
            let result = case.run_install(&s, ARGS, false).unwrap();
            assert!(
                case.calls.contains(&Role::WatcherRunning),
                "{phase:?} {result:?}"
            );
            assert_eq!(
                records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
                if status == 0 {
                    records::State::Clear
                } else {
                    records::State::OwedStart
                }
            );
        }
    }
}

#[test]
fn early_rollback_preserves_inherited_start() {
    for phase in [Phase::IntentRecorded, Phase::Quiescing] {
        let s = seed(false);
        s.put(
            &format!(r"home\{}", records::PENDING),
            "advanced running off 1.1.0",
        );
        let mut original = Case {
            running: 1,
            ..Default::default()
        };
        cut(&s, &mut original, ARGS, phase, Checkpoint::Completed);
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored);
        assert_eq!(
            records::pending(&Folder::open(&s.path("home")).unwrap(), "1.1.0").unwrap(),
            records::State::OwedStart
        );
    }
}

#[test]
fn incompatible_retries_leave_every_byte_in_place() {
    for mode in [
        "plugin",
        "version",
        "edition",
        "remove",
        "other desktop",
        "sid",
    ] {
        let s = seed(false);
        let mut args = ARGS.to_vec();
        if mode == "plugin" {
            args.extend(["-PluginName", "custom"]);
        }
        cut(
            &s,
            &mut scenario(false),
            &args,
            Phase::SetupAccepted,
            Checkpoint::Completed,
        );
        if mode == "sid" {
            let path = mapped(&s, "home", PHASE);
            let mut record = Coordinator::read(&fs::read(&path).unwrap()).unwrap();
            record.intent.user = "S-1-5-21-1-2-3-4".into();
            fs::write(path, record.bytes().unwrap()).unwrap();
        }
        if mode == "version" {
            s.put(&format!(r"payload\{MANIFEST}"), br#"{"version":"1.3.0"}"#);
        }
        if mode == "edition" {
            s.put(
                &format!(r"payload\app\src\{ADVANCED_PACKAGE}\__init__.py"),
                "extra",
            );
        }
        s.put(r"home\config\advanced.migrating.writing\private", "keep");
        let before = collect(&s.path("home"));
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        let args: &[&str] = match mode {
            "remove" => &["-Uninstall"],
            "other desktop" => &["-NoDesktopShortcut"],
            _ => ARGS,
        };
        assert!(case.run_install(&s, args, false).is_err(), "{mode}");
        assert!(
            case.lines
                .iter()
                .any(|l| l.contains("1.2.0") && l.contains("standard")),
            "{mode} {:?}",
            case.lines
        );
        assert!(case.calls.is_empty());
        assert_eq!(collect(&s.path("home")), before);
    }
}

#[test]
fn a_recreated_home_is_not_the_same_installation() {
    let s = seed(false);
    cut(
        &s,
        &mut scenario(false),
        ARGS,
        Phase::SetupAccepted,
        Checkpoint::Completed,
    );
    let original = s.path("home");
    fs::rename(&original, s.path("original")).unwrap();
    fs::create_dir(&original).unwrap();
    let folder = Folder::open(&original).unwrap();
    let mut phase = Coordinator::read(&fs::read(mapped(&s, "original", PHASE)).unwrap()).unwrap();
    // Model reuse of a file index without changing the original creation time.
    phase.intent.home = folder.identity().unwrap();
    s.put(&format!(r"home\{PHASE}"), phase.bytes().unwrap());
    s.put(&format!(r"home\{OWNER}"), records::owner::MARK);
    let before = collect(&original);
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    assert!(case.run_install(&s, ARGS, false).is_err());
    assert_eq!(before, collect(&original));
    assert!(case.lines.iter().any(|l| l.contains("1.2.0")));
}

#[test]
fn regained_obligation_survives_pending_retirement_before_untagging() {
    let s = seed(false);
    let mut original = scenario(false);
    original.setup = 0;
    cut(&s, &mut original, ARGS, Phase::Complete, Checkpoint::Intent);
    fs::remove_file(mapped(&s, "home", records::PENDING)).unwrap();
    assert!(mapped(&s, "home", records::TAG).exists());
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap();
    assert_eq!(
        records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
        records::State::OwedStart
    );
}
