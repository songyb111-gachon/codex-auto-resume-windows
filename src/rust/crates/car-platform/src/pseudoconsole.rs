//! Private terminal. Only a suspended listed start can acquire the console.
//! Drop the job and both ends before closing the host, including on overflow.
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{COORD, CreatePseudoConsole, HPCON};
use windows::Win32::System::Pipes::PeekNamedPipe;
use windows::core::Owned;

use crate::job;
use crate::spawn::{Child, Spawn, SpawnError, pipe};

pub const WIDTH: usize = 170;
pub const HEIGHT: usize = 400;

#[derive(Debug)]
pub(crate) struct Host(Owned<HPCON>);
impl Host {
    pub(crate) fn handle(&self) -> HPCON {
        *self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Details,
    Down,
    End,
}

pub struct Console {
    tree: Option<job::Tree>,
    child: Child,
    input: File,
    output: File,
    _host: Arc<Host>,
    remaining: usize,
    keys: usize,
}

impl Console {
    pub fn start(
        spawn: Spawn,
        start: impl FnOnce(&Spawn) -> Result<Child, SpawnError>,
    ) -> Result<Self, SpawnError> {
        Self::launch(spawn, start, job::own_tree)
    }

    fn launch(
        spawn: Spawn,
        start: impl FnOnce(&Spawn) -> Result<Child, SpawnError>,
        adopt: impl FnOnce(&mut Child) -> io::Result<job::Tree>,
    ) -> Result<Self, SpawnError> {
        let (reader, input) = pipe(4096).map_err(SpawnError::Os)?;
        let (output, writer) = pipe(65536).map_err(SpawnError::Os)?;
        let size = COORD {
            X: WIDTH as i16,
            Y: HEIGHT as i16,
        };
        // SAFETY: both synchronous, non-inheritable handles live through creation.
        // Only the returned owner closes the console.
        let host = unsafe {
            Owned::new(
                CreatePseudoConsole(
                    size,
                    HANDLE(reader.as_raw_handle()),
                    HANDLE(writer.as_raw_handle()),
                    0,
                )
                .map_err(|_| SpawnError::Os(io::Error::last_os_error()))?,
            )
        };
        drop((reader, writer));
        let host = Arc::new(Host(host));
        let mut request = spawn.with_flags(job::CREATE_SUSPENDED);
        request.console = Some(Arc::clone(&host));
        let mut child = start(&request)?;
        let tree = adopt(&mut child).map_err(|error| {
            let _ = child.kill();
            let _ = child.wait_timeout(Duration::from_secs(2));
            SpawnError::Os(error)
        })?;
        Ok(Self {
            tree: Some(tree),
            child,
            input: input.into(),
            output: output.into(),
            _host: host,
            remaining: 8 * 1024 * 1024,
            keys: 1536,
        })
    }

    /// A sole reader can read the reported prefix without blocking.
    pub fn poll(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut ready = 0;
        // SAFETY: the pipe is owned and the only output points to a live count.
        unsafe {
            PeekNamedPipe(
                HANDLE(self.output.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut ready),
                None,
            )
        }
        .map_err(io::Error::other)?;
        if ready as usize > self.remaining {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let length = buffer.len().min(ready as usize);
        if length == 0 {
            return Ok(0);
        }
        let read = self.output.read(&mut buffer[..length])?;
        self.remaining -= read;
        Ok(read)
    }

    pub fn status(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    /// Even an unresponsive child can never fill the input pipe.
    pub fn press(&mut self, key: Key) -> io::Result<()> {
        self.keys = self
            .keys
            .checked_sub(1)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let byte = match key {
            Key::Details => 5,
            Key::Down => 14,
            Key::End => 3,
        };
        self.input.write_all(&[byte])
    }

    /// The search field takes one canonical id. No other text has a way into the terminal.
    pub fn search(&mut self, id: &str) -> io::Result<()> {
        if id.len() != 36
            || !id
                .bytes()
                .all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.keys = self
            .keys
            .checked_sub(id.len())
            .ok_or(io::ErrorKind::InvalidInput)?;
        self.input.write_all(id.as_bytes())
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        drop(self.tree.take());
        let _ = self.child.wait_timeout(Duration::from_secs(2));
    }
}

/// Raw mode for the isolated test executable. No input echo or line editing.
pub fn raw_terminal() -> windows::core::Result<()> {
    use windows::Win32::System::Console::*;
    // SAFETY: the executable changes only its own attached console.
    unsafe {
        SetConsoleMode(GetStdHandle(STD_INPUT_HANDLE)?, CONSOLE_MODE(0))?;
        SetConsoleMode(
            GetStdHandle(STD_OUTPUT_HANDLE)?,
            ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spawn::{CREATE_NO_WINDOW, SystemStarter};

    fn command() -> Spawn {
        let root = std::env::var("SystemRoot").unwrap();
        Spawn::new([
            format!(r"{root}\System32\cmd.exe"),
            "/d".into(),
            "/c".into(),
            "exit 7".into(),
        ])
    }

    fn assert_hidden(pids: &[u32]) {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn check(window: HWND, data: LPARAM) -> BOOL {
            // SAFETY: EnumWindows calls synchronously with the borrowed slice below.
            unsafe {
                let pids = &*(data.0 as *const &[u32]);
                let mut owner = 0;
                GetWindowThreadProcessId(window, Some(&mut owner));
                BOOL::from(!pids.contains(&owner) || !IsWindowVisible(window).as_bool())
            }
        }

        // SAFETY: the slice reference remains alive until enumeration returns.
        unsafe { EnumWindows(Some(check), LPARAM((&raw const pids) as isize)) }
            .expect("visible window in the terminal tree or enumeration failed");
    }

    #[test]
    fn no_visible_window_in_the_terminal_tree_and_drop_ends_both_shells() {
        let root = std::env::var("SystemRoot").unwrap();
        let shell = format!(r"{root}\System32\cmd.exe");
        let before = crate::kernel::toolhelp();
        let mut tree = Vec::new();
        let mut console = Console::start(
            Spawn::new([shell.as_str(), "/d", "/q", "/c", &shell, "/d", "/q"]),
            |s| {
                // The headless host is started by CreatePseudoConsole, outside the child's job.
                for (pid, parent, name) in crate::kernel::toolhelp() {
                    if parent == std::process::id()
                        && name.eq_ignore_ascii_case("conhost.exe")
                        && !before.iter().any(|row| row.0 == pid)
                    {
                        tree.push(pid);
                    }
                }
                assert!(!tree.is_empty(), "no new console host");
                assert_hidden(&tree);
                SystemStarter.start_listed(s)
            },
        )
        .unwrap();
        let pid = console.child.id();
        tree.push(pid);
        let mut nested = None;
        let mut samples = 0;
        for _ in 0..100 {
            assert!(console.status().unwrap().is_none());
            let table = crate::kernel::toolhelp();
            // Keep every descendant even if its parent exits between samples.
            let mut index = 0;
            while index < tree.len() {
                for (child, parent, name) in &table {
                    if *parent == tree[index] && !tree.contains(child) {
                        tree.push(*child);
                    }
                    if *parent == pid && name.eq_ignore_ascii_case("cmd.exe") {
                        nested = Some(*child);
                    }
                }
                index += 1;
            }
            assert_hidden(&tree);
            if nested.is_some_and(|child| table.iter().any(|row| row.0 == child)) {
                samples += 1;
                if samples == 10 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        assert_eq!(samples, 10, "nested shell did not stay alive");
        drop(console);
        assert_hidden(&tree);
        let nested = nested.unwrap();
        assert!(
            !crate::kernel::toolhelp()
                .iter()
                .any(|row| row.0 == pid || row.0 == nested)
        );
    }

    #[test]
    fn job_refusal_leaves_no_running_child() {
        let mut observed = false;
        let result = Console::launch(
            command(),
            |s| SystemStarter.start_listed(s),
            |child| {
                assert!(child.wait_timeout(Duration::from_millis(150))?.is_none());
                observed = true;
                Err(io::Error::other("job refused"))
            },
        );
        assert!(result.is_err() && observed);
    }

    #[test]
    fn output_arrives_only_on_the_private_pipe() {
        let root = std::env::var("SystemRoot").unwrap();
        let mut console = Console::start(
            Spawn::new([
                format!(r"{root}\System32\cmd.exe"),
                "/d".into(),
                "/q".into(),
                "/k".into(),
                "echo receipt".into(),
            ]),
            |s| SystemStarter.start_listed(s),
        )
        .unwrap();
        for other in [
            "",
            "exit",
            "11111111-2222-8333-A444-555555555555",
            "11111111-2222-8333-a444-55555555555\r",
        ] {
            assert!(console.search(other).is_err());
        }
        let mut bytes = Vec::new();
        for _ in 0..100 {
            let mut buffer = [0; 4096];
            let n = console.poll(&mut buffer).unwrap();
            bytes.extend_from_slice(&buffer[..n]);
            if bytes.windows(7).any(|s| s == b"receipt") {
                return;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        panic!(
            "no private receipt in {} bytes, status {:?}",
            bytes.len(),
            console.status()
        );
    }

    #[test]
    fn private_child_runs_only_after_adoption() {
        let mut console = Console::start(command(), |s| {
            assert_eq!(s.flags(), CREATE_NO_WINDOW | job::CREATE_SUSPENDED);
            SystemStarter.start_listed(s)
        })
        .unwrap();
        assert_eq!(
            console
                .child
                .wait_timeout(Duration::from_secs(5))
                .unwrap()
                .and_then(|s| s.code()),
            Some(7)
        );
    }
}
