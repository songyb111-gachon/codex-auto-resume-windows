//! What the Cloud steps ask of Codex, against a program of this test's own that stands where an official engine does: the
//! list, the search for one conversation and the one message, each only once and only for its own conversation.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use car_adv::engine::cloud::{Codex, Hands, Message};
use car_adv_codex::codex::cloud_exec::{Answer, Refusal, Seen};
use car_adv_policy::cloud::Scope;
use car_adv_policy::cloud_time::Owner;
use car_adv_store::state::cloud::{Recovery, Stage};
use car_codex::transport::Backend;
use car_machine::json::Value;
use car_platform::spawn::{Spawn, Stream, SystemStarter};

#[path = "../../../../../rust/crates/car-harness/src/bin/car-fake-codex/cloud_exec.rs"]
mod cloud_exec;
#[path = "../../../../../rust/crates/car-harness/src/bin/car-fake-codex/cloud_picker.rs"]
mod picker;

const THREAD: &str = "11111111-2222-8333-a444-555555555555";
const OTHER: &str = "22222222-2222-8333-a444-555555555555";
const ABSENT: &str = "33333333-2222-8333-a444-555555555555";

#[derive(Debug)]
struct Links;

impl car_config::Links for Links {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

fn fake(folder: &Path) -> i32 {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["resume", "--cloud", "--all"] => picker::list(
            &picker::Script {
                scenario: "",
                ids: vec![OTHER, THREAD],
                page: 25,
                title: None,
            },
            folder,
        ),
        ["exec", "resume", "--cloud", .., id, "-"] => cloud_exec::exec("returns", id, folder),
        _ => 7,
    }
}

fn now() -> i64 {
    let since = std::time::UNIX_EPOCH.elapsed().unwrap();
    i64::try_from(since.as_secs()).unwrap()
}

fn exercise(root: &Path) {
    let folder = root.join("OpenAI/Codex/bin/abc");
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("codex.exe");
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let home = root.join("home");
    fs::create_dir(&home).unwrap();
    let (program, codex_home) = (program.to_str().unwrap(), home.to_str().unwrap());

    let product = root.join("product");
    let os = car_config::Os::here(false, Arc::new(Links));
    let paths = car_config::Paths::new(product.to_str(), "", &|_| None, os).unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let (counted, exe, at) = (
        Arc::clone(&asked),
        program.to_owned(),
        codex_home.to_owned(),
    );
    let hands = Codex::over(
        &paths,
        Arc::new(move |_| {
            counted.fetch_add(1, SeqCst);
            let system = Arc::new(car_codex::system::Platform::new());
            Some(Backend::new(system, &at, &exe, false, "0"))
        }),
    );
    let owner = Owner::new(&Scope::new("viewer", "workspace").unwrap(), "home").unwrap();
    let going = || false;

    // Nothing begins before the account was read once. The stand-in has no answer to it.
    let mut told = Vec::new();
    hands.list(&owner, &going, &mut |whole, seen| {
        told.push((whole, seen.len()));
    });
    assert_eq!(told, [(false, 0)]);
    assert!(!hands.stands() && hands.usage().is_none() && hands.stands());

    // A switch that is not settled yet, and one that was made since the reading: the account may be another one.
    let accounts = car_adv_codex::codex::live_profiles::live_profiles(Path::new(&paths.home));
    let (from, none) = (Value::from("somebody"), Value::Null);
    let begins = || {
        accounts
            .begin(&from, &from, &from, &none, &none, &none, &none)
            .unwrap();
    };
    let mut kept_out = || {
        let mut told = Vec::new();
        hands.list(&owner, &going, &mut |whole, seen| {
            told.push((whole, seen.len()))
        });
        assert!(!hands.stands() && told == [(false, 0)]);
    };
    begins();
    kept_out();
    hands.usage();
    kept_out();
    accounts.end();
    kept_out();
    hands.usage();
    assert!(hands.stands());
    accounts.mark_switched("somebody@x.com").unwrap();
    kept_out();
    hands.usage();
    assert!(hands.stands());

    let mut told = Vec::new();
    hands.list(&owner, &going, &mut |whole, seen| {
        let threads: Vec<_> = seen
            .iter()
            .map(|(thread, _)| (*thread).to_owned())
            .collect();
        told.push((whole, threads));
    });
    assert_eq!(told, [(true, vec![OTHER.to_owned(), THREAD.to_owned()])]);

    // Whether the row carries a look depends on how the stand-in prints its times; that it was found is what counts.
    let mut looked = 0;
    let mut look = |thread: &str| hands.look(&owner, thread, &going, &mut |_| looked += 1);
    look(OTHER);
    look(THREAD);
    look(ABSENT);

    let accepted = || fs::read_to_string(folder.join("accepted.log")).unwrap_or_default();
    let send = |id: &str, thread: &str, permitted: bool| {
        let row = Recovery {
            id: id.repeat(64),
            thread: thread.into(),
            failed_at: now() - 900,
            blocked_at: now() - 800,
            reset_at: Some(now() - 60),
            state: Stage::Claimed,
            claimed_at: Some(now()),
            ended_at: None,
        };
        let message = Message {
            row,
            now: now(),
            marked: true,
        };
        let mut heard = Vec::new();
        let mut guard = |body: &mut dyn FnMut(bool)| {
            body(permitted);
            Ok(())
        };
        let answer = hands.send(message, &|| true, &mut guard, &going, &mut |seen| {
            heard.push(seen);
        });
        (answer, heard)
    };
    // Never found by its own search: no program is started for it.
    let before = asked.load(SeqCst);
    assert_eq!(
        send("a", ABSENT, true).0,
        Answer::Refused(Refusal::NotStarted)
    );
    // The one search serves the one message: what was found before a claim is gone after it.
    assert_eq!(
        send("b", THREAD, true).0,
        Answer::Refused(Refusal::NotStarted)
    );
    assert_eq!(
        (accepted().lines().count(), asked.load(SeqCst)),
        (0, before)
    );

    look(OTHER);
    look(THREAD);
    let (answer, heard) = send("b", THREAD, true);
    assert_eq!(answer, Answer::Admitted { finished: true });
    assert_eq!(heard, [Seen::Admitted, Seen::Answering]);
    let taken = accepted();
    assert_eq!(taken.lines().count(), 1);
    assert!(taken.contains(THREAD) && !taken.contains(OTHER));

    look(THREAD);
    let refused = |why| (Answer::Refused(why), vec![]);
    assert_eq!(
        send("b", THREAD, true),
        refused(Refusal::NotStarted),
        "one row, one message"
    );
    look(THREAD);
    assert_eq!(send("c", THREAD, false), refused(Refusal::NotPermitted));
    assert_eq!(accepted(), taken);
    assert_eq!(looked, 7);
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() {
    let exe = std::env::current_exe().unwrap();
    if exe.ends_with("codex.exe") {
        std::process::exit(fake(exe.parent().unwrap()));
    }
    if std::env::args().nth(1).as_deref() == Some("hands") {
        exercise(&PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()));
        return;
    }
    let path = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let own = ["LOCALAPPDATA", "USERPROFILE", "TEMP", "TMP"];
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| {
            let not = |other: &&str| name.eq_ignore_ascii_case(other);
            !own.iter().any(not) && !not(&"CODEX_HOME")
        })
        .collect();
    for name in [
        "CAR_NO_REAL_ENGINE",
        "CAR_NO_REAL_NETWORK",
        "CAR_NO_REAL_IPC",
    ] {
        env.push((name.into(), "1".into()));
    }
    for name in own {
        env.push((name.into(), scratch.0.as_os_str().into()));
    }
    let worker = Spawn::new([exe.to_str().unwrap(), "hands"])
        .with_env(env)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let output = SystemStarter
        .start_listed_guarded(&worker, true)
        .unwrap()
        .wait_with_output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{said}");
}
