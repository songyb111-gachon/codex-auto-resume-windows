//! The Cloud sender against a program of its own: this test's executable, copied to where an official engine stands, under
//! the name `codex.exe`. Real pipes and a real job, no network and no Codex.
use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use car_adv_codex::codex::cloud_apart::start;
use car_adv_codex::codex::cloud_exec::{Answer, Claim, Engine, Refusal, Seen, send};
use car_adv_codex::codex::cloud_list::{Confirmed, confirm};
use car_adv_store::state::cloud::{Recovery, Stage};
use car_platform::spawn::{Spawn, Stream, SystemStarter};

#[path = "../../../../../rust/crates/car-harness/src/bin/car-fake-codex/cloud_exec.rs"]
mod cloud_exec;
#[path = "../../../../../rust/crates/car-harness/src/bin/car-fake-codex/cloud_picker.rs"]
mod picker;

const THREAD: &str = "11111111-2222-8333-a444-555555555555";
const OTHER: &str = "22222222-2222-8333-a444-555555555555";
const NOW: i64 = 1_800_000_000;

fn fake(folder: &Path) -> i32 {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if std::env::var("OTEL_SDK_DISABLED").as_deref() != Ok("true")
        || std::env::var_os("OPENAI_API_KEY").is_some()
        || std::env::var_os("CODEX_API_KEY").is_some()
        || std::env::var_os("CODEX_HOME") != std::env::var_os("EXPECTED_HOME")
        || fs::read_dir(".").unwrap().next().is_some()
    {
        return 7;
    }
    let scenario = fs::read_to_string(folder.join("scenario")).unwrap();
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
        [
            "exec",
            "resume",
            "--cloud",
            "--json",
            "--skip-git-repo-check",
            id,
            "-",
        ] => cloud_exec::exec(&scenario, id, folder),
        _ => 7,
    }
}

fn claim(index: usize, confirmed: &Confirmed) -> Claim {
    let row = Recovery {
        id: format!("{index:064x}"),
        thread: THREAD.into(),
        failed_at: NOW - 900,
        blocked_at: NOW - 800,
        reset_at: Some(NOW - 60),
        state: Stage::Claimed,
        claimed_at: Some(NOW),
        ended_at: None,
    };
    Claim::of(row, confirmed, NOW).unwrap()
}

fn engine<'a>(
    system: &'a car_codex::system::Platform,
    program: &'a str,
    home: &'a Path,
) -> Engine<'a> {
    Engine {
        clock: &|| NOW + 60,
        ..Engine::new(system, program, home, &|| true)
    }
}

fn exercise(root: &Path) {
    use Answer::*;
    let folder = root.join("OpenAI/Codex/bin/abc");
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("codex.exe");
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let program = program.to_str().unwrap();
    let home = root.join("home");
    fs::create_dir(&home).unwrap();
    fs::write(folder.join("scenario"), "").unwrap();
    let system = car_codex::system::Platform::new();

    let absent = "33333333-2222-8333-a444-555555555555";
    assert!(confirm(&system, program, &home, absent, &start, &|| false).is_none());
    assert!(confirm(&system, program, &home, THREAD, &start, &|| true).is_none());
    let confirmed =
        confirm(&system, program, &home, THREAD, &start, &|| false).expect("one row names it");
    assert_eq!(confirmed.id(), THREAD);

    let log = folder.join("accepted.log");
    let unfinished = Admitted { finished: false };
    let short = Duration::from_millis(1500);
    let long = Duration::from_secs(60);
    let told = &[Seen::Admitted][..];
    let answered = &[Seen::Admitted, Seen::Answering][..];
    for (index, (scenario, admission, follow, answer, seen, accepted)) in [
        (
            "returns",
            long,
            long,
            Admitted { finished: true },
            answered,
            1,
        ),
        ("big", long, long, Admitted { finished: true }, answered, 1),
        ("complains", long, long, unfinished, answered, 1),
        ("lost", long, long, unfinished, told, 1),
        ("hangs", long, short, unfinished, told, 1),
        ("limit", long, long, LimitAgain, told, 1),
        ("failed", long, long, FailedAfterAdmission, told, 1),
        ("elsewhere", long, long, WrongConversation, &[], 0),
        ("invalid", long, long, Refused(Refusal::ByCodex), &[], 0),
        ("busy", long, long, Refused(Refusal::ByCodex), &[], 0),
        ("preflight", long, long, Unknown, &[], 0),
        ("waits", short, long, Unknown, &[], 0),
        ("silent", long, long, Unknown, &[], 0),
        ("crash", long, long, Unknown, &[], 0),
        ("malformed", long, long, Unknown, &[], 0),
        ("flood", long, long, Unknown, &[], 0),
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(folder.join("scenario"), scenario).unwrap();
        let _ = fs::remove_file(&log);
        let mut engine = engine(&system, program, &home);
        (engine.admission, engine.follow) = (admission, follow);
        engine.marked = index % 2 == 0;
        let asked = Cell::new(0);
        let mut heard = Vec::new();
        let start = Instant::now();
        let got = send(
            &engine,
            claim(index, &confirmed),
            &mut |body| {
                asked.set(asked.get() + 1);
                // A guard that asks twice still hands over one message.
                body(true);
                body(true);
                Err(car_codex::transport::Raised)
            },
            &|| false,
            &mut |seen| heard.push(seen),
        );
        assert_eq!((got, heard.as_slice()), (answer, seen), "{scenario}");
        assert_eq!(asked.get(), 1);
        assert!(start.elapsed() < Duration::from_secs(25), "{scenario}");
        let took = fs::read_to_string(&log).unwrap_or_default();
        assert_eq!(took.lines().count(), accepted, "{scenario}");
        if accepted == 1 {
            let marker = format!(
                "||[codex-auto-resume:{}]|\n",
                &format!("{index:064x}")[..16]
            );
            let there = took.contains("codex-auto-resume");
            assert!(took.starts_with(THREAD), "{took}");
            assert_eq!(
                (there, took.ends_with(&marker)),
                (engine.marked, engine.marked)
            );
        }
    }

    // Nothing leaves without the guard's yes, and a stop asked for before the message is as good as a no.
    fs::write(folder.join("scenario"), "returns").unwrap();
    fs::remove_file(&log).unwrap_or_default();
    let engine = engine(&system, program, &home);
    let held = Refused(Refusal::NotPermitted);
    for (index, permitted, stopped) in [
        (100, Some(false), false),
        (101, None, false),
        (102, Some(true), true),
    ] {
        let answer = send(
            &engine,
            claim(index, &confirmed),
            &mut |body| {
                if let Some(yes) = permitted {
                    body(yes);
                }
                Ok(())
            },
            &|| stopped,
            &mut |_| panic!("nothing was sent"),
        );
        assert_eq!(answer, held);
    }
    // What was true for the claim is asked again at the hand-over itself: the PC slept, or the switch went off meanwhile.
    for (index, late, armed, refusal) in [
        (105, 61, true, Refusal::TooLate),
        (106, -1, true, Refusal::TooLate),
        (107, 60, false, Refusal::TurnedOff),
    ] {
        let (now, on) = (Cell::new(NOW), Cell::new(true));
        let engine = Engine {
            clock: &|| now.get(),
            armed: &|| on.get(),
            ..engine
        };
        let answer = send(
            &engine,
            claim(index, &confirmed),
            &mut |body| {
                now.set(NOW + late);
                on.set(armed);
                body(true);
                Ok(())
            },
            &|| false,
            &mut |_| panic!("nothing was sent"),
        );
        assert_eq!(answer, Refused(refusal));
    }
    // A program that is not where an official one stands is not started, and the guard is not even asked.
    let copy = root.join("codex.exe");
    fs::copy(program, &copy).unwrap();
    let answer = send(
        &self::engine(&system, copy.to_str().unwrap(), &home),
        claim(103, &confirmed),
        &mut |_| panic!("no engine, no guard"),
        &|| false,
        &mut |_| panic!("nothing was sent"),
    );
    assert_eq!(answer, Refused(Refusal::NotStarted));
    assert!(!log.exists());
    // Asked to stop while the turn runs: the watching ends at once, what was admitted stays admitted.
    fs::write(folder.join("scenario"), "hangs").unwrap();
    let running = Cell::new(false);
    let answer = send(
        &engine,
        claim(104, &confirmed),
        &mut |body| {
            body(true);
            Ok(())
        },
        &|| running.get(),
        &mut |_| running.set(true),
    );
    assert_eq!(answer, unfinished);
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
    if std::env::args().nth(1).as_deref() == Some("sender") {
        exercise(&PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()));
        return;
    }
    let path = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let replaced = ["LOCALAPPDATA", "USERPROFILE", "TEMP", "TMP"];
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(k, _)| {
            !replaced
                .iter()
                .chain(&["CODEX_HOME", "OPENAI_API_KEY", "CODEX_API_KEY"])
                .any(|n| k.eq_ignore_ascii_case(n))
        })
        .collect();
    for name in [
        "CAR_NO_REAL_ENGINE",
        "CAR_NO_REAL_NETWORK",
        "CAR_NO_REAL_IPC",
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
    ] {
        env.push((name.into(), "1".into()));
    }
    for name in replaced {
        env.push((name.into(), scratch.0.as_os_str().into()));
    }
    env.push(("EXPECTED_HOME".into(), scratch.0.join("home").into()));
    let worker = Spawn::new([exe.to_str().unwrap(), "sender"])
        .with_env(env)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let output = SystemStarter
        .start_listed_guarded(&worker, true)
        .unwrap()
        .wait_with_output()
        .unwrap();
    let said = [output.stdout.as_slice(), &output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(output.status.success(), "{said}");
    // What Codex printed stays inside the sender.
    assert!(said.is_empty());
}
