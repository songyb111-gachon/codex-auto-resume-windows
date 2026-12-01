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
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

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

/// Something that starts a request and waits for it: the system, or a test's stand-in.
pub trait Starter {
    /// Start `spawn`, wait up to `timeout` for it and answer its exit code (`subprocess.run(...).returncode`).
    fn run(&self, spawn: &Spawn, timeout: Duration) -> Result<i32, SpawnError>;
}

/// Windows itself.
pub struct SystemStarter;

impl SystemStarter {
    /// Start without waiting: the child is the caller's (a watcher left running, a Codex server).
    pub fn start(&self, spawn: &Spawn) -> Result<Child, SpawnError> {
        self.start_guarded(spawn, false)
    }

    /// [`SystemStarter::start`] with the caller's own `cfg!(test)` given as `test`: where the real-engine guard is on
    /// (`test`, this crate's tests or `CAR_NO_REAL_ENGINE`), this PC's Codex engine or app is refused as a program
    /// that is not there (`realengine`).
    pub fn start_guarded(&self, spawn: &Spawn, test: bool) -> Result<Child, SpawnError> {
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
        // The Rust lane's guard (seat coreport2): nothing is started where `CAR_NO_REAL_LAUNCH` is set; recorded, and
        // answered as a started program (pid 0), as a test's `subprocess.Popen` stand-in answers.
        if crate::realworld::launch_refused(&spawn.argv) {
            return Ok(0);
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
        // The two handles CreateProcessW gave, closed once each (thread, then process); nothing waits on the child.
        drop(crate::win::Handle::new(started.hThread));
        drop(crate::win::Handle::new(started.hProcess));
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
            DUPLICATE_SAME_ACCESS, DuplicateHandle, GENERIC_READ, GENERIC_WRITE, HANDLE,
        };
        use windows::Win32::Security::SECURITY_ATTRIBUTES;
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows::Win32::System::Threading::{
            CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
            EXTENDED_STARTUPINFO_PRESENT, InitializeProcThreadAttributeList,
            LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
            PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
            STARTUPINFOW, UpdateProcThreadAttribute,
        };
        use windows::core::{PCWSTR, PWSTR, w};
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
        let mut streams = [HANDLE::default(); 3];
        // The NUL handle and its three duplicates are owned here: closed when this function returns, on every path
        // (the duplicates first, then NUL, as before), after CreateProcessW has handed the duplicates on.
        let mut owned: Vec<crate::win::Handle> = Vec::with_capacity(4);
        let mut size = 0usize;
        let mut buffer: Vec<usize>;
        // SAFETY: a NUL-terminated name and attributes that live across the call; NUL duplicated into this process;
        // the attribute list's size asked first (the call that asks fails by design, writing only `size`), then made in
        // `buffer` - pointers, aligned as the list must be, at least `size` bytes, alive until the list is deleted
        // once below; the handle array outlives the list (CreateProcessW reads it) and its size is the array's; every
        // buffer CreateProcessW is handed lives across the call and is NUL-terminated (the environment block twice),
        // `line` is writable, `startup` is a STARTUPINFOEXW as EXTENDED_STARTUPINFO_PRESENT says, and `started` is
        // written by the call.
        let made = unsafe {
            let nul = CreateFileW(
                w!("NUL"),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                Some(&plain),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
            .map_err(|error| SpawnError::Os(os_refusal(&error)))?;
            let nul_owned = crate::win::Handle::new(nul);
            let mut duplicated = Ok(());
            for slot in &mut streams {
                duplicated = DuplicateHandle(
                    crate::win::CURRENT_PROCESS,
                    nul,
                    crate::win::CURRENT_PROCESS,
                    slot,
                    0,
                    true,
                    DUPLICATE_SAME_ACCESS,
                );
                if duplicated.is_err() {
                    break;
                }
                owned.extend(crate::win::Handle::new(*slot));
            }
            owned.extend(nul_owned);
            if let Err(error) = duplicated {
                return Err(SpawnError::Os(os_refusal(&error)));
            }
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
            buffer = vec![0usize; size.div_ceil(std::mem::size_of::<usize>()).max(1)];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
            if let Err(error) = InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) {
                return Err(SpawnError::Os(os_refusal(&error)));
            }
            let listed = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(streams.as_ptr().cast()),
                std::mem::size_of_val(&streams),
                None,
                None,
            );
            let made = listed.and_then(|()| {
                let startup = STARTUPINFOEXW {
                    StartupInfo: STARTUPINFOW {
                        cb: std::mem::size_of::<STARTUPINFOEXW>() as u32,
                        dwFlags: STARTF_USESTDHANDLES,
                        hStdInput: streams[0],
                        hStdOutput: streams[1],
                        hStdError: streams[2],
                        ..Default::default()
                    },
                    lpAttributeList: list,
                };
                let mut started = PROCESS_INFORMATION::default();
                LAST_FLAGS.store(flags, Ordering::SeqCst);
                CreateProcessW(
                    PCWSTR::null(),
                    Some(PWSTR(line.as_mut_ptr())),
                    None,
                    None,
                    true,
                    PROCESS_CREATION_FLAGS(flags),
                    block.as_ref().map(|block| block.as_ptr().cast()),
                    folder
                        .as_ref()
                        .map_or(PCWSTR::null(), |folder| PCWSTR(folder.as_ptr())),
                    (&raw const startup).cast(),
                    &mut started,
                )
                .map(|()| started)
            });
            DeleteProcThreadAttributeList(list);
            made
        };
        drop(buffer);
        drop(owned);
        let started = made.map_err(|error| SpawnError::Os(os_refusal(&error)))?;
        // The thread handle CreateProcessW gave, closed once; the process handle is owned from here on.
        drop(crate::win::Handle::new(started.hThread));
        let process = crate::win::Handle::new(started.hProcess)
            .map(std::os::windows::io::OwnedHandle::from)
            .ok_or_else(|| SpawnError::Os(std::io::Error::other("no process handle")))?;
        Ok(Detached {
            process,
            pid: started.dwProcessId,
        })
    }
}

/// Waits for `child` to end, up to `timeout`, on its process handle - no polling, no wake-up before it ends or the
/// time is up (seat R2, RUSTIFY-DESIGN 1.6): whether it ended. The time is rounded up to whole milliseconds; one
/// past what a wait can take waits without end.
pub fn wait_child(child: &Child, timeout: Duration) -> std::io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    let millis = u32::try_from(timeout.as_nanos().div_ceil(1_000_000))
        .ok()
        .filter(|millis| *millis < u32::MAX)
        .unwrap_or(u32::MAX);
    match crate::win::wait(
        windows::Win32::Foundation::HANDLE(child.as_raw_handle()),
        millis,
    ) {
        WAIT_OBJECT_0 => Ok(true),
        WAIT_TIMEOUT => Ok(false),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// `os.environ.pop(name)`: the variable's value, and the variable gone from this process's environment, so no child
/// this process starts from now on - through std's `Command` or either `CreateProcessW` start, which hand on this
/// process's environment where a request gives none, or a request whose environment was read from it - sees it, as
/// none of the reference's did (the launcher's AFTER_STOP mark; seat R2 moved it here from car-watcher, the one place
/// the core removes a variable).
pub fn take_from_environment(name: &str) -> Option<String> {
    let found = std::env::var(name).ok();
    // SAFETY: on Windows the environment is the process's own block, which SetEnvironmentVariableW (std's remove)
    // changes under the system's lock and std's own; the launcher calls this on its thread before any watcher runs.
    unsafe { std::env::remove_var(name) };
    found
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
        if crate::win::wait(self.raw(), 0) == WAIT_OBJECT_0 {
            return self.code().map(Some);
        }
        Ok(None)
    }

    /// `Popen.wait()`: its exit code, once it has ended.
    pub fn wait(&mut self) -> std::io::Result<i32> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        if crate::win::wait(self.raw(), u32::MAX) != WAIT_OBJECT_0 {
            return Err(std::io::Error::last_os_error());
        }
        self.code()
    }

    /// `Popen.kill()`.
    pub fn kill(&mut self) -> std::io::Result<()> {
        crate::win::terminate(self.raw(), 1).map_err(|error| os_refusal(&error))
    }
}

impl std::os::windows::io::AsRawHandle for Detached {
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self.process.as_raw_handle()
    }
}

impl Starter for SystemStarter {
    fn run(&self, spawn: &Spawn, timeout: Duration) -> Result<i32, SpawnError> {
        let mut child = self.start(spawn)?;
        // Seat R2: the child's own handle is waited on until it ends or the time is up - no 10 ms polling - and the
        // answers are the loop's: its code once it ended (a code that cannot be read is -1, as `status.code()`'s
        // None was), an error where the handle cannot be waited on, and past the timeout a kill, a wait for the end
        // and a timeout.
        // A Windows wait may end up to one timer tick early; the loop's timeout came only once `Instant` said the time
        // was up, so whatever is left is waited for again.
        let started = std::time::Instant::now();
        let ended = loop {
            let left = timeout.saturating_sub(started.elapsed());
            if wait_child(&child, left).map_err(SpawnError::Os)? {
                break true;
            }
            if started.elapsed() >= timeout {
                break false;
            }
        };
        if !ended {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SpawnError::Timeout);
        }
        match child.try_wait() {
            Ok(Some(status)) => Ok(status.code().unwrap_or(-1)),
            Ok(None) => Err(SpawnError::Os(std::io::Error::other(
                "the child had not ended",
            ))),
            Err(error) => Err(SpawnError::Os(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_taken_from_the_environment_is_answered_once_and_gone() {
        let name = format!("CAR_PLATFORM_TAKE_TEST_{}", std::process::id());
        // SAFETY: a variable of this test's own name, which no other test reads.
        unsafe { std::env::set_var(&name, "1") };
        assert_eq!(take_from_environment(&name).as_deref(), Some("1"));
        assert!(std::env::var_os(&name).is_none());
        assert_eq!(take_from_environment(&name), None);
    }
}
