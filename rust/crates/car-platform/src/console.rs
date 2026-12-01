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
    unsafe {
        let console = GetConsoleOutputCP();
        if console != 0 { console } else { GetACP() }
    }
}

/// `text` encoded in code page `page` (65001 is UTF-8).
pub fn encode(text: &str, page: u32) -> Vec<u8> {
    if page == 65001 || text.is_empty() {
        return text.as_bytes().to_vec();
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut out: Vec<u8>;
    // SAFETY: the size question reads `wide` and writes nothing; `out` then holds the `size` bytes it asked for.
    let written = unsafe {
        let size = WideCharToMultiByte(page, 0, &wide, None, None, None);
        if size <= 0 {
            return text.as_bytes().to_vec();
        }
        out = vec![0u8; size as usize];
        WideCharToMultiByte(page, 0, &wide, Some(&mut out), None, None)
    };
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
