//! tests/test_gui_setup_start.py supplies the scratch installation, wrapper and recording stand-in.
use super::*;
use std::{env, fmt::Write as _, fs};

fn path(name: &str) -> PathBuf {
    PathBuf::from(env::var_os(name).unwrap())
}

pub(super) fn launch_stub(plan: &Spawn, stub: &[u8]) -> Result<Child, SpawnError> {
    // No downloaded program. Only the test's recorder or its deliberately truncated header.
    assert_eq!(fs::read(&plan.argv()[0]).unwrap(), stub);
    SystemStarter.start_listed(plan)
}

#[test]
#[ignore = "called by test_gui_setup_start with its scratch plugin"]
fn scratch_handover() {
    let mut said = String::new();
    writeln!(said, "host\t{}", std::process::id()).unwrap();
    let mode = env::var("CAR_SCENARIO").unwrap();
    let stub = fs::read(path("CAR_PROGRAM")).unwrap();
    if mode == "twice" {
        let start = Start::new(
            &env::temp_dir(),
            vec!["-Update".into(), "-AskFirst".into()],
            None,
        )
        .unwrap();
        // The bootstrap says a path in whole names, whatever TEMP is spelled with.
        let exe = car_platform::setup::temp()
            .join(format!("codex-auto-resume-{}", start.token()))
            .join("unpacked/setup.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, &stub).unwrap();
        let (tx, rx) = mpsc::channel();
        for choice in env::var("CAR_ANSWERS").unwrap().split(',') {
            let send = tx.clone();
            start.start(
                &format!(
                    "{} -Handover update -Edition standard",
                    exe.display().to_string().replace('/', "\\")
                ),
                choice == "yes",
                |plan| launch_stub(plan, &stub),
                move |s| send.send(s.to_owned()).unwrap(),
                |s| panic!("{s}"),
            );
        }
        drop(tx);
        said.clear();
        loop {
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(line) => writeln!(said, "answer\t{line}").unwrap(),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(e) => panic!("{e}"),
            }
        }
    } else {
        let home = path("CAR_HOME");
        let window = tests::Window::answering(mode == "yes");
        let mut request = Request::update("9.9.9", false, Some("pending".into()));
        let hurried = mode == "hurried";
        if hurried || mode == "silent" {
            request.flags.truncate(1);
        }
        let mut talk =
            (mode != "silent").then(|| Talk::new(&home, &request, &window, &|_| None).unwrap());
        if let Some(t) = &mut talk {
            t.stand_in = Some(stub);
        }
        let plan = plan(
            &pwsh::executable().unwrap(),
            &home,
            &request,
            talk.as_ref().map(|t| t.start.token()),
        )
        .unwrap();
        let child = SystemStarter.start_listed(&plan).unwrap();
        let limit = if hurried {
            Duration::from_millis(1)
        } else {
            Duration::from_secs(240)
        };
        let output = follow(child, limit, talk).unwrap();
        if hurried {
            let handed = path("CAR_HANDED");
            let until = Instant::now() + Duration::from_secs(120);
            while Instant::now() < until {
                if handed.exists()
                    && !fs::read_dir(env::temp_dir()).unwrap().flatten().any(|f| {
                        f.file_name()
                            .to_string_lossy()
                            .starts_with("codex-auto-resume-")
                    })
                {
                    said.push_str("meanwhile\thanded over\n");
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        match output.end {
            End::Done(code) => writeln!(said, "ran\tdone\ncode\t{code}").unwrap(),
            End::Running => said.push_str("ran\trunning\n"),
            _ => panic!("{output:?}"),
        }
        for line in window.heard() {
            writeln!(said, "heard\t{line}").unwrap();
        }
        for line in output.printed.lines() {
            writeln!(said, "printed\t{line}").unwrap();
        }
        writeln!(said, "errors\t{}", output.errors.replace(['\n', '\r'], " ")).unwrap();
    }
    fs::write(path("CAR_SAID"), said).unwrap();
}

/// The installation under the test's own lock; everything else of it is the product's.
fn apart(home: &Path, archive: &start::Placed, said: &mut dyn FnMut(&str)) -> Option<i32> {
    install_with(home, archive, &lock(), said)
}
fn lock() -> place::Installer {
    let lock = env::var("CAR_PROOF_LOCK").unwrap();
    assert!(lock.starts_with(r"Local\car-double-"));
    place::Installer::apart(&lock)
}

/// What the Dashboard has for itself, in KiB: now, and the most so far.
fn memory() -> String {
    let (now, most) = car_platform::ownprocess::memory().unwrap();
    format!("{} {}", now / 1024, most / 1024)
}

#[test]
#[ignore = "called by test_dashboard_place, which puts this program where the Dashboard of a scratch installation is"]
fn scratch_update() {
    let said = car_machine::stack::run_deep(|| {
        let home = home().unwrap();
        let window = tests::Window::answering(true);
        let request = Request::update(&env::var("CAR_TO").unwrap(), false, None);
        let mut talk = Talk::new(&home, &request, &window, &|_| None).unwrap();
        talk.place = apart;
        let shell = pwsh::executable().unwrap();
        let plan = plan(&shell, &home, &request, Some(talk.start.token())).unwrap();
        let mut said = format!("memory\t{}\n", memory());
        let child = SystemStarter.start_listed(&plan).unwrap();
        let output = follow(child, request.limit(), Some(talk)).unwrap();
        writeln!(said, "memory\t{}", memory()).unwrap();
        writeln!(said, "end\t{:?}", output.end).unwrap();
        for line in window.heard() {
            writeln!(said, "heard\t{line}").unwrap();
        }
        for line in output.printed.lines() {
            writeln!(said, "printed\t{line}").unwrap();
        }
        said
    });
    fs::write(path("CAR_SAID"), said).unwrap();
}

#[test]
#[ignore = "called by test_dashboard_place: an archive that is unpacked already, for an installation another run was cut in"]
fn scratch_place() {
    let said = car_machine::stack::run_deep(|| {
        let archive = place::Archive {
            root: &path("CAR_STAGE"),
            home: &path("CODEX_AUTO_RESUME_PLUGIN_HOME"),
            picked: false,
            skip_startup: false,
        };
        let mut said = String::new();
        let ended = place::place(&archive, &lock(), &mut |line| {
            writeln!(said, "heard\t{line}").unwrap();
        });
        writeln!(said, "end\t{ended:?}").unwrap();
        said
    });
    fs::write(path("CAR_SAID"), said).unwrap();
}
