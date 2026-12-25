//! Only Spawn starts the installed core. The owner never blocks in ReadFile
//! or on a full stdin pipe, even if the child stops reading entirely.
use super::*;
use car_platform::{
    job,
    spawn::{Child, Spawn, Stream, SystemStarter},
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
};

pub struct Process {
    core: PathBuf,
    child: Option<Child>,
    input: Option<mpsc::Sender<String>>,
}

impl Process {
    pub fn new(root: &Path) -> Self {
        Self {
            core: crate::start::core(root),
            child: None,
            input: None,
        }
    }
    fn program(&self, once: Option<&Call>) -> Spawn {
        let mut args = vec![self.core.to_string_lossy().into_owned(), "bridge".into()];
        if let Some(call) = once {
            args.push(call.command.clone());
            if !call.argument.is_empty() {
                args.push("-".into())
            }
        } else {
            args.push("serve".into())
        }
        Spawn::new(args).with_streams(Stream::Piped, Stream::Piped, Stream::Null)
    }
}

fn worker(name: &str, body: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
        })
        .map(|_| ())
        .map_err(|_| Error::Start)
}

#[test]
fn the_process_streams_carry_utf8_lines_in_both_directions() {
    let mut p = Process::new(Path::new("root"));
    let (child_in, input) = std::io::pipe().unwrap();
    let (output, mut child_out) = std::io::pipe().unwrap();
    let (tx, rx) = mpsc::channel();
    p.connect(Lines { epoch: 8, tx }, input, output).unwrap();
    let mut child = BufReader::new(child_in);
    for id in 1..=2 {
        let mut call = Call::read("settings");
        call.argument = r#"{"text":"한글"}"#.into();
        let line = call.line(id).unwrap();
        p.write(line.clone()).unwrap();
        let mut heard = String::new();
        child.read_line(&mut heard).unwrap();
        assert_eq!(heard, line);
        writeln!(child_out, "{{\"id\":{id},\"reply\":{{\"ok\":true}}}}").unwrap();
        let Event::Heard(8, Ok(answer)) = rx.recv_timeout(Duration::from_secs(3)).unwrap() else {
            panic!()
        };
        assert!(envelope(&answer, id).is_ok());
    }
    drop(child_out);
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(3)),
        Ok(Event::Heard(8, Err(Error::Lost)))
    ));
}

impl Transport for Process {
    fn open(&mut self, lines: Lines) -> Result<(), Error> {
        let mut child = SystemStarter
            .launch(&self.program(None))
            .map_err(|_| Error::Start)?;
        let input = child.stdin.take();
        let output = child.stdout.take();
        self.child = Some(child);
        let (Some(input), Some(output)) = (input, output) else {
            self.close(true);
            return Err(Error::Start);
        };
        self.connect(lines, input, output)
    }
    fn write(&mut self, line: String) -> Result<(), Error> {
        self.input
            .as_ref()
            .ok_or(Error::Lost)?
            .send(line)
            .map_err(|_| Error::Lost)
    }
    fn close(&mut self, busy: bool) {
        self.input = None;
        if let Some(mut child) = self.child.take()
            && (busy || !matches!(child.wait_timeout(Duration::from_secs(2)), Ok(Some(_))))
        {
            let _ = child.kill();
        }
    }
    fn once(&mut self, call: Call, limit: Duration, stop: Arc<AtomicBool>, done: Done) {
        let program = self.program(Some(&call)).with_flags(job::CREATE_SUSPENDED);
        // Retain the completion if even the worker could not be made.
        let (send, receive) = mpsc::channel::<Done>();
        if worker("bridge once", move || {
            if let Ok(done) = receive.recv() {
                let answer =
                    std::panic::catch_unwind(|| run_once(program, call.argument, limit, &stop))
                        .unwrap_or(Err(Error::Fault));
                done(answer);
            }
        })
        .is_err()
        {
            done(Err(Error::Start))
        } else {
            let _ = send.send(done);
        }
    }

    fn note(&mut self, command: &str, what: &str, ms: u64) {
        eprintln!(
            "the helper (bridge serve) {what} ({command}, {:.1} s)",
            ms as f64 / 1000.
        );
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.close(true)
    }
}

fn run_once(program: Spawn, argument: String, limit: Duration, stop: &AtomicBool) -> Answer {
    if stop.load(Ordering::Acquire) {
        return Err(Error::Closed);
    }
    let start = Instant::now();
    let mut child = SystemStarter.launch(&program).map_err(|_| Error::Start)?;
    let _tree = job::own_tree(&mut child).map_err(|_| Error::Start)?;
    let mut output = child.stdout.take().ok_or(Error::Lost)?;
    let mut input = child.stdin.take().ok_or(Error::Lost)?;
    let (tx, rx) = mpsc::channel();
    worker("bridge once output", move || {
        let mut bytes = Vec::new();
        let result = output
            .read_to_end(&mut bytes)
            .map(|_| bytes)
            .map_err(|_| Error::Lost);
        let _ = tx.send(result);
    })?;
    worker("bridge once input", move || {
        let _ = input.write_all(argument.as_bytes());
    })?;
    let mut exited = false;
    loop {
        if stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Error::Timeout);
        }
        let slice = left.min(Duration::from_millis(100));
        if !exited {
            exited = child
                .wait_timeout(slice)
                .map_err(|_| Error::Lost)?
                .is_some();
            continue;
        }
        match rx.recv_timeout(slice) {
            Ok(out) => {
                return json::from_slice(&out?)
                    .ok()
                    .and_then(Reply::read)
                    .ok_or(Error::Unreadable);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Error::Lost),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

#[test]
fn only_the_core_and_never_a_console() {
    let p = Process::new(Path::new("root"));
    let serve = p.program(None);
    assert_eq!(
        serve.argv(),
        &[r"root\app\bin\codex-auto-resume.exe", "bridge", "serve"]
    );
    assert_ne!(serve.flags() & car_platform::spawn::CREATE_NO_WINDOW, 0);
    let mut c = Call::read("update");
    assert_eq!(&p.program(Some(&c)).argv()[1..], &["bridge", "update"]);
    c.argument = "{}".into();
    assert_eq!(&p.program(Some(&c)).argv()[1..], &["bridge", "update", "-"]);
}

impl Process {
    fn connect(
        &mut self,
        lines: Lines,
        mut input: impl Write + Send + 'static,
        output: impl Read + Send + 'static,
    ) -> Result<(), Error> {
        let (tx, rx) = mpsc::channel::<String>();
        self.input = Some(tx);
        let lost = lines.clone();
        let started = worker("bridge input", move || {
            for line in rx {
                if input.write_all(line.as_bytes()).is_err() || input.flush().is_err() {
                    lost.post(Err(Error::Lost));
                    break;
                }
            }
        })
        .and_then(|_| {
            worker("bridge output", move || {
                for line in BufReader::new(output).lines() {
                    let Ok(text) = line else { break };
                    if !lines.post(Ok(text)) {
                        return;
                    }
                }
                lines.post(Err(Error::Lost));
            })
        });
        if started.is_err() {
            self.close(true)
        }
        started
    }
}
