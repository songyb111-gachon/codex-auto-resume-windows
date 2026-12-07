//! A path's 8.3 spelling (`GetShortPathNameW`), for the tests that hold a resolution to v0.6.26's (seat ci83).
//!
//! A GitHub runner's TEMP is `C:\Users\RUNNER~1\AppData\Local\Temp` (the profile `runneradmin` in its 8.3 name), and so is
//! the TEMP of a person whose user name is long or has a space. v0.6.26 resolves the places it names
//! (`Path.resolve()`: the long names), so a test that makes a place gives the product its short spelling and expects the
//! long one back. The product itself never asks for a short name: only the tests do, through this.

use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::GetShortPathNameW;
use windows::core::PCWSTR;

/// The 8.3 spelling of the existing `path`, or None where Windows gives none (a volume that keeps no 8.3 names, such
/// as a ReFS or a Dev Drive, or one where they were turned off) or the short spelling is the path as written.
pub fn short_path(path: &Path) -> Option<PathBuf> {
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return None;
    }
    name.push(0);
    let mut buffer = vec![0u16; 1024];
    loop {
        // SAFETY: `name` is NUL-terminated and outlives the call; the buffer is ours and as long as we say.
        let needed =
            unsafe { GetShortPathNameW(PCWSTR(name.as_ptr()), Some(&mut buffer)) } as usize;
        if needed == 0 {
            return None;
        }
        if needed < buffer.len() {
            buffer.truncate(needed);
            let short = PathBuf::from(std::ffi::OsString::from_wide(&buffer));
            return (short.as_os_str() != path.as_os_str()).then_some(short);
        }
        buffer.resize(needed + 1, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_has_a_short_one_where_the_volume_keeps_them() {
        let folder = std::env::temp_dir().join(format!(
            "car-ci83 a folder with a long name {}",
            std::process::id()
        ));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let short = short_path(&folder);
        if let Some(short) = &short {
            assert_ne!(short, &folder);
            assert!(
                short.is_dir(),
                "the short spelling names the same folder: {short:?}"
            );
            let last = short.file_name().unwrap().to_string_lossy().into_owned();
            assert!(last.contains('~') && !last.contains(' '), "{last}");
        }
        assert_eq!(short_path(&folder.join("not there")), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
