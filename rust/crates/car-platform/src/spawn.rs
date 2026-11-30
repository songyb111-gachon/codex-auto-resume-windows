//! The one place the Rust core starts a process (PLAN 6.7).
//!
//! Every console program our code starts gets `CREATE_NO_WINDOW` (brief rule 12), so no window of any kind
//! can show: a child started from a GUI-subsystem host or a watcher with no console must not open one. A
//! `Spawn` is the whole request - argument list, environment, standard streams, creation flags - and
//! `SystemStarter` is the only code with a `Command::new`; `tests` (and `tests/rustdiff/platform_diffs.py`) read
//! the source for any other. The flags are always ORed with `CREATE_NO_WINDOW`: a caller can add one
//! (`CREATE_BREAKAWAY_FROM_JOB`, `DETACHED_PROCESS`) but never take it away.
//!
//! The command line a child sees is the argument tail `list2cmdline` writes (`crate::cmdline`), as Python's
//! `subprocess` writes it; the program itself is quoted by std (always), which no program of ours parses.

use std::ffi::OsString;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::cmdline::list2cmdline;

/// `CREATE_NO_WINDOW` (`subprocess.CREATE_NO_WINDOW`, `win/kernel.NO_WINDOW`).
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `CREATE_BREAKAWAY_FROM_JOB` (`win/kernel.CREATE_BREAKAWAY_FROM_JOB`).
pub const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
pub const DETACHED_PROCESS: u32 = 0x0000_0008;
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Where a child's standard stream goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// NUL (`subprocess.DEVNULL`).
    Null,
    /// This process's own.
    Inherit,
    /// A pipe the caller reads or writes.
    Piped,
}

impl Stream {
    fn stdio(self) -> Stdio {
        match self {
            Stream::Null => Stdio::null(),
            Stream::Inherit => Stdio::inherit(),
            Stream::Piped => Stdio::piped(),
        }
    }
}

/// What can go wrong starting a program and waiting for it.
#[derive(Debug)]
pub enum SpawnError {
    /// Windows refused (the program is not there, access denied, ...).
    Os(std::io::Error),
    /// The program ran longer than it was given and was killed (`subprocess.TimeoutExpired`).
    Timeout,
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpawnError::Os(error) => write!(f, "the program could not be started: {error}"),
            SpawnError::Timeout => f.write_str("the program ran out of time"),
        }
    }
}

impl std::error::Error for SpawnError {}

/// A process to start: the whole of the request, and nothing started yet.
#[derive(Debug, Clone)]
pub struct Spawn {
    argv: Vec<String>,
    env: Option<Vec<(OsString, OsString)>>,
    extra_flags: u32,
    pub stdin: Stream,
    pub stdout: Stream,
    pub stderr: Stream,
    cwd: Option<std::path::PathBuf>,
}

impl Spawn {
    /// A program and its arguments (`argv[0]` is the program), standard streams to NUL, this process's environment.
    pub fn new<S: Into<String>>(argv: impl IntoIterator<Item = S>) -> Self {
        Spawn {
            argv: argv.into_iter().map(Into::into).collect(),
            env: None,
            extra_flags: 0,
            stdin: Stream::Null,
            stdout: Stream::Null,
            stderr: Stream::Null,
            cwd: None,
        }
    }

    /// Replace the child's whole environment (`env=` of `subprocess.run`).
    pub fn with_env(mut self, env: Vec<(OsString, OsString)>) -> Self {
        self.env = Some(env);
        self
    }

    /// Add a creation flag. `CREATE_NO_WINDOW` stays whatever is added.
    pub fn with_flags(mut self, flags: u32) -> Self {
        self.extra_flags |= flags;
        self
    }

    pub fn with_streams(mut self, stdin: Stream, stdout: Stream, stderr: Stream) -> Self {
        self.stdin = stdin;
        self.stdout = stdout;
        self.stderr = stderr;
        self
    }

    pub fn with_cwd(mut self, cwd: impl Into<std::path::PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn argv(&self) -> &[String] {
        &self.argv
    }

    pub fn env(&self) -> Option<&[(OsString, OsString)]> {
        self.env.as_deref()
    }

    /// The creation flags the process is started with: always including `CREATE_NO_WINDOW`.
    pub fn flags(&self) -> u32 {
        self.extra_flags | CREATE_NO_WINDOW
    }

    /// The command line as `subprocess.list2cmdline(argv)` writes it.
    pub fn command_line(&self) -> String {
        list2cmdline(&self.argv)
    }
}

/// The flags of the process most recently started by `SystemStarter`, for the test that reads them (0 before any).
static LAST_FLAGS: AtomicU32 = AtomicU32::new(0);

/// The creation flags `SystemStarter` applied to the last process it started.
pub fn last_started_flags() -> u32 {
    LAST_FLAGS.load(Ordering::SeqCst)
}

/// The flags the last listed `CreateProcessW` was handed (with `CREATE_UNICODE_ENVIRONMENT` and
/// `EXTENDED_STARTUPINFO_PRESENT` where they were added), for the test that reads what Windows was given, not only what
/// the request asked (0 before any).
static CREATED_FLAGS: AtomicU32 = AtomicU32::new(0);

/// The creation flags the last listed or detached start handed `CreateProcessW` itself.
pub fn last_created_flags() -> u32 {
    CREATED_FLAGS.load(Ordering::SeqCst)
}

/// Something that starts a request and waits for it: the system, or a test's stand-in.
pub trait Starter {
    /// Start `spawn`, wait up to `timeout` for it and answer its exit code (`subprocess.run(...).returncode`).
    fn run(&self, spawn: &Spawn, timeout: Duration) -> Result<i32, SpawnError>;
}

/// Windows itself.
pub struct SystemStarter;

impl SystemStarter {
    /// Start without waiting: the child is the caller's (a watcher left running, a Codex server).
    pub fn start(&self, spawn: &Spawn) -> Result<std::process::Child, SpawnError> {
        self.start_guarded(spawn, false)
    }

    /// [`SystemStarter::start`] with the caller's own `cfg!(test)` given as `test`: where the real-engine guard is on
    /// (`test`, this crate's tests or `CAR_NO_REAL_ENGINE`), this PC's Codex engine or app is refused as a program
    /// that is not there (`realengine`).
    pub fn start_guarded(
        &self,
        spawn: &Spawn,
        test: bool,
    ) -> Result<std::process::Child, SpawnError> {
        let (program, rest) = spawn.argv.split_first().ok_or_else(|| {
            SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "no program",
            ))
        })?;
        // The real-engine guard: this PC's Codex is never started from a test (`realengine`).
        let on = test || cfg!(test) || crate::realengine::switched();
        if crate::realengine::start_refused(on, &spawn.argv) {
            return Err(SpawnError::Os(std::io::Error::from_raw_os_error(2)));
        }
        // The one `Command::new` of the core (PLAN 6.7).
        let mut command = Command::new(program);
        if !rest.is_empty() {
            command.raw_arg(list2cmdline(rest));
        }
        if let Some(env) = &spawn.env {
            command.env_clear();
            command.envs(env.iter().map(|(name, value)| (name, value)));
        }
        if let Some(cwd) = &spawn.cwd {
            command.current_dir(cwd);
        }
        command
            .stdin(spawn.stdin.stdio())
            .stdout(spawn.stdout.stdio())
            .stderr(spawn.stderr.stdio());
        let flags = spawn.flags();
        command.creation_flags(flags);
        LAST_FLAGS.store(flags, Ordering::SeqCst);
        command.spawn().map_err(SpawnError::Os)
    }

    /// `subprocess.Popen(argv, cwd=..., close_fds=True, creationflags=...)` with no standard stream given, as the
    /// reference starts the Dashboard (`ui/tray/dashboard.py`): `CreateProcessW` with no application name, the whole
    /// list as `list2cmdline` writes it for its command line, **no handle inherited** (`bInheritHandles` FALSE, where
    /// std's `Command` always inherits every inheritable handle) and no `STARTF_USESTDHANDLES` (the request's streams
    /// are not used), this process's environment (a request with its own is refused: no caller gives one), the
    /// request's flags (with `CREATE_NO_WINDOW`) and working folder. Nothing is waited for: both handles are closed and
    /// the child's pid answered. The real-engine guard is [`SystemStarter::start_guarded`]'s.
    pub fn start_inheriting_nothing(&self, spawn: &Spawn, test: bool) -> Result<u32, SpawnError> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
        };
        use windows::core::{PCWSTR, PWSTR};
        if spawn.argv.is_empty() {
            return Err(SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "no program",
            )));
        }
        if spawn.env.is_some() {
            return Err(SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "an environment of its own is not passed this way",
            )));
        }
        let on = test || cfg!(test) || crate::realengine::switched();
        if crate::realengine::start_refused(on, &spawn.argv) {
            return Err(SpawnError::Os(std::io::Error::from_raw_os_error(2)));
        }
        let mut line: Vec<u16> = list2cmdline(&spawn.argv).encode_utf16().collect();
        line.push(0);
        let folder: Option<Vec<u16>> = spawn.cwd.as_ref().map(|cwd| {
            use std::os::windows::ffi::OsStrExt;
            cwd.as_os_str().encode_wide().chain([0]).collect()
        });
        let flags = spawn.flags();
        let startup = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        LAST_FLAGS.store(flags, Ordering::SeqCst);
        // SAFETY: every buffer handed over lives across the call and is NUL-terminated; `line` is writable, as
        // CreateProcessW asks of its command line; `started` is written by the call and its handles closed below.
        let made = unsafe {
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(flags),
                None,
                folder
                    .as_ref()
                    .map_or(PCWSTR::null(), |folder| PCWSTR(folder.as_ptr())),
                &startup,
                &mut started,
            )
        };
        if let Err(error) = made {
            return Err(SpawnError::Os(os_refusal(&error)));
        }
        // SAFETY: the two handles CreateProcessW gave, closed once each; nothing waits on the child.
        unsafe {
            let _ = CloseHandle(started.hThread);
            let _ = CloseHandle(started.hProcess);
        }
        Ok(started.dwProcessId)
    }

    /// `subprocess.Popen(argv, cwd=..., env=..., close_fds=True, creationflags=..., stdin=DEVNULL, stdout=DEVNULL,
    /// stderr=DEVNULL)`, as the reference starts every process that outlives its caller (the watcher from setup, the
    /// Dashboard's Start and the start with Codex; the launcher's child and its relaunch): `CreateProcessW` with no
    /// application name and the whole list as `list2cmdline` writes it, `STARTF_USESTDHANDLES` with the three
    /// streams on NUL - three inheritable duplicates of one NUL handle, as `Popen._make_inheritable` makes them - and
    /// `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` naming only those three, so the child inherits **nothing else** this
    /// process holds: not the pipes its own caller handed it (review install2 B1: an installer reading this
    /// process's output would otherwise wait until the child ends). The request's environment where it has one
    /// (sorted without regard to case, as Windows asks), else this process's; its flags (with `CREATE_NO_WINDOW`)
    /// and working folder. A request whose streams are not all NUL is refused: a stream this process reads is not a
    /// detached start. The real-engine guard is [`SystemStarter::start_guarded`]'s.
    pub fn start_detached(&self, spawn: &Spawn, test: bool) -> Result<Detached, SpawnError> {
        use windows::Win32::Foundation::{
            CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, GENERIC_READ, GENERIC_WRITE,
            HANDLE,
        };
        use windows::Win32::Security::SECURITY_ATTRIBUTES;
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows::Win32::System::Threading::{
            CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
        };
        use windows::core::w;
        if spawn.argv.is_empty() {
            return Err(SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "no program",
            )));
        }
        if [spawn.stdin, spawn.stdout, spawn.stderr] != [Stream::Null; 3] {
            return Err(SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "a detached start has its three streams on NUL",
            )));
        }
        let on = test || cfg!(test) || crate::realengine::switched();
        if crate::realengine::start_refused(on, &spawn.argv) {
            return Err(SpawnError::Os(std::io::Error::from_raw_os_error(2)));
        }
        let mut line: Vec<u16> = list2cmdline(&spawn.argv).encode_utf16().collect();
        line.push(0);
        let folder: Option<Vec<u16>> = spawn.cwd.as_ref().map(|cwd| {
            use std::os::windows::ffi::OsStrExt;
            cwd.as_os_str().encode_wide().chain([0]).collect()
        });
        let block = spawn.env.as_deref().map(environment_block);
        let mut flags = spawn.flags() | EXTENDED_STARTUPINFO_PRESENT.0;
        if block.is_some() {
            flags |= CREATE_UNICODE_ENVIRONMENT.0;
        }
        // NUL, opened once (`os.open(os.devnull, os.O_RDWR)`) and handed down as three inheritable duplicates.
        let plain = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: false.into(),
        };
        // SAFETY: a NUL-terminated name and attributes that live across the call; the handle is closed below.
        let nul = unsafe {
            CreateFileW(
                w!("NUL"),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                Some(&plain),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .map_err(|error| SpawnError::Os(os_refusal(&error)))?;
        let mut streams = [HANDLE::default(); 3];
        let mut duplicated = Ok(());
        for slot in &mut streams {
            // SAFETY: this process's own NUL handle duplicated into this process; each copy is closed below.
            duplicated = unsafe {
                DuplicateHandle(
                    GetCurrentProcess(),
                    nul,
                    GetCurrentProcess(),
                    slot,
                    0,
                    true,
                    DUPLICATE_SAME_ACCESS,
                )
            };
            if duplicated.is_err() {
                break;
            }
        }
        let close_streams = |streams: &[HANDLE; 3]| {
            // SAFETY: handles this function opened, each closed once; an empty slot is skipped.
            unsafe {
                for each in streams.iter().filter(|each| !each.is_invalid()) {
                    let _ = CloseHandle(*each);
                }
                let _ = CloseHandle(nul);
            }
        };
        if let Err(error) = duplicated {
            close_streams(&streams);
            return Err(SpawnError::Os(os_refusal(&error)));
        }
        LAST_FLAGS.store(flags, Ordering::SeqCst);
        // The one CreateProcessW of the listed starts (`create_listed`): the three NUL duplicates in
        // STARTF_USESTDHANDLES and in the handle list, nothing else inherited.
        let made = create_listed(Creation {
            application: None,
            line: &mut line,
            flags,
            environment: block.as_deref(),
            folder: folder.as_deref(),
            streams,
            listed: &streams,
        });
        close_streams(&streams);
        let started = made.map_err(|error| SpawnError::Os(os_refusal(&error)))?;
        // SAFETY: the thread handle CreateProcessW gave, closed once; the process handle is owned from here on.
        let process = unsafe {
            use std::os::windows::io::FromRawHandle;
            let _ = CloseHandle(started.hThread);
            std::os::windows::io::OwnedHandle::from_raw_handle(started.hProcess.0)
        };
        Ok(Detached {
            process,
            pid: started.dwProcessId,
        })
    }
}

/// What Windows refused, as an `OSError` carries it: a Win32 error's own code, else the text.
fn os_refusal(error: &windows::core::Error) -> std::io::Error {
    let code = error.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        std::io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        std::io::Error::other(error.message())
    }
}

/// A Unicode environment block: `NAME=value` each ended by a NUL, sorted by name without regard to case (as Windows
/// asks, and as `_winapi.CreateProcess` writes it), a later name of the same spelling in another case replacing the
/// earlier; the block ended by one more NUL.
pub fn environment_block(env: &[(OsString, OsString)]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut kept: Vec<(Vec<u16>, &OsString, &OsString)> = Vec::new();
    for (name, value) in env {
        let key: Vec<u16> = name
            .encode_wide()
            .map(|unit| {
                if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
                    unit - 32
                } else {
                    unit
                }
            })
            .collect();
        match kept.iter_mut().find(|(each, _, _)| *each == key) {
            Some(found) => *found = (key, name, value),
            None => kept.push((key, name, value)),
        }
    }
    kept.sort_by(|left, right| left.0.cmp(&right.0));
    let mut block = Vec::new();
    for (_, name, value) in kept {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// A process [`SystemStarter::start_detached`] started, with no stream of it held: what `subprocess.Popen` gives its
/// caller of such a child - its id, whether it has ended (`poll`), a wait and a kill.
#[derive(Debug)]
pub struct Detached {
    process: std::os::windows::io::OwnedHandle,
    pid: u32,
}

impl Detached {
    /// `Popen.pid`.
    pub fn id(&self) -> u32 {
        self.pid
    }

    fn raw(&self) -> windows::Win32::Foundation::HANDLE {
        use std::os::windows::io::AsRawHandle;
        windows::Win32::Foundation::HANDLE(self.process.as_raw_handle())
    }

    fn code(&self) -> std::io::Result<i32> {
        let mut code = 0u32;
        // SAFETY: the process handle this value owns; `code` is written by the call.
        unsafe { windows::Win32::System::Threading::GetExitCodeProcess(self.raw(), &mut code) }
            .map_err(|error| os_refusal(&error))?;
        Ok(code as i32)
    }

    /// `Popen.poll()`: the exit code once it has ended, None while it runs.
    pub fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        // SAFETY: the process handle this value owns.
        let answer =
            unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.raw(), 0) };
        if answer == WAIT_OBJECT_0 {
            return self.code().map(Some);
        }
        Ok(None)
    }

    /// `Popen.wait()`: its exit code, once it has ended.
    pub fn wait(&mut self) -> std::io::Result<i32> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        // SAFETY: the process handle this value owns.
        let answer =
            unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.raw(), u32::MAX) };
        if answer != WAIT_OBJECT_0 {
            return Err(std::io::Error::last_os_error());
        }
        self.code()
    }

    /// `Popen.kill()`.
    pub fn kill(&mut self) -> std::io::Result<()> {
        // SAFETY: the process handle this value owns.
        unsafe { windows::Win32::System::Threading::TerminateProcess(self.raw(), 1) }
            .map_err(|error| os_refusal(&error))
    }
}

impl std::os::windows::io::AsRawHandle for Detached {
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self.process.as_raw_handle()
    }
}

impl Starter for SystemStarter {
    fn run(&self, spawn: &Spawn, timeout: Duration) -> Result<i32, SpawnError> {
        let mut child = self.start_listed(spawn)?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.code().unwrap_or(-1)),
                Ok(None) => {}
                Err(error) => return Err(SpawnError::Os(error)),
            }
            if started.elapsed() >= timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SpawnError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

// ------------------------------------------------------------------------------------------------ the listed start
//
// Seat spawnfix (AUDIT-v0628 :419, AUDIT-CLASSIFY-2 P6): every v0.6.26 `subprocess.Popen` on Windows (close_fds=True,
// 3.14.10's default) hands its child a PROC_THREAD_ATTRIBUTE_HANDLE_LIST naming only the three standard streams, so no
// other inheritable handle of the parent reaches it. std's `Command` inherits every inheritable handle
// (`bInheritHandles` TRUE, no list), and its `Child` cannot be made from a handle, so the start below is std's own -
// the program found where std finds it, the command line std writes, the streams std makes, `CREATE_UNICODE_
// ENVIRONMENT` as std adds it - with the one difference: the handle list.

/// A child [`SystemStarter::start_listed`] started: what std's `Child` gives its caller - the three ends of the
/// pipes the request asked for (`stdin`, `stdout`, `stderr`, std's own pipe types made from the handles), the id, a
/// wait with and without a time limit, `try_wait` and a kill of this child only.
#[derive(Debug)]
pub struct Child {
    process: std::os::windows::io::OwnedHandle,
    _thread: std::os::windows::io::OwnedHandle,
    pid: u32,
    /// The write end of the child's standard input, where the request piped it.
    pub stdin: Option<std::process::ChildStdin>,
    /// The read end of the child's standard output, where the request piped it.
    pub stdout: Option<std::process::ChildStdout>,
    /// The read end of the child's standard error, where the request piped it.
    pub stderr: Option<std::process::ChildStderr>,
}

impl Child {
    fn raw(&self) -> windows::Win32::Foundation::HANDLE {
        use std::os::windows::io::AsRawHandle;
        windows::Win32::Foundation::HANDLE(self.process.as_raw_handle())
    }

    /// `Child::id`: the process id.
    pub fn id(&self) -> u32 {
        self.pid
    }

    fn status(&self) -> std::io::Result<std::process::ExitStatus> {
        use std::os::windows::process::ExitStatusExt;
        let mut code = 0u32;
        // SAFETY: the process handle this value owns; `code` is written by the call.
        unsafe { windows::Win32::System::Threading::GetExitCodeProcess(self.raw(), &mut code) }
            .map_err(|error| os_refusal(&error))?;
        Ok(std::process::ExitStatus::from_raw(code))
    }

    /// `Child::try_wait`: the exit status once it has ended, None while it runs.
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.wait_timeout(Duration::ZERO)
    }

    /// The exit status once it has ended within `limit`, None if it still runs then (`Popen.wait(timeout)` without
    /// the raise). Standard input is left as it is.
    pub fn wait_timeout(
        &mut self,
        limit: Duration,
    ) -> std::io::Result<Option<std::process::ExitStatus>> {
        use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        // A limit past u32::MAX - 1 milliseconds is as long as Windows can wait short of INFINITE.
        let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the process handle this value owns.
        let answer =
            unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.raw(), millis) };
        if answer == WAIT_OBJECT_0 {
            return self.status().map(Some);
        }
        if answer == WAIT_TIMEOUT {
            return Ok(None);
        }
        Err(std::io::Error::last_os_error())
    }

    /// `Child::wait`: standard input closed first (as std closes it, so a child reading it to its end can end),
    /// then the exit status once it has ended.
    pub fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        drop(self.stdin.take());
        // SAFETY: the process handle this value owns.
        let answer = unsafe {
            windows::Win32::System::Threading::WaitForSingleObject(
                self.raw(),
                windows::Win32::System::Threading::INFINITE,
            )
        };
        if answer != WAIT_OBJECT_0 {
            return Err(std::io::Error::last_os_error());
        }
        self.status()
    }

    /// `Child::kill`: TerminateProcess with exit code 1; a child already ended (Windows answers access denied then)
    /// is not an error, as std has it.
    pub fn kill(&mut self) -> std::io::Result<()> {
        // SAFETY: the process handle this value owns.
        let ended = unsafe { windows::Win32::System::Threading::TerminateProcess(self.raw(), 1) };
        match ended {
            Ok(()) => Ok(()),
            Err(error) => {
                let refused = os_refusal(&error);
                if refused.raw_os_error() != Some(5) || self.try_wait().is_err() {
                    return Err(refused);
                }
                Ok(())
            }
        }
    }

    /// `Child::wait_with_output`: standard input closed, standard output and error read to their ends (together,
    /// where both are piped), then the exit status.
    pub fn wait_with_output(mut self) -> std::io::Result<std::process::Output> {
        use std::io::Read;
        drop(self.stdin.take());
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        match (self.stdout.take(), self.stderr.take()) {
            (None, None) => {}
            (Some(mut out), None) => {
                out.read_to_end(&mut stdout)?;
            }
            (None, Some(mut err)) => {
                err.read_to_end(&mut stderr)?;
            }
            (Some(mut out), Some(mut err)) => {
                let errors = std::thread::spawn(move || {
                    let mut read = Vec::new();
                    err.read_to_end(&mut read).map(|_| read)
                });
                let printed = out.read_to_end(&mut stdout);
                stderr = errors.join().map_err(|_| {
                    std::io::Error::other("the reader of standard error panicked")
                })??;
                printed?;
            }
        }
        let status = self.wait()?;
        Ok(std::process::Output {
            status,
            stdout,
            stderr,
        })
    }
}

impl std::os::windows::io::AsRawHandle for Child {
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self.process.as_raw_handle()
    }
}

/// std's refusal of a NUL in what it hands Windows (`ensure_no_nuls`).
fn no_nuls(text: &std::ffi::OsStr) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    if text.encode_wide().any(|unit| unit == 0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "nul byte found in provided data",
        ));
    }
    Ok(())
}

/// std's `fill_utf16_buf`: a call that writes a wide string into the buffer it is handed and answers its length,
/// asked again with a larger buffer while the answer does not fit; the string without its NUL.
fn fill_wide(mut call: impl FnMut(&mut [u16]) -> u32) -> std::io::Result<Vec<u16>> {
    use windows::Win32::Foundation::{GetLastError, SetLastError, WIN32_ERROR};
    let mut size = 512usize;
    loop {
        let mut buffer = vec![0u16; size];
        // SAFETY: only this thread's last error is set.
        unsafe { SetLastError(WIN32_ERROR(0)) };
        let written = call(&mut buffer) as usize;
        if written == 0 {
            // SAFETY: only this thread's last error is read.
            let last = unsafe { GetLastError() };
            if last.0 != 0 {
                return Err(std::io::Error::from_raw_os_error(last.0 as i32));
            }
            return Ok(Vec::new());
        }
        if written >= size {
            // Too small: the answer is the size it needs (with its NUL), or the buffer was filled to its end.
            size = if written == size {
                size.saturating_mul(2)
            } else {
                written
            };
            continue;
        }
        buffer.truncate(written);
        return Ok(buffer);
    }
}

/// `GetFullPathNameW` of a NUL-ended wide path, without its NUL.
fn full_path(path: &[u16]) -> std::io::Result<Vec<u16>> {
    // SAFETY: `path` is NUL-terminated and lives across the call; the buffer is the call's to fill.
    fill_wide(|buffer| unsafe {
        windows::Win32::Storage::FileSystem::GetFullPathNameW(
            windows::core::PCWSTR(path.as_ptr()),
            Some(buffer),
            None,
        )
    })
}

fn system_folder() -> std::io::Result<Vec<u16>> {
    // SAFETY: the buffer is the call's to fill.
    fill_wide(|buffer| unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(buffer))
    })
}

fn windows_folder() -> std::io::Result<Vec<u16>> {
    // SAFETY: the buffer is the call's to fill.
    fill_wide(|buffer| unsafe {
        windows::Win32::System::SystemInformation::GetWindowsDirectoryW(Some(buffer))
    })
}

const SEP: u16 = b'\\' as u16;
const ALT_SEP: u16 = b'/' as u16;
const COLON: u16 = b':' as u16;
const QUERY: u16 = b'?' as u16;
const VERBATIM: [u16; 4] = [SEP, SEP, QUERY, SEP];
const NT_PREFIX: [u16; 4] = [SEP, QUERY, QUERY, SEP];

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// std's `get_long_path(path, false)`: an absolute path short of 248 units as it is, anything else made absolute
/// (`GetFullPathNameW`) and given the verbatim prefix only where it is that long. `path` ends with its NUL.
fn long_path(path: Vec<u16>) -> std::io::Result<Vec<u16>> {
    const LEGACY_MAX_PATH: usize = 248;
    const DOT: u16 = b'.' as u16;
    if path.starts_with(&VERBATIM) || path.starts_with(&NT_PREFIX) || path == [0] {
        return Ok(path);
    }
    if path.len() < LEGACY_MAX_PATH {
        match path.as_slice() {
            [drive, COLON, 0] | [drive, COLON, SEP | ALT_SEP, ..]
                if *drive != SEP && *drive != ALT_SEP =>
            {
                return Ok(path);
            }
            [SEP | ALT_SEP, SEP | ALT_SEP, ..] => return Ok(path),
            _ => {}
        }
    }
    let absolute = full_path(&path)?;
    let mut made = Vec::with_capacity(absolute.len() + 9);
    let mut rest: &[u16] = &absolute;
    if absolute.len() + 1 >= LEGACY_MAX_PATH {
        let unc = wide(r"\\?\UNC\");
        let prefix: &[u16] = match absolute.as_slice() {
            [_, COLON, SEP, ..] => &VERBATIM,
            [SEP, SEP, DOT, SEP, ..] => {
                rest = &absolute[4..];
                &VERBATIM
            }
            [SEP, SEP, QUERY, SEP, ..] | [SEP, QUERY, QUERY, SEP, ..] => &[],
            [SEP, SEP, ..] => {
                rest = &absolute[2..];
                &unc
            }
            _ => &[],
        };
        made.extend_from_slice(prefix);
    }
    made.extend_from_slice(rest);
    made.push(0);
    Ok(made)
}

/// std's `to_user_path`: a path as the NUL-ended wide string a program is started by - a short verbatim path without
/// its prefix where that names the same file, else [`long_path`].
fn user_path(path: &std::ffi::OsStr) -> std::io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut path: Vec<u16> = path.encode_wide().collect();
    if path.contains(&0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "strings passed to WinAPI cannot contain NULs",
        ));
    }
    path.push(0);
    if path.len() > 260 {
        return Ok(path);
    }
    let (u, n, c) = (u16::from(b'U'), u16::from(b'N'), u16::from(b'C'));
    match path.as_slice() {
        [SEP, SEP, QUERY, SEP, _, COLON, SEP, ..] => {
            let full = full_path(&path[4..])?;
            if full == path[4..path.len() - 1] {
                let mut plain = full;
                plain.push(0);
                return Ok(plain);
            }
            Ok(path)
        }
        [SEP, SEP, QUERY, SEP, first, second, third, SEP, ..]
            if (*first, *second, *third) == (u, n, c) =>
        {
            path[6] = SEP;
            let full = full_path(&path[6..])?;
            if full == path[6..path.len() - 1] {
                let mut plain = full;
                plain.push(0);
                return Ok(plain);
            }
            path[6] = c;
            Ok(path)
        }
        _ => long_path(path),
    }
}

/// std's `program_exists`: the path as [`user_path`] writes it, where Windows has attributes for it.
fn program_exists(path: &std::path::Path) -> Option<Vec<u16>> {
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let path = user_path(path.as_os_str()).ok()?;
    // SAFETY: a NUL-terminated path that lives across the call.
    let attributes = unsafe { GetFileAttributesW(windows::core::PCWSTR(path.as_ptr())) };
    (attributes != INVALID_FILE_ATTRIBUTES).then_some(path)
}

/// std's `resolve_exe`: the program a start names, found as std finds it - a path (with a separator) as it is, `.exe`
/// tried first where it has none; a bare name searched for in the child's PATH (where the request gives an
/// environment of its own), this program's folder, the system folders and this process's PATH, `.exe` added where
/// the name has no extension. The answer ends with its NUL.
fn resolve_program(
    program: &std::ffi::OsStr,
    child_paths: Option<&std::ffi::OsStr>,
) -> std::io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStringExt;
    let bytes = program.as_encoded_bytes();
    let verbatim = bytes.starts_with(br"\\?\");
    let trailing = bytes
        .last()
        .is_some_and(|last| *last == b'\\' || (!verbatim && *last == b'/'));
    if bytes.is_empty() || trailing {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "program path has no file name",
        ));
    }
    let has_exe_suffix = bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe");
    if bytes.iter().any(|byte| *byte == b'\\' || *byte == b'/') {
        if has_exe_suffix {
            return user_path(program);
        }
        let mut with_exe = program.to_os_string();
        with_exe.push(".exe");
        if let Some(found) = program_exists(std::path::Path::new(&with_exe)) {
            return Ok(found);
        }
        let mut path = std::path::PathBuf::from(with_exe);
        path.set_extension("");
        return user_path(path.as_os_str());
    }
    no_nuls(program)?;
    let has_extension = bytes.contains(&b'.');
    let exists = |mut folder: std::path::PathBuf| {
        folder.push(program);
        if !has_extension {
            folder.set_extension("exe");
        }
        program_exists(&folder)
    };
    let usable = |paths: &std::ffi::OsStr| {
        std::env::split_paths(paths)
            .filter(|path| !path.as_os_str().is_empty())
            .collect::<Vec<_>>()
    };
    // 1. The child's PATH.
    if let Some(paths) = child_paths {
        for folder in usable(paths) {
            if let Some(found) = exists(folder) {
                return Ok(found);
            }
        }
    }
    // 2. This program's folder.
    if let Ok(mut own) = std::env::current_exe() {
        own.pop();
        if let Some(found) = exists(own) {
            return Ok(found);
        }
    }
    // 3, 4. The system folders.
    for folder in [system_folder(), windows_folder()].into_iter().flatten() {
        if let Some(found) = exists(std::ffi::OsString::from_wide(&folder).into()) {
            return Ok(found);
        }
    }
    // 5. This process's PATH.
    if let Some(paths) = std::env::var_os("PATH") {
        for folder in usable(&paths) {
            if let Some(found) = exists(folder) {
                return Ok(found);
            }
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "program not found",
    ))
}

/// Whether a NUL-ended wide path ends in `.bat` or `.cmd` (any case), as std asks before it hands a script to
/// cmd.exe.
fn is_script(program: &[u16]) -> std::io::Result<bool> {
    let bare = &program[..program.len().saturating_sub(1)];
    let named = if bare.starts_with(&VERBATIM) || bare.starts_with(&NT_PREFIX) {
        bare.to_vec()
    } else {
        full_path(program)?
    };
    let Some(tail) = named.len().checked_sub(4).map(|start| &named[start..]) else {
        return Ok(false);
    };
    let lower: Vec<u16> = tail
        .iter()
        .map(|unit| {
            if (u16::from(b'A')..=u16::from(b'Z')).contains(unit) {
                unit + 32
            } else {
                *unit
            }
        })
        .collect();
    Ok(lower == wide(".bat") || lower == wide(".cmd"))
}

/// The application name and command line std hands `CreateProcessW` for `argv`: the program as [`resolve_program`]
/// finds it, and `"argv[0]"` then the argument tail `list2cmdline` writes (one raw argument, as the start always
/// passed it); for a `.bat`/`.cmd` script, cmd.exe and `cmd.exe /e:ON /v:OFF /d /c ""script" tail"`. Both end with
/// their NUL.
fn program_and_line(
    argv: &[String],
    child_paths: Option<&std::ffi::OsStr>,
) -> std::io::Result<(Vec<u16>, Vec<u16>)> {
    const QUOTE: u16 = b'"' as u16;
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no program"))?;
    let resolved = resolve_program(std::ffi::OsStr::new(program), child_paths)?;
    let tail = (!rest.is_empty()).then(|| list2cmdline(rest));
    if is_script(&resolved)? {
        let mut cmd = system_folder()?;
        cmd.extend(wide("\\cmd.exe"));
        cmd.push(0);
        let script = &resolved[..resolved.len() - 1];
        if script.contains(&QUOTE) || script.last() == Some(&SEP) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Windows file names may not contain `\"` or end with `\\`",
            ));
        }
        let mut line = wide("cmd.exe /e:ON /v:OFF /d /c \"\"");
        line.extend_from_slice(script);
        line.push(QUOTE);
        if let Some(tail) = &tail {
            no_nuls(std::ffi::OsStr::new(tail))?;
            line.push(u16::from(b' '));
            line.extend(wide(tail));
        }
        line.push(QUOTE);
        line.push(0);
        return Ok((cmd, line));
    }
    no_nuls(std::ffi::OsStr::new(program))?;
    let mut line = vec![QUOTE];
    line.extend(wide(program));
    line.push(QUOTE);
    if let Some(tail) = &tail {
        no_nuls(std::ffi::OsStr::new(tail))?;
        line.push(u16::from(b' '));
        line.extend(wide(tail));
    }
    line.push(0);
    Ok((resolved, line))
}

/// std's `make_dirp`: the working folder as a NUL-ended wide string, a verbatim prefix taken off where the folder is
/// the same without it (a process's current folder takes no verbatim path).
fn working_folder(cwd: &std::path::Path) -> std::io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    no_nuls(cwd.as_os_str())?;
    let mut folder: Vec<u16> = cwd.as_os_str().encode_wide().chain([0]).collect();
    let exact = |path: &[u16]| full_path(path).is_ok_and(|full| full == path[..path.len() - 1]);
    if folder.starts_with(&wide(r"\\?\UNC")) {
        let start = r"\\?\UN".len();
        folder[start] = SEP;
        if exact(&folder[start..]) {
            return Ok(folder[start..].to_vec());
        }
        folder[start] = u16::from(b'C');
        return Ok(folder);
    }
    if folder.starts_with(&VERBATIM) && exact(&folder[4..]) {
        return Ok(folder[4..].to_vec());
    }
    Ok(folder)
}

/// A pipe for one standard stream, as std makes it: this process's end a named pipe opened for overlapped I/O (what
/// std's `ChildStdin`/`ChildStdout`/`ChildStderr` read and write with), 64 KiB each way, one instance, no remote
/// client; the child's end opened on it for synchronous I/O, inheritable. Answers (ours, theirs).
fn stream_pipe(
    ours_readable: bool,
) -> std::io::Result<(
    std::os::windows::io::OwnedHandle,
    std::os::windows::io::OwnedHandle,
)> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, GENERIC_READ, GENERIC_WRITE, GetLastError,
    };
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
        FILE_FLAGS_AND_ATTRIBUTES, FILE_READ_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING,
        PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND,
    };
    use windows::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    const CAPACITY: u32 = 64 * 1024;
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut tries = 0;
    loop {
        tries += 1;
        let random = crate::random::token_hex(8).unwrap_or_default();
        let mut name = wide(&format!(
            r"\\.\pipe\car-spawn.{}.{}.{random}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        name.push(0);
        let direction = if ours_readable {
            PIPE_ACCESS_INBOUND
        } else {
            PIPE_ACCESS_OUTBOUND
        };
        // SAFETY: a NUL-terminated name that lives across the call; the handle is owned below.
        let ours = unsafe {
            CreateNamedPipeW(
                windows::core::PCWSTR(name.as_ptr()),
                direction | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                CAPACITY,
                CAPACITY,
                0,
                None,
            )
        };
        if ours.is_invalid() {
            // SAFETY: only this thread's last error is read.
            let last = unsafe { GetLastError() };
            if last == ERROR_ACCESS_DENIED && tries < 10 {
                continue;
            }
            return Err(std::io::Error::from_raw_os_error(last.0 as i32));
        }
        // SAFETY: the handle CreateNamedPipeW just made, owned once.
        let ours = unsafe { OwnedHandle::from_raw_handle(ours.0) };
        let inheritable = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: true.into(),
        };
        let access = if ours_readable {
            GENERIC_WRITE.0 | FILE_READ_ATTRIBUTES.0
        } else {
            GENERIC_READ.0
        };
        // SAFETY: the pipe's NUL-terminated name and attributes that live across the call; the handle is owned below.
        let theirs = unsafe {
            CreateFileW(
                windows::core::PCWSTR(name.as_ptr()),
                access,
                FILE_SHARE_MODE(0),
                Some(&inheritable),
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .map_err(|error| os_refusal(&error))?;
        // SAFETY: the handle CreateFileW just opened, owned once.
        let theirs = unsafe { OwnedHandle::from_raw_handle(theirs.0) };
        return Ok((ours, theirs));
    }
}

/// NUL opened for a child's stream as std opens it: for reading (standard input) or writing (the others), shared,
/// inheritable.
fn stream_null(input: bool) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    let inheritable = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    let access = if input {
        GENERIC_READ.0
    } else {
        GENERIC_WRITE.0
    };
    // SAFETY: a NUL-terminated name and attributes that live across the call; the handle is owned below.
    let nul = unsafe {
        CreateFileW(
            windows::core::w!(r"\\.\NUL"),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            Some(&inheritable),
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(|error| {
        let refused = os_refusal(&error);
        std::io::Error::new(
            refused.kind(),
            format!("failed to open NUL device for a child's stream: {refused}"),
        )
    })?;
    // SAFETY: the handle CreateFileW just opened, owned once.
    Ok(unsafe { OwnedHandle::from_raw_handle(nul.0) })
}

/// This process's own standard stream handed to a child as std hands it: an inheritable duplicate, or no handle
/// where this process has none.
fn stream_inherited(
    which: windows::Win32::System::Console::STD_HANDLE,
) -> std::io::Result<Option<std::os::windows::io::OwnedHandle>> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
    use windows::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: GetStdHandle only reads this process's standard handle.
    let Ok(own) = (unsafe { windows::Win32::System::Console::GetStdHandle(which) }) else {
        return Ok(None);
    };
    if own.0.is_null() {
        return Ok(None);
    }
    let mut copy = HANDLE::default();
    // SAFETY: this process's own handle duplicated into this process; the copy is owned below.
    unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            own,
            GetCurrentProcess(),
            &mut copy,
            0,
            true,
            DUPLICATE_SAME_ACCESS,
        )
    }
    .map_err(|error| os_refusal(&error))?;
    // SAFETY: the duplicate just made, owned once.
    Ok(Some(unsafe { OwnedHandle::from_raw_handle(copy.0) }))
}

/// `Popen._filter_handle_list`: no empty slot, no handle twice, and no console pseudo-handle (its low two bits set
/// and a character device), which a handle list refuses.
fn listed_handles(
    handles: &[windows::Win32::Foundation::HANDLE],
) -> Vec<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::Storage::FileSystem::{FILE_TYPE_CHAR, GetFileType};
    let mut listed: Vec<windows::Win32::Foundation::HANDLE> = Vec::new();
    for handle in handles {
        if handle.0.is_null() || listed.contains(handle) {
            continue;
        }
        // SAFETY: GetFileType only asks the type of a handle this process holds.
        let console =
            handle.0 as usize & 0x3 == 0x3 && unsafe { GetFileType(*handle) } == FILE_TYPE_CHAR;
        if !console {
            listed.push(*handle);
        }
    }
    listed
}

/// One `CreateProcessW`: with `listed` an attribute list holding `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` of exactly those
/// handles and `bInheritHandles` TRUE; with `listed` empty no list and `bInheritHandles` FALSE, as `Popen` with
/// close_fds=True starts a child it hands no stream. `streams` go to STARTF_USESTDHANDLES where any is set.
struct Creation<'a> {
    application: Option<&'a [u16]>,
    line: &'a mut [u16],
    flags: u32,
    environment: Option<&'a [u16]>,
    folder: Option<&'a [u16]>,
    streams: [windows::Win32::Foundation::HANDLE; 3],
    listed: &'a [windows::Win32::Foundation::HANDLE],
}

fn create_listed(
    creation: Creation<'_>,
) -> windows::core::Result<windows::Win32::System::Threading::PROCESS_INFORMATION> {
    use windows::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
        STARTF_USESTDHANDLES, STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute,
    };
    use windows::core::{PCWSTR, PWSTR};
    let Creation {
        application,
        line,
        mut flags,
        environment,
        folder,
        streams,
        listed,
    } = creation;
    let mut startup = STARTUPINFOEXW {
        StartupInfo: STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    if streams.iter().any(|each| !each.0.is_null()) {
        startup.StartupInfo.dwFlags |= STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = streams[0];
        startup.StartupInfo.hStdOutput = streams[1];
        startup.StartupInfo.hStdError = streams[2];
    }
    // The attribute list: its size asked first (the call that asks fails by design), then made in a buffer of
    // pointers (aligned as the list must be).
    let mut buffer: Vec<usize> = Vec::new();
    let mut list = LPPROC_THREAD_ATTRIBUTE_LIST(std::ptr::null_mut());
    if !listed.is_empty() {
        let mut size = 0usize;
        // SAFETY: a size query; nothing is written but `size`.
        let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) };
        buffer = vec![0usize; size.div_ceil(std::mem::size_of::<usize>()).max(1)];
        list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
        // SAFETY: `buffer` holds at least `size` bytes and outlives the list, which is deleted below.
        unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) }?;
        // SAFETY: the handle array outlives the list (CreateProcessW reads it); its size is the array's.
        let updated = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(listed.as_ptr().cast()),
                std::mem::size_of_val(listed),
                None,
                None,
            )
        };
        if let Err(error) = updated {
            // SAFETY: the list initialised above, deleted once.
            unsafe { DeleteProcThreadAttributeList(list) };
            return Err(error);
        }
        startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = list;
        flags |= EXTENDED_STARTUPINFO_PRESENT.0;
    }
    let mut started = PROCESS_INFORMATION::default();
    CREATED_FLAGS.store(flags, Ordering::SeqCst);
    // SAFETY: every buffer handed over lives across the call and is NUL-terminated (the environment block twice);
    // `line` is writable, as CreateProcessW asks; `startup` is a STARTUPINFOEXW where EXTENDED_STARTUPINFO_PRESENT
    // says so and its leading STARTUPINFOW otherwise (its cb says which); `started` is written by the call.
    let made = unsafe {
        CreateProcessW(
            application.map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr())),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            !listed.is_empty(),
            PROCESS_CREATION_FLAGS(flags),
            environment.map(|block| block.as_ptr().cast()),
            folder.map_or(PCWSTR::null(), |folder| PCWSTR(folder.as_ptr())),
            (&raw const startup).cast(),
            &mut started,
        )
    };
    if !listed.is_empty() {
        // SAFETY: the list initialised above, deleted once; `buffer` is dropped after it.
        unsafe { DeleteProcThreadAttributeList(list) };
    }
    drop(buffer);
    made.map(|()| started)
}

impl SystemStarter {
    /// [`SystemStarter::start_listed_guarded`] with the real-engine guard of this crate's own tests and
    /// `CAR_NO_REAL_ENGINE` only.
    pub fn start_listed(&self, spawn: &Spawn) -> Result<Child, SpawnError> {
        self.start_listed_guarded(spawn, false)
    }

    /// Start `spawn` and hand back its [`Child`]: `subprocess.Popen(argv, ..., close_fds=True)` with its streams
    /// (NUL, this process's own, or a pipe the caller reads or writes), started as std's `Command` starts it (the
    /// program found as std finds it, `"argv[0]"` then the `list2cmdline` tail, the request's environment block,
    /// working folder and flags - always with `CREATE_NO_WINDOW`, and `CREATE_UNICODE_ENVIRONMENT` as std adds it),
    /// with the reference's one difference: `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` names the child's stream handles and
    /// nothing else, so no other inheritable handle of this process reaches it (with no stream handed at all,
    /// nothing is inherited). The child's ends are closed here once it is started, so ours sees a stream's end when
    /// the child closes its. Where the real-engine guard is on (`test`, this crate's tests or `CAR_NO_REAL_ENGINE`),
    /// this PC's Codex engine or app is refused as a program that is not there.
    pub fn start_listed_guarded(&self, spawn: &Spawn, test: bool) -> Result<Child, SpawnError> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Console::{
            STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        };
        use windows::Win32::System::Threading::CREATE_UNICODE_ENVIRONMENT;
        if spawn.argv.is_empty() {
            return Err(SpawnError::Os(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "no program",
            )));
        }
        let on = test || cfg!(test) || crate::realengine::switched();
        if crate::realengine::start_refused(on, &spawn.argv) {
            return Err(SpawnError::Os(std::io::Error::from_raw_os_error(2)));
        }
        // The child's PATH is searched first only where the request gives an environment of its own (std's
        // `env_clear` marks the PATH changed); the name is found whatever its case, the last of it kept.
        let child_paths = spawn.env.as_ref().and_then(|env| {
            env.iter()
                .rev()
                .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
                .map(|(_, value)| value.clone())
        });
        let (application, mut line) =
            program_and_line(&spawn.argv, child_paths.as_deref()).map_err(SpawnError::Os)?;
        let block = match &spawn.env {
            Some(env) => {
                for (name, value) in env {
                    no_nuls(name).map_err(SpawnError::Os)?;
                    no_nuls(value).map_err(SpawnError::Os)?;
                }
                Some(environment_block(env))
            }
            None => None,
        };
        let folder = spawn
            .cwd
            .as_deref()
            .map(working_folder)
            .transpose()
            .map_err(SpawnError::Os)?;
        // The three streams: the child's end of each (kept here until the start, then closed) and ours of a pipe.
        let mut theirs: Vec<Option<OwnedHandle>> = Vec::with_capacity(3);
        let mut ours: [Option<OwnedHandle>; 3] = [None, None, None];
        for (slot, (stream, which)) in [
            (spawn.stdin, STD_INPUT_HANDLE),
            (spawn.stdout, STD_OUTPUT_HANDLE),
            (spawn.stderr, STD_ERROR_HANDLE),
        ]
        .into_iter()
        .enumerate()
        {
            let input = slot == 0;
            let made = match stream {
                Stream::Null => stream_null(input).map(Some),
                Stream::Inherit => stream_inherited(which),
                Stream::Piped => stream_pipe(!input).map(|(mine, child)| {
                    ours[slot] = Some(mine);
                    Some(child)
                }),
            };
            theirs.push(made.map_err(SpawnError::Os)?);
        }
        let streams: [HANDLE; 3] = std::array::from_fn(|slot| {
            theirs[slot]
                .as_ref()
                .map_or(HANDLE(std::ptr::null_mut()), |handle| {
                    HANDLE(handle.as_raw_handle())
                })
        });
        let listed = listed_handles(&streams);
        let flags = spawn.flags();
        LAST_FLAGS.store(flags, Ordering::SeqCst);
        let made = create_listed(Creation {
            application: Some(&application),
            line: &mut line,
            flags: flags | CREATE_UNICODE_ENVIRONMENT.0,
            environment: block.as_deref(),
            folder: folder.as_deref(),
            streams,
            listed: &listed,
        });
        // The child's ends are its own now (or nobody's): closed here, so ours sees the end when the child closes its.
        drop(theirs);
        let started = made.map_err(|error| SpawnError::Os(os_refusal(&error)))?;
        // SAFETY: the two handles CreateProcessW gave, each owned once from here on.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(started.hProcess.0),
                OwnedHandle::from_raw_handle(started.hThread.0),
            )
        };
        let [stdin, stdout, stderr] = ours;
        Ok(Child {
            process,
            _thread: thread,
            pid: started.dwProcessId,
            stdin: stdin.map(std::process::ChildStdin::from),
            stdout: stdout.map(std::process::ChildStdout::from),
            stderr: stderr.map(std::process::ChildStderr::from),
        })
    }
}
