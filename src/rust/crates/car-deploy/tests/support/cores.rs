use super::*;
use crate::output::Stream as Side;

fn places(root: &Path) -> Places {
    let set = |name: &str, value: &str| (OsString::from(name), OsString::from(value));
    Places {
        asks: None,
        payload: root.join("payload"),
        home: root.join("home"),
        environment: vec![
            set("PATH", "kept"),
            set("codex_auto_resume_progress_lines", "stale"),
            set("CODEX_AUTO_RESUME_SETUP_SAYS_STARTED_AGAIN", "stale"),
        ],
    }
}
fn folder(name: &str) -> PathBuf {
    let path =
        car_platform::setup::temp().join(format!("car-deploy-cores-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[derive(Default)]
struct Lines(Vec<(Side, String)>);
impl Output for Lines {
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = event {
            self.0.push((line.stream, line.text));
        }
        // A reader that has gone never ends what it was told about.
        Err(Unreadable::Changed)
    }
}

/// Every command, in the order of words install.ps1 gives plugin_setup.py.
#[test]
fn every_question_has_the_words_of_the_script() {
    let say = |role| words(role).join(" ");
    let setup = |keep, skip_startup, stopped, from| Role::Setup {
        keep,
        skip_startup,
        stopped,
        from,
    };
    let from = Some(crate::request::Edition::Advanced);
    for (role, line) in [
        (setup(false, false, false, None), "setup"),
        (
            setup(true, true, true, from),
            "setup --keep-state --edition-from advanced --no-startup --watcher-was-stopped",
        ),
        (Role::Convert { schema: 5 }, "prepare-change schema5"),
        (
            Role::Convert { schema: 3 },
            "downgrade-state --to 3 --stop-watcher",
        ),
        (Role::PrepareChange, "prepare-change edition"),
        (Role::Shortcut { make: false }, "desktop-shortcut remove"),
        (Role::Uninstall(Removal::Purge), "uninstall --purge"),
    ] {
        assert_eq!(say(role), line);
    }
}

/// The hints reach the one call they are meant for: no other program of the run, and nothing it starts, inherits one.
#[test]
fn a_hint_reaches_its_own_call_alone() {
    let here = places(Path::new(r"C:\scratch"));
    let names = |role, counted, negotiated| -> Vec<String> {
        here.environment(role, counted, negotiated)
            .into_iter()
            .map(|(name, value)| {
                assert!(name == "PATH" || value == "1", "{name:?}");
                name.into_string().unwrap()
            })
            .collect()
    };
    assert_eq!(names(Role::Stop, true, false), ["PATH", ENGLISH]);
    assert_eq!(
        names(Role::Doctor, true, false),
        ["PATH", ENGLISH, PROGRESS]
    );
    assert_eq!(names(Role::Doctor, false, false), ["PATH", ENGLISH]);
    assert_eq!(
        names(Role::Uninstall(Removal::Keep), true, false),
        ["PATH", ENGLISH, KEEP_ENTRY_ENV]
    );
    let setup = Role::Setup {
        keep: true,
        skip_startup: false,
        stopped: false,
        from: None,
    };
    let mut all = vec!["PATH", ENGLISH, PROGRESS];
    all.extend(NEGOTIATED);
    assert_eq!(names(setup, true, true), all);
}

/// `claim-home`'s lines: its names go on as it gave them, and a program that said nothing is not an answer.
#[test]
fn a_claim_is_read_as_the_script_reads_it() {
    assert!(
        matches!(claimed(0, "claimed\r\nC:\\home\r\n"), ClaimReply::Owned(h) if h == r"C:\home")
    );
    assert!(matches!(claimed(1, ""), ClaimReply::NoAnswer(1)));
    assert!(matches!(claimed(7, "not-owned\n"), ClaimReply::NoAnswer(7)));
    let names = |said: &str| match claimed(1, said) {
        ClaimReply::Foreign(names) => names,
        _ => panic!("{said}"),
    };
    assert_eq!(
        names("not-owned\nC:\\home\nApp\nnotes.txt\n"),
        ["App", "notes.txt"]
    );
    assert!(names("not-owned\nC:\\home\n").is_empty());
    assert!(matches!(
        claimed(1, "second-installation\nRunning two watchers\n  D:\\other\n"),
        ClaimReply::Second(path) if path == r"D:\other"
    ));
}

/// The core of an installation is gone and the archive's would stand in for it: whoever answers for that one is asked here
/// too, and nothing of the archive starts.
#[test]
fn a_core_the_installation_lost_is_not_replaced_by_a_start_of_the_archives() {
    fn answers(asked: &Asked<'_>) -> Option<Reply> {
        assert!(asked.home.unwrap().ends_with("home"));
        let code = (asked.words == ["watcher-running"]).then_some(5)?;
        Some(Reply {
            code,
            ..Reply::failed()
        })
    }
    let root = folder("lost");
    let mut here = places(&root);
    here.asks = Some(answers);
    std::fs::create_dir_all(here.home.join(r"app\bin")).unwrap();
    std::fs::create_dir_all(here.payload.join(CORE).parent().unwrap()).unwrap();
    std::fs::write(here.payload.join(CORE), "not a program").unwrap();
    let proof = VerifiedHome {
        root: home::canonical(&here.home).unwrap(),
        home: None,
    };
    let refusals = Refusals::default();
    let registry = car_platform::registry::FakeRegistry::new();
    let mut cores = Cores::new(&here, &refusals, |_, _| false, &registry);
    let mut out = Lines::default();
    for source in [Source::Installed(&proof), Source::Archive] {
        assert_eq!(cores.run(source, Role::WatcherRunning, &mut out), Ok(5));
    }
    assert!(out.0.is_empty(), "{:?}", out.0);
    std::fs::remove_dir_all(&root).unwrap();
}

/// A core that is gone is said once, whoever asks and however often, and is a failure each time.
#[test]
fn a_core_that_is_gone_is_said_once() {
    let root = folder("gone");
    let here = places(&root);
    let refusals = Refusals::default();
    let registry = car_platform::registry::FakeRegistry::new();
    let mut cores = Cores::new(&here, &refusals, |_, _| false, &registry);
    let mut out = Lines::default();
    for role in [Role::WatcherRunning, Role::Stop] {
        assert_eq!(cores.run(Source::Archive, role, &mut out), Ok(1));
    }
    assert_eq!(out.0.len(), 3, "{:?}", out.0);
    assert_eq!(
        out.0[0].1,
        "  [x]  A security program on this PC may have stopped or removed codex-auto-resume.exe: the file was there and is gone."
    );
    assert!(
        here.trusted(&refusals, plugin::Core::Archive, Path::new(r"C:\codex.exe"))
            .is_err()
    );
    assert!(refusals.take().is_empty(), "said already");
    let home = Folder::open(&root).unwrap();
    assert!(
        cores.claim(&home).is_err(),
        "another folder than this run's"
    );
    drop(home);
    std::fs::remove_dir_all(root).unwrap();
}

/// The health check is of the installed program: where that is gone no other core answers for it, and it is no answer.
#[test]
fn a_health_check_asks_the_installed_program_alone() {
    let root = folder("check");
    let here = places(&root);
    let payload = here.payload.join(CORE);
    std::fs::create_dir_all(payload.parent().unwrap()).unwrap();
    std::fs::write(&payload, b"").unwrap();
    std::fs::create_dir_all(here.home.join(r"app\bin")).unwrap();
    let refusals = Refusals::default();
    let registry = car_platform::registry::FakeRegistry::new();
    let mut cores = Cores::new(&here, &refusals, |_, _| false, &registry);
    let mut out = Lines::default();
    let proof = VerifiedHome {
        root: home::canonical(&here.home).unwrap(),
        home: None,
    };
    let answer = cores.run(Source::Installed(&proof), Role::Doctor, &mut out);
    assert!(answer.is_err(), "{answer:?}");
    assert!(out.0[0].1.ends_with("the file was there and is gone."));
    std::fs::remove_dir_all(root).unwrap();
}

/// The version that is being left is asked in the folder it was moved to. Where its program is gone nobody answers for it.
#[test]
fn what_was_moved_aside_is_asked_there_alone() {
    let root = folder("aside");
    let here = places(&root);
    for core in [here.payload.join(CORE), here.home.join(CORE)] {
        std::fs::create_dir_all(core.parent().unwrap()).unwrap();
        std::fs::write(&core, b"").unwrap();
    }
    let moved = here.home.join(r"app.old-20260101121314\bin");
    std::fs::create_dir_all(&moved).unwrap();
    let refusals = Refusals::default();
    let registry = car_platform::registry::FakeRegistry::new();
    let mut cores = Cores::new(&here, &refusals, |_, _| false, &registry);
    let mut out = Lines::default();
    let of = |root| VerifiedHome { root, home: None };
    let (proof, other) = (
        of(home::canonical(&here.home).unwrap()),
        of(home::canonical(&here.payload).unwrap()),
    );
    let stamp = Stamp::parse("20260101121314").unwrap();
    let place = here.aside(&proof, stamp).unwrap();
    assert_eq!(Path::new(&place).parent(), Some(moved.as_path()));
    assert!(here.aside(&other, stamp).is_err());
    let answer = cores.run(Source::Aside(&proof, stamp), Role::PrepareChange, &mut out);
    assert_ne!(answer, Ok(0));
    assert!(out.0[0].1.ends_with("the file was there and is gone."));
    std::fs::remove_dir_all(root).unwrap();
}

fn command(line: &str) -> Child {
    let shell = car_platform::setup::system_directory()
        .unwrap()
        .join("cmd.exe");
    let mut argv = vec![shell.to_str().unwrap().to_owned(), "/d".into(), "/c".into()];
    argv.extend(line.split(' ').map(str::to_owned));
    let request = Spawn::new(argv).with_streams(Stream::Null, Stream::Piped, Stream::Null);
    SystemStarter.start_listed(&request).unwrap()
}

/// Lines come indented, the code is the program's own, and something it left running with its pipe holds nothing up.
#[test]
fn the_relay_ends_with_its_program() {
    let mut out = Lines::default();
    assert_eq!(
        relay(&mut command("echo one& echo two& exit 5"), &mut out),
        Ok(5)
    );
    let said: Vec<_> = out.0.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(said, ["    one", "    two"]);

    let began = Instant::now();
    let left = "start /b ping -n 40 127.0.0.1";
    assert_eq!(relay(&mut command(left), &mut Lines::default()), Ok(0));
    assert!(
        began.elapsed() < Duration::from_secs(30),
        "{:?}",
        began.elapsed()
    );
}

/// The setup is named by its own handle, and only that one is waited for.
#[test]
fn a_setup_is_waited_for_by_its_own_name() {
    let root = folder("setup");
    let here = places(&root);
    let refusals = Refusals::default();
    let registry = car_platform::registry::FakeRegistry::new();
    let mut cores = Cores::new(&here, &refusals, |_, _| false, &registry);
    let child = command("echo watcher: running& exit 4");
    let who = Identity {
        pid: child.id(),
        created: child_created(&child).unwrap(),
    };
    cores.setup = Some((who, child));
    let other = Identity {
        created: who.created + 1,
        ..who
    };
    let mut out = Lines::default();
    assert_eq!(cores.wait_setup(other, &mut out), Err(Unreadable::Changed));
    assert_eq!(cores.wait_setup(who, &mut out), Ok(4));
    assert_eq!(out.0[0].1, "    watcher: running");
    assert_eq!(cores.wait_setup(who, &mut out), Err(Unreadable::Invalid));
    std::fs::remove_dir_all(root).unwrap();
}
