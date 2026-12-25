//! SetupStart. One request per bootstrap. Only the executable inside this
//! run's unpacked folder can be held and started, with its permitted switches.
use super::runner::{Request, environment, worker};
use car_platform::spawn::{Spawn, SpawnError, SystemStarter};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

fn ordinary(path: &Path, file: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_attributes() & 0x400 == 0 && if file { m.is_file() } else { m.is_dir() }
    })
}
pub(super) fn accounts(root: &Path) -> bool {
    let folder = root.join("accounts");
    ordinary(&folder, false)
        && fs::read_dir(folder).is_ok_and(|mut entries| {
            entries.any(|entry| {
                entry.is_ok_and(|e| {
                    let path = e.path();
                    path.extension()
                        .is_some_and(|e| e.to_str().is_some_and(|s| s.eq_ignore_ascii_case("dat")))
                        && ordinary(&path, true)
                })
            })
        })
}

fn segment(s: &str) -> bool {
    let simple = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
    !s.is_empty()
        && simple(s.as_bytes()[0])
        && simple(s.as_bytes()[s.len() - 1])
        && s.bytes().all(|c| simple(c) || c == b'.')
}

fn program(
    said: &str,
    temp: &Path,
    root: &Path,
    token: &str,
    request: &Request,
    inspect: impl Fn(&Path, bool) -> bool,
) -> Option<Spawn> {
    let (path, arguments) = said.split_once(" -Handover ")?;
    let mut opts = arguments.split(' ').peekable();
    if opts.next()? != "another" || opts.next()? != "-Edition" {
        return None;
    }
    let edition = opts.next()?;
    if !matches!(edition, "standard" | "advanced")
        || request.flags.first()?.as_str() != "-Pick"
        || !request.flags.get(3)?.eq_ignore_ascii_case(edition)
    {
        return None;
    }
    let mut args = vec!["-Handover", "another", "-Edition", edition];
    for switch in [
        "-SkipStartup",
        "-AllowEditionChange",
        "-DeleteSavedAccounts",
    ] {
        if opts.next_if_eq(&switch).is_some() {
            let needed = match switch {
                "-AllowEditionChange" => Some("-Force"),
                "-DeleteSavedAccounts" => Some(switch),
                _ => None,
            };
            if needed.is_some_and(|n| !request.flags.iter().any(|v| v == n)) {
                return None;
            }
            args.push(switch);
        }
    }
    if opts.next().is_some() {
        return None;
    }
    let folder = temp.join(format!("codex-auto-resume-{token}"));
    let mut walked = folder.join("unpacked");
    let inside = format!("{}\\", walked.to_str()?);
    if !Path::new(path).is_absolute()
        || !path.get(..inside.len())?.eq_ignore_ascii_case(&inside)
        || !path.to_ascii_lowercase().ends_with(".exe")
        || !inspect(&folder, false)
        || !inspect(&walked, false)
    {
        return None;
    }
    let mut parts = path[inside.len()..].split('\\').peekable();
    while let Some(part) = parts.next() {
        if !segment(part) {
            return None;
        }
        walked.push(part);
        if !inspect(&walked, parts.peek().is_none()) {
            return None;
        }
    }
    let argv = std::iter::once(walked.to_str()?).chain(args);
    Some(
        Spawn::new(argv)
            .with_program_quoted()
            .with_cwd(walked.parent()?)
            .with_env(environment(root, request.page.as_deref(), None, true)),
    )
}

fn refusal(program: &Path, error: i32, has_app: bool) -> [String; 4] {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    let why = match error {
        225 | 226 => format!(
            "A security program on this PC stopped or removed {name} (Windows error {error})."
        ),
        1260 | 4551 => format!(
            "A security program on this PC, or a policy set on it, stopped or removed {name} (Windows error {error})."
        ),
        _ => {
            let reason = match error {
                2 | 3 => "the file was there and is gone.".into(),
                5 => "Windows did not allow it to start (access denied).".into(),
                0 => "Windows could not start it.".into(),
                _ => format!("Windows could not start it (error {error})."),
            };
            format!("A security program on this PC may have stopped or removed {name}: {reason}")
        }
    };
    [
        format!("  [x]  {why}"),
        if has_app{"       Nothing was changed: the version installed here is as it was and goes on."}else{"       Nothing was installed or changed."}.into(),
        "       Nothing we build is signed, which some security programs take as a reason to stop it. Read more under".into(),
        "       \"Code signing\" in docs/VERIFY.md: https://github.com/songyb111-gachon/codex-auto-resume-windows/blob/main/docs/VERIFY.md#code-signing".into(),
    ]
}

struct State<W> {
    asked: bool,
    input: Option<W>,
}
impl<W: Write> State<W> {
    fn say(&mut self, s: &str) {
        if let Some(w) = &mut self.input {
            let _ = write!(w, "{s}\r\n").and_then(|_| w.flush());
        }
    }
}
pub(super) struct Gate<W> {
    root: PathBuf,
    request: Request,
    token: String,
    state: Mutex<State<W>>,
}
impl<W: Write + Send + 'static> Gate<W> {
    pub fn new(root: &Path, request: Request, token: String, input: W) -> Arc<Self> {
        Arc::new(Self {
            root: root.to_owned(),
            request,
            token,
            state: Mutex::new(State {
                asked: false,
                input: Some(input),
            }),
        })
    }
    pub fn stop(&self) {
        if let Ok(mut s) = self.state.lock() {
            if !s.asked {
                s.say("no")
            }
            s.asked = true;
            s.input = None;
        }
    }
    pub fn start(self: &Arc<Self>, said: &str, mut heard: impl FnMut(&str)) {
        let tmp = std::env::temp_dir();
        self.dispatch(
            said,
            &tmp,
            ordinary,
            |plan| {
                let path = Path::new(&plan.argv()[0]);
                // Keep the file read-only across CreateProcess.
                let _held = OpenOptions::new()
                    .read(true)
                    .share_mode(1)
                    .open(path)
                    .map_err(|e| e.raw_os_error().unwrap_or(0))?;
                let mut child = SystemStarter.launch(plan).map_err(|e| match e {
                    SpawnError::Os(e) => e.raw_os_error().unwrap_or(0),
                    _ => 0,
                })?;
                Ok((child.id(), move || child.wait().ok().and_then(|s| s.code())))
            },
            &mut heard,
        );
    }
    fn dispatch<F: FnOnce() -> Option<i32> + Send + 'static>(
        self: &Arc<Self>,
        said: &str,
        temp: &Path,
        inspect: impl Fn(&Path, bool) -> bool,
        launch: impl FnOnce(&Spawn) -> Result<(u32, F), i32>,
        heard: &mut dyn FnMut(&str),
    ) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if std::mem::replace(&mut state.asked, true) {
            state.say("refused");
            return;
        }
        let Some(plan) = program(said, temp, &self.root, &self.token, &self.request, inspect)
        else {
            state.say("refused");
            return;
        };
        match launch(&plan) {
            Err(code) => {
                for line in refusal(
                    Path::new(&plan.argv()[0]),
                    code,
                    self.root.join("app").is_dir(),
                ) {
                    heard(&line)
                }
                state.say("refused")
            }
            Ok((pid, wait)) => {
                state.say(&format!("started {pid}"));
                let gate = self.clone();
                drop(state);
                let _ = worker("version setup", move || {
                    if let Some(code) = wait()
                        && let Ok(mut state) = gate.state.lock()
                    {
                        state.say(&format!("ended {code}"));
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Sender, channel};
    const FOLDER: &str = r"D:\Example Folder";
    const PROGRAM: &str = r"D:\Example Folder\codex-auto-resume-abc\unpacked\Release.1\Setup.exe -Handover another -Edition standard -SkipStartup -AllowEditionChange -DeleteSavedAccounts";
    fn request() -> Request {
        Request {
            flags: [
                "-Pick",
                "0.6.22",
                "-Edition",
                "Standard",
                "-Force",
                "-DeleteSavedAccounts",
            ]
            .map(String::from)
            .to_vec(),
            page: Some("diagnostics".into()),
        }
    }
    fn check(s: &str, r: &Request) -> Option<Spawn> {
        program(
            s,
            Path::new(FOLDER),
            Path::new(r"D:\Example"),
            "abc",
            r,
            |_, _| true,
        )
    }
    #[test]
    fn only_this_download_and_only_the_switches_agreed() {
        let r = request();
        let plan = check(PROGRAM, &r).unwrap();
        assert_eq!(
            &plan.argv()[1..],
            [
                "-Handover",
                "another",
                "-Edition",
                "standard",
                "-SkipStartup",
                "-AllowEditionChange",
                "-DeleteSavedAccounts"
            ]
        );
        assert_ne!(plan.flags() & car_platform::spawn::CREATE_NO_WINDOW, 0);
        let env = plan.env().unwrap();
        assert!(
            env.iter()
                .any(|(k, v)| k == "__COMPAT_LAYER" && v == "RunAsInvoker")
        );
        assert!(
            !env.iter().any(|(k, _)| k == super::super::runner::TOKEN
                || k == "CODEX_AUTO_RESUME_PROGRESS_LINES")
        );
        for (from, to) in [
            ("abc", "different"),
            ("Release.1", ".."),
            ("Release.1", "x."),
            ("Setup.exe", "other.cmd"),
            ("Setup.exe", "setup:app.exe"),
            ("another", "update"),
            ("standard", "advanced"),
            ("-SkipStartup", "-Unknown"),
            ("-AllowEditionChange", "-SkipStartup"),
        ] {
            assert!(check(&PROGRAM.replace(from, to), &r).is_none());
        }
        let mut r = request();
        r.flags.pop();
        assert!(check(PROGRAM, &r).is_none());
        assert!(
            program(
                PROGRAM,
                Path::new(FOLDER),
                Path::new(FOLDER),
                "abc",
                &request(),
                |p, _| !p.ends_with("Release.1")
            )
            .is_none()
        );
    }
    type Started = Result<(u32, fn() -> Option<i32>), i32>;
    struct Pipe(Sender<String>, Vec<u8>);
    impl Write for Pipe {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.1.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0
                .send(String::from_utf8(std::mem::take(&mut self.1)).unwrap())
                .unwrap();
            Ok(())
        }
    }
    fn gate() -> (Arc<Gate<Pipe>>, std::sync::mpsc::Receiver<String>) {
        let (tx, rx) = channel();
        (
            Gate::new(
                Path::new(env!("CARGO_MANIFEST_DIR")),
                request(),
                "abc".into(),
                Pipe(tx, vec![]),
            ),
            rx,
        )
    }
    #[test]
    fn stand_in_starts_once_and_reports_its_actual_exit() {
        let (g, rx) = gate();
        g.dispatch(
            PROGRAM,
            Path::new(FOLDER),
            |_, _| true,
            |_| Ok((17, || Some(42))),
            &mut |_| panic!(),
        );
        let read = || rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        assert_eq!(read(), "started 17\r\n");
        assert_eq!(read(), "ended 42\r\n");
        g.dispatch(
            PROGRAM,
            Path::new(FOLDER),
            |_, _| true,
            |_| -> Started { panic!() },
            &mut |_| panic!(),
        );
        assert_eq!(read(), "refused\r\n");
    }
    #[test]
    fn a_refused_start_never_asks_the_bootstrap_to_retry() {
        let (g, rx) = gate();
        let mut reason = vec![];
        g.dispatch(
            PROGRAM,
            Path::new(FOLDER),
            |_, _| true,
            |_| Err::<(u32, fn() -> Option<i32>), _>(225),
            &mut |s| reason.push(s.to_owned()),
        );
        assert!(reason[0].contains("Setup.exe") && reason[0].contains("225"));
        assert_eq!(rx.try_recv().unwrap(), "refused\r\n");
        let (g, rx) = gate();
        g.stop();
        g.stop();
        assert_eq!(rx.try_recv().unwrap(), "no\r\n");
        assert!(rx.try_recv().is_err());
    }
}
