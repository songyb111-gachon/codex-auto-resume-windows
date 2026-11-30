//! The listed start hands its child only its three stream handles, as v0.6.26's `subprocess.Popen(..., close_fds=True)`
//! does (seat spawnfix, AUDIT-v0628 :419), and is otherwise std's `Command`: the same program, command line,
//! environment, working folder, streams and refusals.
//!
//! A test binary of its own: the proof makes an inheritable event, and a std `Command` start on another thread at that
//! moment would inherit it too, so the tests here run one at a time (`ONE`). The child is this binary again in its
//! `helper` role (an ignored test run by name, its role in `CAR_LISTED_HELPER`); what it says on standard output comes
//! after `MARK` (libtest says a line of its own first). Every wait has a time limit, so a stream that never ends fails
//! the test instead of holding it.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use car_platform::cmdline::list2cmdline;
use car_platform::spawn::{
    CREATE_NO_WINDOW, Child, Spawn, SpawnError, Stream, SystemStarter, last_created_flags,
    last_started_flags,
};
use windows::Win32::Foundation::{CloseHandle, GetHandleInformation, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

const ROLE: &str = "CAR_LISTED_HELPER";
const MARK: &str = "\u{1}car-listed\u{1}";
static ONE: Mutex<()> = Mutex::new(());

fn one() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The child: one role, chosen by `CAR_LISTED_HELPER`.
#[test]
#[ignore = "the child the proofs start, never a test of its own"]
fn helper() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    let mut out = std::io::stdout().lock();
    out.write_all(MARK.as_bytes()).unwrap();
    match role.as_str() {
        // Whether the handle value the parent names is a handle here, and if so the parent's event: set it.
        "handle" => {
            let value: usize = std::env::var("CAR_LISTED_HANDLE").unwrap().parse().unwrap();
            let handle = HANDLE(value as *mut core::ffi::c_void);
            let mut flags = 0u32;
            // SAFETY: only asks whether the value is a handle of this process.
            let valid = unsafe { GetHandleInformation(handle, &mut flags) }.is_ok();
            if valid {
                // SAFETY: an event the parent handed down, if it is one; anything else refuses the call.
                let _ = unsafe { SetEvent(handle) };
            }
            write!(out, "{}", if valid { "valid" } else { "invalid" }).unwrap();
        }
        // Standard input to its end, back on standard output; its length on standard error.
        "echo" => {
            let mut input = Vec::new();
            std::io::stdin().lock().read_to_end(&mut input).unwrap();
            out.write_all(&input).unwrap();
            write!(std::io::stderr(), "apart {}", input.len()).unwrap();
        }
        // A mebibyte to each of standard output and error, in turns, so a parent that reads one only is stuck.
        "big" => {
            let mut err = std::io::stderr().lock();
            for _ in 0..256 {
                out.write_all(&[b'o'; 4096]).unwrap();
                err.write_all(&[b'e'; 4096]).unwrap();
            }
        }
        // What the child was given.
        "report" => {
            // SAFETY: the process's own command line, read once.
            let line =
                unsafe { windows::Win32::System::Environment::GetCommandLineW().to_string() }
                    .unwrap();
            let args: Vec<String> = std::env::args().skip(5).collect();
            writeln!(out, "line={line}").unwrap();
            writeln!(out, "args={args:?}").unwrap();
            writeln!(
                out,
                "value={}",
                std::env::var("CAR_LISTED_VALUE").unwrap_or_else(|_| "<unset>".into())
            )
            .unwrap();
            writeln!(out, "cwd={}", std::env::current_dir().unwrap().display()).unwrap();
        }
        "hang" => std::thread::sleep(Duration::from_secs(60)),
        _ => {}
    }
    out.flush().unwrap();
    drop(out);
    let code = std::env::var("CAR_LISTED_CODE")
        .ok()
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    std::process::exit(code);
}

fn exe() -> String {
    std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn helper_argv(extra: &[&str]) -> Vec<String> {
    let mut argv = vec![
        exe(),
        "--ignored".into(),
        "--exact".into(),
        "helper".into(),
        "--quiet".into(),
    ];
    argv.extend(extra.iter().map(|each| (*each).to_owned()));
    argv
}

fn environment(role: &str, extra: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    env.push((ROLE.into(), role.into()));
    for (name, value) in extra {
        env.push(((*name).into(), (*value).into()));
    }
    env
}

fn helping(role: &str, extra: &[(&str, &str)]) -> Spawn {
    Spawn::new(helper_argv(&[])).with_env(environment(role, extra))
}

/// What the helper said after its mark.
fn said(printed: &[u8]) -> Vec<u8> {
    let mark = MARK.as_bytes();
    let at = printed
        .windows(mark.len())
        .position(|window| window == mark)
        .unwrap_or_else(|| panic!("no mark in {:?}", String::from_utf8_lossy(printed)));
    printed[at + mark.len()..].to_vec()
}

/// `work` on a thread of its own, failed if it has not ended in `seconds`.
fn within<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(work());
    });
    receive
        .recv_timeout(Duration::from_secs(seconds))
        .unwrap_or_else(|_| panic!("not done in {seconds} s: a stream that never ended"))
}

fn output(child: Child) -> std::process::Output {
    within(60, move || child.wait_with_output().unwrap())
}

/// An inheritable, unnamed, manual-reset event, not set - made after 4096 handles of no use, so its value is far past
/// any a newly started child holds of its own (a child's handle of the same value would read as "valid"). Answers the
/// event and the fillers, to be closed when the test ends.
fn inheritable_event() -> (HANDLE, Vec<HANDLE>) {
    let fillers: Vec<HANDLE> = (0..4096)
        .map(|_| {
            // SAFETY: an unnamed, non-inheritable event of the test's own, closed by the caller.
            unsafe { CreateEventW(None, true, false, windows::core::PCWSTR::null()) }.unwrap()
        })
        .collect();
    let inherit = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    // SAFETY: attributes that live across the call; the handle is closed by the caller.
    let event = unsafe { CreateEventW(Some(&inherit), true, false, windows::core::PCWSTR::null()) }
        .unwrap();
    (event, fillers)
}

fn is_set(event: HANDLE) -> bool {
    // SAFETY: the test's own event, asked without waiting.
    let answer = unsafe { WaitForSingleObject(event, 0) };
    answer == WAIT_OBJECT_0
}

#[test]
fn a_listed_child_does_not_hold_an_inheritable_handle_of_its_parent_and_a_std_child_does() {
    let _one = one();
    let (event, fillers) = inheritable_event();
    assert!(
        event.0 as usize > 4096 * 4,
        "the event's value is past the fillers'"
    );
    let value = (event.0 as usize).to_string();

    // The control: std's Command hands the child every inheritable handle - the value is a handle there, the parent's
    // event, which the child sets.
    let printed = within(60, {
        let value = value.clone();
        move || {
            std::process::Command::new(exe())
                .args(["--ignored", "--exact", "helper", "--quiet"])
                .env(ROLE, "handle")
                .env("CAR_LISTED_HANDLE", &value)
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .unwrap()
        }
    });
    assert_eq!(said(&printed.stdout), b"valid");
    assert!(is_set(event), "the std child set the parent's event");
    // SAFETY: the test's own event.
    unsafe { windows::Win32::System::Threading::ResetEvent(event) }.unwrap();

    // The listed start, every kind of stream: the value is not a handle in the child, and the event stays unset.
    for streams in [
        [Stream::Piped, Stream::Piped, Stream::Piped],
        [Stream::Null, Stream::Piped, Stream::Null],
        [Stream::Null, Stream::Piped, Stream::Inherit],
    ] {
        let child = SystemStarter
            .start_listed(
                &helping("handle", &[("CAR_LISTED_HANDLE", &value)])
                    .with_streams(streams[0], streams[1], streams[2]),
            )
            .unwrap();
        let printed = output(child);
        assert_eq!(said(&printed.stdout), b"invalid", "{streams:?}");
        assert!(
            !is_set(event),
            "{streams:?}: the listed child reached the event"
        );
        assert_eq!(printed.status.code(), Some(0));
    }
    // SAFETY: the test's own events, each closed once.
    unsafe {
        CloseHandle(event).unwrap();
        for filler in fillers {
            CloseHandle(filler).unwrap();
        }
    }
}

#[test]
fn the_three_streams_carry_what_they_carry_and_end_when_the_child_ends_them() {
    let _one = one();
    // An echo: what is written comes back on standard output, standard error apart.
    let mut child = SystemStarter
        .start_listed(&helping("echo", &[]).with_streams(
            Stream::Piped,
            Stream::Piped,
            Stream::Piped,
        ))
        .unwrap();
    let mut input = child.stdin.take().expect("a pipe to write");
    input.write_all("hello, 세계\n".as_bytes()).unwrap();
    drop(input);
    let printed = output(child);
    assert_eq!(said(&printed.stdout), "hello, 세계\n".as_bytes());
    assert_eq!(printed.stderr, b"apart 14");
    assert_eq!(printed.status.code(), Some(0));

    // A mebibyte in, while the child's answer is read: the writer needs the reader.
    let mut child = SystemStarter
        .start_listed(&helping("echo", &[]).with_streams(
            Stream::Piped,
            Stream::Piped,
            Stream::Null,
        ))
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut answer = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut read = Vec::new();
        answer.read_to_end(&mut read).map(|_| read)
    });
    let big: Vec<u8> = (0..1024 * 1024).map(|at| (at % 251) as u8).collect();
    let sent = big.clone();
    within(60, move || {
        input.write_all(&sent).unwrap();
    });
    let read = within(60, move || reader.join().unwrap().unwrap());
    assert_eq!(said(&read), big);
    let status = within(60, move || child.wait().unwrap());
    assert_eq!(status.code(), Some(0));

    // A mebibyte out on each of standard output and error in turns: both drained together.
    let child = SystemStarter
        .start_listed(&helping("big", &[]).with_streams(Stream::Null, Stream::Piped, Stream::Piped))
        .unwrap();
    let printed = output(child);
    assert_eq!(said(&printed.stdout), vec![b'o'; 1024 * 1024]);
    assert_eq!(printed.stderr, vec![b'e'; 1024 * 1024]);

    // `wait` closes standard input first, as std's does: a child reading it to its end then ends.
    let mut child = SystemStarter
        .start_listed(&helping("echo", &[]).with_streams(Stream::Piped, Stream::Null, Stream::Null))
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(b"x").unwrap();
    let status = within(60, move || child.wait().unwrap());
    assert_eq!(status.code(), Some(0));

    // Standard input on NUL reads its end at once.
    let child = SystemStarter
        .start_listed(&helping("echo", &[]).with_streams(
            Stream::Null,
            Stream::Piped,
            Stream::Piped,
        ))
        .unwrap();
    let printed = output(child);
    assert_eq!(said(&printed.stdout), b"");
    assert_eq!(printed.stderr, b"apart 0");
}

#[test]
fn exit_codes_waits_and_a_kill_of_a_hung_child() {
    let _one = one();
    let child = SystemStarter
        .start_listed(&helping("", &[("CAR_LISTED_CODE", "7")]))
        .unwrap();
    assert_eq!(output(child).status.code(), Some(7));
    let mut child = SystemStarter
        .start_listed(&helping("", &[("CAR_LISTED_CODE", "-5")]))
        .unwrap();
    assert_eq!(within(60, move || child.wait().unwrap()).code(), Some(-5));

    let mut child = SystemStarter.start_listed(&helping("hang", &[])).unwrap();
    assert!(child.id() > 0);
    assert_eq!(child.try_wait().unwrap(), None);
    assert_eq!(
        child.wait_timeout(Duration::from_millis(200)).unwrap(),
        None
    );
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(1));
    // A kill of a child that has ended is no error, and its status stays.
    child.kill().unwrap();
    assert_eq!(child.try_wait().unwrap().unwrap().code(), Some(1));
}

#[test]
fn what_the_child_is_given_is_what_std_gives_it() {
    let _one = one();
    let folder = std::env::temp_dir().join(format!("car-listed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let args = [
        "plain",
        "two words",
        "",
        r#"quote " inside"#,
        r"back\slash\",
        r#"\\"\"#,
        "탭\tand 한국어",
        "%PATH%",
    ];
    let argv = helper_argv(&args);
    let value = "값 ünïcode";

    let listed = SystemStarter
        .start_listed(
            &Spawn::new(argv.clone())
                .with_env(environment("report", &[("CAR_LISTED_VALUE", value)]))
                .with_cwd(&folder)
                .with_streams(Stream::Null, Stream::Piped, Stream::Null),
        )
        .unwrap();
    let listed = String::from_utf8(said(&output(listed).stdout)).unwrap();
    assert_eq!(
        last_started_flags(),
        CREATE_NO_WINDOW,
        "the flags the request asked"
    );

    let std_said = within(60, {
        let argv = argv.clone();
        let folder = folder.clone();
        move || {
            std::process::Command::new(&argv[0])
                .raw_arg(list2cmdline(&argv[1..]))
                .env_clear()
                .envs(environment("report", &[("CAR_LISTED_VALUE", value)]))
                .current_dir(&folder)
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .unwrap()
        }
    });
    let std_said = String::from_utf8(said(&std_said.stdout)).unwrap();
    assert_eq!(listed, std_said);
    assert!(listed.contains(&format!("args={args:?}")), "{listed}");
    assert!(listed.contains(&format!("value={value}")), "{listed}");
    assert!(
        listed.contains(&format!(
            "line=\"{}\" {}",
            argv[0],
            list2cmdline(&argv[1..])
        )),
        "{listed}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_script_and_a_bare_name_start_as_std_starts_them() {
    let _one = one();
    let folder = std::env::temp_dir().join(format!("car-listed-script-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("say.cmd");
    std::fs::write(&script, "@echo off\r\necho [%*]\r\nexit /b 4\r\n").unwrap();
    for argv in [
        vec![
            script.to_string_lossy().into_owned(),
            "one".into(),
            "two words".into(),
            "x=y,z".into(),
        ],
        vec![
            "cmd".into(),
            "/d".into(),
            "/c".into(),
            "echo bare& exit 3".into(),
        ],
        vec![
            "cmd.exe".into(),
            "/d".into(),
            "/c".into(),
            "echo dotted".into(),
        ],
    ] {
        let listed = SystemStarter
            .start_listed(&Spawn::new(argv.clone()).with_streams(
                Stream::Null,
                Stream::Piped,
                Stream::Piped,
            ))
            .unwrap();
        let listed = output(listed);
        let std_ran = within(60, {
            let argv = argv.clone();
            move || {
                let mut command = std::process::Command::new(&argv[0]);
                command.raw_arg(list2cmdline(&argv[1..]));
                command
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(std::process::Stdio::null())
                    .output()
                    .unwrap()
            }
        });
        assert_eq!(listed.stdout, std_ran.stdout, "{argv:?}");
        assert_eq!(listed.stderr, std_ran.stderr, "{argv:?}");
        assert_eq!(listed.status.code(), std_ran.status.code(), "{argv:?}");
        assert!(!listed.stdout.is_empty(), "{argv:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn what_is_refused_is_what_std_refuses() {
    let _one = one();
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let cases: Vec<(Vec<String>, Option<PathBuf>)> = vec![
        (vec![r"C:\car-no-such-folder\a.exe".into()], None),
        (vec![r"C:\car-no-such-folder\a".into()], None),
        (vec!["car-no-such-program-anywhere".into()], None),
        (vec!["car-no-such-program.cmd".into()], None),
        (vec![r"folder\".into()], None),
        (vec!["nul\0inside".into()], None),
        (
            vec![
                format!(r"{system}\System32\cmd.exe"),
                "/c".into(),
                "exit".into(),
            ],
            Some(PathBuf::from(r"C:\car-no-such-folder")),
        ),
        (
            vec![format!(r"{system}\System32\cmd.exe"), "a\0b".into()],
            None,
        ),
    ];
    for (argv, cwd) in cases {
        let mut spawn = Spawn::new(argv.clone());
        if let Some(cwd) = &cwd {
            spawn = spawn.with_cwd(cwd);
        }
        let Err(SpawnError::Os(listed)) = SystemStarter.start_listed(&spawn) else {
            panic!("{argv:?} started")
        };
        let mut command = std::process::Command::new(&argv[0]);
        if argv.len() > 1 {
            command.raw_arg(list2cmdline(&argv[1..]));
        }
        if let Some(cwd) = &cwd {
            command.current_dir(cwd);
        }
        let ours = std::process::Stdio::null;
        let refused = command
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(ours())
            .stdout(ours())
            .stderr(ours())
            .spawn()
            .expect_err("std refuses it too");
        assert_eq!(listed.kind(), refused.kind(), "{argv:?}");
        assert_eq!(listed.raw_os_error(), refused.raw_os_error(), "{argv:?}");
        assert_eq!(listed.to_string(), refused.to_string(), "{argv:?}");
    }
    // An empty request, refused before anything is asked of Windows.
    let Err(SpawnError::Os(empty)) = SystemStarter.start_listed(&Spawn::new(Vec::<String>::new()))
    else {
        panic!("an empty request started")
    };
    assert_eq!(empty.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn windows_is_handed_create_no_window_whatever_flag_is_added() {
    let _one = one();
    use car_platform::spawn::{CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP};
    // A Windows-subsystem program started suspended and ended before it runs a line: no console, no window, whatever
    // the flags.
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    for extra in [0, CREATE_NEW_PROCESS_GROUP, CREATE_BREAKAWAY_FROM_JOB] {
        let spawn = Spawn::new([format!(r"{system}\System32\rundll32.exe")])
            .with_flags(extra | car_platform::job::CREATE_SUSPENDED);
        let Ok(mut child) = SystemStarter.start_listed(&spawn) else {
            // A job that refuses breakaway refuses the start (access denied); nothing else is asked of it.
            assert_eq!(extra, CREATE_BREAKAWAY_FROM_JOB);
            continue;
        };
        let handed = last_created_flags();
        child.kill().unwrap();
        let _ = child.wait();
        assert_eq!(handed & CREATE_NO_WINDOW, CREATE_NO_WINDOW, "{extra:#x}");
        assert_eq!(handed & extra, extra, "{extra:#x}");
        // CREATE_UNICODE_ENVIRONMENT, as std adds it.
        assert_eq!(handed & 0x400, 0x400, "{extra:#x}");
    }
}

#[test]
fn a_bare_name_is_looked_for_in_the_child_s_path_first_as_std_looks() {
    let _one = one();
    let folder = std::env::temp_dir().join(format!("car-listed-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(exe(), folder.join("car-listed-only-here.exe")).unwrap();
    let mut env = environment("", &[("CAR_LISTED_CODE", "9")]);
    env.retain(|(name, _)| !name.eq_ignore_ascii_case("PATH"));
    env.push(("Path".into(), folder.clone().into_os_string()));
    let mut argv = helper_argv(&[]);
    argv[0] = "car-listed-only-here".into();
    let child = SystemStarter
        .start_listed(&Spawn::new(argv.clone()).with_env(env.clone()))
        .unwrap();
    assert_eq!(output(child).status.code(), Some(9));
    let std_ran = within(60, move || {
        std::process::Command::new(&argv[0])
            .raw_arg(list2cmdline(&argv[1..]))
            .env_clear()
            .envs(env)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
    });
    assert_eq!(std_ran.code(), Some(9));
    // Without an environment of its own, the child's PATH is this process's and the name is nowhere.
    let Err(SpawnError::Os(missing)) =
        SystemStarter.start_listed(&Spawn::new(["car-listed-only-here"]))
    else {
        panic!("found without the PATH that names its folder")
    };
    assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
    let _ = std::fs::remove_dir_all(&folder);
}
