//! The bytes .NET Framework's `Console.Error.WriteLine(text)` writes (gui/McpLauncher.cs, v0.6.26), for car-bin's MCP
//! launcher (REVIEW-std N3): the text in `Console.OutputEncoding` - `Encoding.GetEncoding(GetConsoleOutputCP())`, the
//! ANSI code page (`GetACP`) where the process has no console (code page 0 is `Encoding.Default`), UTF-8 without a byte
//! order mark for 65001 - then the line end "\r\n". A character the code page lacks is what `WideCharToMultiByte`'s
//! default (best-fit, else `?`) makes of it, as .NET's code-page encoder does.

use windows::Win32::Globalization::{GetACP, WideCharToMultiByte};
use windows::Win32::System::Console::GetConsoleOutputCP;

/// The code page `Console.Error` writes in now.
pub fn output_code_page() -> u32 {
    // SAFETY: no arguments; each answers a number.
    let console = unsafe { GetConsoleOutputCP() };
    if console != 0 {
        console
    } else {
        // SAFETY: as above.
        unsafe { GetACP() }
    }
}

/// `text` encoded in code page `page` (65001 is UTF-8).
pub fn encode(text: &str, page: u32) -> Vec<u8> {
    if page == 65001 || text.is_empty() {
        return text.as_bytes().to_vec();
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the size question: `wide` is read, nothing is written.
    let size = unsafe { WideCharToMultiByte(page, 0, &wide, None, None, None) };
    if size <= 0 {
        return text.as_bytes().to_vec();
    }
    let mut out = vec![0u8; size as usize];
    // SAFETY: `out` holds the `size` bytes the first call asked for.
    let written = unsafe { WideCharToMultiByte(page, 0, &wide, Some(&mut out), None, None) };
    if written <= 0 {
        return text.as_bytes().to_vec();
    }
    out.truncate(written as usize);
    out
}

/// `Console.Error.WriteLine(text)`'s bytes in this process now.
pub fn error_line(text: &str) -> Vec<u8> {
    let mut line = encode(text, output_code_page());
    line.extend_from_slice(b"\r\n");
    line
}

/// The state folder whose watcher an interrupt of this console stops ([`interrupts_stop`]).
static INTERRUPTED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

extern "system" fn interrupted(_kind: u32) -> windows::core::BOOL {
    if let Some(state_dir) = INTERRUPTED.get()
        && let Ok(event) = crate::sync::StopEvent::new(state_dir)
    {
        let _ = event.signal();
    }
    // Handled: this process goes on, and ends once the watcher it waits for has ended.
    true.into()
}

/// Ctrl+C, Ctrl+Break or this console closing, while this process waits for the watcher of `state_dir` running in
/// another (car-watcher cliengine's `run` handed to the host, seat guardfix): that watcher's stop event is signalled -
/// it ends as on `stop`, as v0.6.26's console `run` ended on KeyboardInterrupt - and this process goes on until it has
/// ended. Once per process; false where the handler could not be set.
pub fn interrupts_stop(state_dir: &str) -> bool {
    if INTERRUPTED.set(state_dir.to_owned()).is_err() {
        return false;
    }
    // SAFETY: a handler of the signature Windows asks for, which lives as long as the process.
    unsafe {
        windows::Win32::System::Console::SetConsoleCtrlHandler(Some(interrupted), true).is_ok()
    }
}
