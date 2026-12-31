//! `car_install`: the installation, called on the thread that calls. One export, one request, one code.
//!
//! The request is UTF-8, a line each: the script's own full path, then its switches. Every line of the run goes to
//! `said` as UTF-16 with its stream (0 output, 1 errors) before the call goes on, so the script prints it where its
//! caller reads; without `said` the lines go to this process's own streams. Nothing here outlives the call: no thread
//! waits, and the library may be let go of once the code is there.

use std::path::PathBuf;

use car_bin::deploy::{Call, Installer, Line, Stream, contained, print};

pub type Said = extern "C" fn(stream: i32, text: *const u16);

fn words(request: &[u8]) -> Option<(PathBuf, Vec<String>)> {
    let text = std::str::from_utf8(request).ok()?;
    let mut lines = text.lines().map(|line| line.trim_end_matches('\r'));
    let script = PathBuf::from(lines.next().filter(|s| !s.is_empty())?);
    script
        .is_absolute()
        .then(|| (script, lines.map(str::to_owned).collect()))
}

/// The call itself, under `installer`.
pub fn answer(installer: &Installer, request: &[u8], said: Option<Said>) -> i32 {
    let Some((script, switches)) = words(request) else {
        return car_bin::USAGE;
    };
    let call = Call::here(script, switches);
    contained(installer, &call, &mut |line: &Line| match said {
        None => print(line),
        Some(said) => {
            let wide: Vec<u16> = line.text.encode_utf16().chain([0]).collect();
            said(i32::from(line.stream == Stream::Error), wide.as_ptr());
        }
    })
}

/// The bytes of a request a caller names by its place and length; none for a place that is none.
///
/// # Safety
/// `pointer` names `length` bytes that stay as they are for the whole call, or is null.
pub unsafe fn bytes<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if pointer.is_null() {
        return &[];
    }
    // SAFETY: the caller's promise above.
    unsafe { std::slice::from_raw_parts(pointer, length) }
}

/// # Safety
/// As [`bytes`]; `said`, where it is given, can be called on this thread until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn car_install(request: *const u8, length: usize, said: Option<Said>) -> i32 {
    std::panic::catch_unwind(|| {
        // SAFETY: the caller's promise above.
        let request = unsafe { bytes(request, length) };
        answer(&Installer::default(), request, said)
    })
    .unwrap_or(car_bin::FAILED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_names_a_whole_path_first() {
        let read = |text: &str| words(text.as_bytes());
        assert_eq!(
            read("C:\\a b\\install\\install.ps1\r\n-Silent\n-PluginName\nother name\n"),
            Some((
                PathBuf::from(r"C:\a b\install\install.ps1"),
                ["-Silent", "-PluginName", "other name"]
                    .map(String::from)
                    .to_vec()
            ))
        );
        for text in ["", "\n-Silent", "install.ps1\n-Silent"] {
            assert_eq!(read(text), None, "{text:?}");
        }
        // SAFETY: a null place is allowed for.
        assert!(unsafe { bytes(std::ptr::null(), 9) }.is_empty());
    }
}
