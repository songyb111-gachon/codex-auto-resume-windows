use super::*;
use crate::plugin::transport::Native;
use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = car_platform::setup::temp()
            .join(format!("car-deploy-entry-{}-{id}", std::process::id()));
        for folder in ["profile", "archive/install"] {
            fs::create_dir_all(path.join(folder)).unwrap();
        }
        fs::write(path.join("archive/install/install.ps1"), "# script").unwrap();
        Self(path)
    }
    fn lock(&self) -> String {
        let name = self.0.file_name().unwrap().to_str().unwrap();
        format!(r"Local\car-deploy-test-{name}")
    }
    fn home(&self) -> PathBuf {
        self.0.join("profile").join(DATA_FOLDER)
    }
    fn call(&self, more: &[(&str, &str)]) -> Call {
        let mut environment: Vec<(OsString, OsString)> =
            vec![("userprofile".into(), self.0.join("profile").into())];
        environment.extend(more.iter().map(|(n, v)| ((*n).into(), (*v).into())));
        Call {
            script: self.0.join("archive/install/install.ps1"),
            switches: vec!["-Silent".into()],
            environment,
        }
    }
    fn run(&self, call: &Call) -> (i32, Vec<String>) {
        let mut said = Vec::new();
        let outside = Outside {
            asks: None,
            reads: |_, _| false,
            registry: &car_platform::registry::FakeRegistry::new(),
            codex: Native(&|_, _| panic!("no engine was found")),
        };
        let code = install(
            &Installer::scratch(&self.lock()),
            call,
            outside,
            &mut |line| said.push(line.text.clone()),
        );
        (code, said)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An older pick calls this script on the thread that holds the lock: it is let in, and the lock is still its own
/// afterwards. Another installer finds it taken the whole time.
#[test]
fn the_thread_that_holds_the_lock_is_let_in_and_holds_it_still() {
    let s = Scratch::new();
    let pick = Installer::scratch(&s.lock());
    let held = pick.enter(|_| Ok(())).unwrap();
    let other = || {
        let lock = s.lock();
        std::thread::spawn(move || Installer::scratch(&lock).enter(|_| Ok(())).is_err())
            .join()
            .unwrap()
    };
    assert!(other());
    let (code, said) = s.run(&s.call(&[]));
    assert_eq!(code, 1);
    assert_eq!(said.last().unwrap(), &M::MissingPayload.line().text);
    assert!(other(), "the caller holds what it held before");

    let theirs = s.lock();
    let (name, archive) = (s.lock(), s.call(&[]));
    assert_eq!(name, theirs);
    let busy = std::thread::spawn(move || {
        let mut said = Vec::new();
        let outside = Outside {
            asks: None,
            reads: |_, _| false,
            registry: &car_platform::registry::FakeRegistry::new(),
            codex: Native(&|_, _| panic!()),
        };
        let code = install(&Installer::scratch(&name), &archive, outside, &mut |line| {
            said.push(line.text.clone())
        });
        (code, said)
    })
    .join()
    .unwrap();
    assert_eq!(
        busy,
        (
            1,
            [M::Busy, M::WaitForInstall].map(|m| m.line().text).to_vec()
        )
    );
    drop(held);
    assert!(!other());
}

/// A refusal before anything is claimed leaves no folder behind, and a folder that was there stays.
#[test]
fn a_refusal_before_the_claim_leaves_nothing_behind() {
    let s = Scratch::new();
    fs::create_dir(s.0.join("archive/payload")).unwrap();
    for there in [false, true] {
        if there {
            fs::create_dir(s.home()).unwrap();
        }
        let (code, said) = s.run(&s.call(&[]));
        assert_eq!(code, 1);
        assert!(said.contains(&M::MissingCodex.line().text), "{said:?}");
        assert_eq!(s.home().exists(), there);
    }
    let inside = s.0.join(r"profile\AppData\Local\ours");
    let (code, said) = s.run(&s.call(&[(HOME, inside.to_str().unwrap())]));
    assert_eq!((code, said.last()), (1, Some(&M::Unclaimed.line().text)));
    assert!(!inside.exists());
}

/// The bootstrap's word about what it decided to replace: one that cannot be read refuses, and nothing is made.
#[test]
fn a_damaged_expectation_refuses() {
    let s = Scratch::new();
    fs::create_dir(s.0.join("archive/payload")).unwrap();
    for text in [
        "",
        "{",
        r#"{"edition":"other","version":""}"#,
        r#"{"version":7}"#,
    ] {
        fs::write(s.0.join("archive").join(EXPECTED), text).unwrap();
        let (code, said) = s.run(&s.call(&[]));
        assert_eq!(code, 1, "{text}");
        assert!(said.contains(&M::Changed.line().text), "{text} {said:?}");
        assert!(!s.home().exists());
    }
    let text = r#"{"edition":"advanced","version":"0.6.30","pending":"first off"}"#;
    let read = Expected::read(["\u{feff}", text].concat().as_bytes()).unwrap();
    let home = read.home().unwrap();
    assert_eq!(home.edition, Some(Edition::Advanced));
    assert_eq!((home.version, home.manifest), ("0.6.30", None));
    assert_eq!(home.pending, Some("first off"));
}

/// Nothing this run starts inherits what was said to it alone.
#[test]
fn what_was_said_to_this_run_goes_no_further() {
    let s = Scratch::new();
    let own = [
        PROGRESS, HANDED, SIGN_IN, CLAIMED[0], CLAIMED[1], CLAIMED[2],
    ];
    let mut said: Vec<(String, &str)> = own.map(|n| (n.to_lowercase(), "1")).into();
    said.push((STARTER.into(), "12"));
    let pairs: Vec<(&str, &str)> = said.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    let given = Variables(s.call(&pairs).environment);
    let left: Vec<_> = given
        .for_others()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(left, ["userprofile", STARTER]);
    assert_eq!(given.given(PROGRESS), Some(OsStr::new("1")));
}

/// This PC's own clock, with its distance from UTC, as the journals of every version hold it.
#[test]
fn a_moment_is_written_as_get_date_writes_it() {
    let (stamp, written) = moment().unwrap();
    let digits: String = written[..19].chars().filter(char::is_ascii_digit).collect();
    assert_eq!(digits, stamp.digits());
    let shell = car_platform::setup::system_directory()
        .unwrap()
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    let asked = car_platform::spawn::Spawn::new([
        shell.to_str().unwrap(),
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Get-Date -Format 'yyyy-MM-ddTHH:mm:ssK'",
    ])
    .with_streams(
        car_platform::spawn::Stream::Null,
        car_platform::spawn::Stream::Piped,
        car_platform::spawn::Stream::Null,
    );
    let output = car_platform::job::run_tree(&asked, std::time::Duration::from_secs(60))
        .unwrap()
        .unwrap();
    let theirs = String::from_utf8(output.stdout).unwrap();
    let theirs = theirs.trim();
    assert_eq!(theirs.len(), written.len());
    assert_eq!(theirs[19..], written[19..], "the same distance from UTC");
    assert!(theirs[..16] >= written[..16]);
}

/// What a bootstrap writes beside the program it starts (tests/test_setup_again.py runs it), against the same home a moment
/// later: an interrupted installation is that home as long as its line stands.
#[test]
fn the_expectations_a_bootstrap_writes_hold_the_home_to_what_it_saw() {
    use crate::request::ObservedHome;
    let seen = |pending| ObservedHome {
        edition: Some(Edition::Standard),
        pending,
        ..Default::default()
    };
    for (written, ours) in [
        // Without a program and a manifest, as an older installer sees it, and without the manifest alone.
        (
            r#"{"version":null,"edition":"standard","pending":"standard stopped on 0.6.28","manifest":null}"#,
            true,
        ),
        (
            r#"{"version":"","edition":"standard","pending":"standard stopped on 0.6.28"}"#,
            true,
        ),
        (
            r#"{"version":"","edition":"standard","pending":"standard running on 0.6.28"}"#,
            false,
        ),
        (r#"{"version":"0.6.28","edition":"standard"}"#, false),
        (r#"{"version":"","edition":"advanced"}"#, false),
    ] {
        let expected = Expected::read(written.as_bytes()).unwrap();
        let home = expected.home().unwrap();
        assert_eq!(
            home.matches(&seen(Some("standard stopped on 0.6.28"))),
            ours,
            "{written}"
        );
        // The line has gone: the installation was finished, or taken away, by somebody else.
        assert!(!home.matches(&seen(None)), "{written}");
    }
}

/// A person reads the log.
#[test]
fn a_program_that_was_silent_is_said_to_have_been_silent() {
    assert_eq!(
        reason(Fault::Unreadable(Unreadable::TimedOut)),
        "codex-auto-resume.exe did not answer within 3 minutes."
    );
    // The words the log already has for Codex.
    let codex = M::TimedOut(3).line().text;
    assert!(codex.starts_with("  [!]  Codex did not answer within 3 minutes"));
}

#[test]
fn no_fault_is_told_by_its_name_in_the_program() {
    use Unreadable::*;
    let denied = car_platform::win::reason(&std::io::Error::from_raw_os_error(5));
    let unclear = "the state changed or could not be checked";
    for (fault, said) in [
        (Fault::Unreadable(Denied), denied.as_str()),
        (Fault::Unreadable(System(5)), denied.as_str()),
        (
            Fault::Unreadable(Changed),
            "The installation changed while this version was being prepared.",
        ),
        (Fault::Unreadable(System(0)), unclear),
        (Fault::Unreadable(Invalid), unclear),
        (Fault::Damaged, unclear),
        (Fault::Newer(9), unclear),
    ] {
        assert_eq!(reason(fault), said, "{fault:?}");
    }
}
