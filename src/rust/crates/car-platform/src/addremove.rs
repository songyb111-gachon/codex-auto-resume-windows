//! The entry in Windows' list of installed programs ("Add or remove programs"), and nothing else (`addremove.py`).
//!
//! One key per edition under the current user's Uninstall key, by a fixed name (`CodexAutoResume`, and another
//! edition's with its word added), only one of them at a time. What is removed is what can be proved ours: a key is
//! this installation's only when its `InstallLocation` is this home and its uninstall command runs this home's
//! kept uninstaller. Every registry call is `startup`'s, through a [`Registry`].

use std::path::{Path, PathBuf};

use crate::cmdline::{parse_command, quote_all};
use car_machine::json::{Str, Value as Json};
use car_machine::pytext::{float_repr, is_space};
use car_machine::pyval::Py;

use crate::pwsh;
use crate::registry::{Registry, Value};
use crate::startup::{self, StartupError};

pub const UNINSTALL_ROOT: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
pub const BASE_NAME: &str = "CodexAutoResume";
pub const PUBLISHER: &str = "songyb111-gachon";
pub const DEFAULT_DISPLAY_NAME: &str = "Codex Auto Resume";
pub const FIRST_VERSION: &str = "0.6.16";
pub const KEEP_ENTRY_ENV: &str = "CODEX_AUTO_RESUME_KEEP_ENTRY";
pub const KEPT_FOLDER: &str = "uninstall";
pub const KEPT_SCRIPT: &str = "install.ps1";
pub const WINDOW: &str = "CodexAutoResumeSettings.exe";
pub const WINDOW_SWITCH: &str = "--uninstall";
pub const ICON: &str = "codex-auto-resume.ico";
pub const VALUE_NAMES: [&str; 9] = [
    "DisplayName",
    "DisplayVersion",
    "Publisher",
    "InstallLocation",
    "UninstallString",
    "QuietUninstallString",
    "NoModify",
    "NoRepair",
    "DisplayIcon",
];

/// The standard edition's key is `CodexAutoResume`; another edition adds its word, capitalised.
pub fn key_name(edition: &str) -> String {
    if edition == "standard" {
        return BASE_NAME.to_string();
    }
    let mut letters = edition.chars();
    let word: String = match letters.next() {
        Some(first) => first
            .to_uppercase()
            .chain(letters.flat_map(|c| c.to_lowercase()))
            .collect(),
        None => String::new(),
    };
    format!("{BASE_NAME}{word}")
}

pub fn key_path(edition: &str) -> String {
    format!("{UNINSTALL_ROOT}\\{}", key_name(edition))
}

pub fn kept_script(home: &Path) -> PathBuf {
    home.join(KEPT_FOLDER).join(KEPT_SCRIPT)
}

/// An ordinary folder or file: not a symbolic link, not a junction or any other reparse point.
fn plain(path: &Path, directory: bool) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Ok(info) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if info.file_type().is_symlink() || info.file_attributes() & 0x400 != 0 {
        return false;
    }
    if directory {
        info.is_dir()
    } else {
        info.is_file()
    }
}

/// The kept uninstaller is there, and so is the folder it is in, as plain files and not links.
pub fn kept_uninstaller_present(home: &Path) -> bool {
    plain(&home.join(KEPT_FOLDER), true) && plain(&kept_script(home), false)
}

/// Delete the kept uninstaller, and its folder once empty. Only plain ones; true when the script is gone.
pub fn remove_kept(home: &Path) -> bool {
    if !kept_uninstaller_present(home) {
        return false;
    }
    let _ = unlink(&kept_script(home)).and_then(|()| std::fs::remove_dir(home.join(KEPT_FOLDER)));
    !kept_script(home).exists()
}

/// `Path.unlink()`: DeleteFileW, which refuses a read-only file - so a read-only kept uninstaller stays, and the
/// answer is false, as the tag's (seat covinst; std's `remove_file` clears the attribute and deletes it).
fn unlink(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.permissions().readonly()) {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    std::fs::remove_file(path)
}

pub fn powershell() -> PathBuf {
    let root = std::env::var("SystemRoot")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::env::var("windir")
                .ok()
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| "C:\\Windows".to_string());
    powershell_under(&root)
}

/// `Path(root) / "System32" / ...`: the system folder as pathlib tidies it (`C:/Windows` is `C:\Windows`, repeated and
/// trailing separators one or none), as the tag's `powershell()` builds it.
fn powershell_under(root: &str) -> PathBuf {
    pwsh::under(crate::paths::pathlib_text(root))
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The kept uninstaller, as a command (see the reference's docstring: shown in the installer window by the
/// Dashboard program where it is there and not `silent`; by PowerShell otherwise, with `-Silent` when quiet).
pub fn uninstall_command(home: &Path, silent: bool) -> String {
    let window = home.join(WINDOW);
    if !silent && window.is_file() {
        return quote_all(&[
            text(&window),
            WINDOW_SWITCH.to_string(),
            text(&kept_script(home)),
        ]);
    }
    let switches = pwsh::Switches {
        no_logo: true,
        non_interactive: false,
    };
    let arguments: &[&str] = if silent {
        &["-Uninstall", "-Silent"]
    } else {
        &["-Uninstall"]
    };
    let script = text(&kept_script(home));
    quote_all(&pwsh::argv(
        &text(&powershell()),
        switches,
        pwsh::Run::File(&script, arguments),
    ))
}

/// The name the installed manifest gives this edition (another edition's carries its word):
/// `str(json.loads(read_text("utf-8-sig"))["interface"]["displayName"]).strip()`, or the default name where the file
/// cannot be read or decoded or holds no such key (OSError, ValueError, KeyError, TypeError) or the name is empty. A
/// Python `str` (a lone surrogate is kept). `Err("RecursionError")` where the document is nested past what
/// `json.loads` reads: that class is not one the reference catches, so it leaves the call (portfixc, AUDIT-v0628 88).
pub fn display_name(manifest_path: &Path) -> Py<Str> {
    use car_machine::compat::{LoadsError, loads};
    let read = || -> Py<Option<Str>> {
        let Ok(bytes) = car_machine::pyfile::read(manifest_path) else {
            return Ok(None);
        };
        let Ok(body) = String::from_utf8(bytes) else {
            return Ok(None);
        };
        let body = body.strip_prefix('\u{feff}').unwrap_or(&body);
        // read_text's universal newlines: a line end is "\n" whatever it was.
        let body = body.replace("\r\n", "\n").replace('\r', "\n");
        let manifest = match loads(&body) {
            Ok(manifest) => manifest,
            Err(LoadsError::Recursion) => return Err("RecursionError"),
            Err(_) => return Ok(None),
        };
        let Json::Object(top) = manifest else {
            return Ok(None);
        };
        let Some(Json::Object(interface)) = top.get("interface") else {
            return Ok(None);
        };
        let Some(name) = interface.get("displayName") else {
            return Ok(None);
        };
        Ok(Some(py_strip(&py_text(name))))
    };
    Ok(match read()? {
        Some(name) if !name.is_empty() => name,
        _ => Str::new(DEFAULT_DISPLAY_NAME),
    })
}

/// `str(value)` of a JSON value: a text as it is, every other value as Python writes it.
fn py_text(value: &Json) -> Str {
    match value {
        Json::Str(text) => text.clone(),
        other => {
            let mut points = Vec::new();
            py_repr(other, &mut points);
            Str::from_code_points(points).expect("repr writes code points")
        }
    }
}

fn push_text(points: &mut Vec<u32>, text: &str) {
    points.extend(text.chars().map(u32::from));
}

/// `repr(value)` as code points: `None`, `True`, an int, a float's shortest repr, a text quoted as `repr` quotes it,
/// `[a, b]` and `{'k': v}` in their order.
fn py_repr(value: &Json, points: &mut Vec<u32>) {
    match value {
        Json::Null => push_text(points, "None"),
        Json::Bool(true) => push_text(points, "True"),
        Json::Bool(false) => push_text(points, "False"),
        Json::Int(int) => push_text(points, &int.to_string()),
        Json::Float(x) => push_text(points, &float_repr(*x)),
        Json::Str(text) => str_repr(text, points),
        Json::Array(items) => {
            points.push(u32::from('['));
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    push_text(points, ", ");
                }
                py_repr(item, points);
            }
            points.push(u32::from(']'));
        }
        Json::Object(map) => {
            points.push(u32::from('{'));
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    push_text(points, ", ");
                }
                str_repr(key, points);
                push_text(points, ": ");
                py_repr(item, points);
            }
            points.push(u32::from('}'));
        }
    }
}

/// `repr(text)`: single quotes unless the text holds one and no double quote; the quote, the backslash, `\t`, `\n`
/// and `\r` escaped; any other code point `str.isprintable` is false of as `\xhh`, `\uhhhh` or `\Uhhhhhhhh`.
fn str_repr(text: &Str, points: &mut Vec<u32>) {
    let all: Vec<u32> = text.code_points().collect();
    let single = u32::from('\'');
    let double = u32::from('"');
    let quote = if all.contains(&single) && !all.contains(&double) {
        double
    } else {
        single
    };
    points.push(quote);
    for &point in &all {
        match point {
            _ if point == quote || point == u32::from('\\') => {
                points.push(u32::from('\\'));
                points.push(point);
            }
            0x09 => push_text(points, "\\t"),
            0x0A => push_text(points, "\\n"),
            0x0D => push_text(points, "\\r"),
            _ if is_printable(point) => points.push(point),
            _ if point < 0x100 => push_text(points, &format!("\\x{point:02x}")),
            _ if point < 0x10000 => push_text(points, &format!("\\u{point:04x}")),
            _ => push_text(points, &format!("\\U{point:08x}")),
        }
    }
    points.push(quote);
}

/// `str.isprintable()` of one code point (the reference interpreter's table, `printable_gen.rs`).
pub fn is_printable(point: u32) -> bool {
    use crate::printable_gen::PRINTABLE;
    PRINTABLE
        .binary_search_by(|&(low, high)| {
            if high < point {
                std::cmp::Ordering::Less
            } else if low > point {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `str.strip()`: Python's whitespace off both ends (U+001C to U+001F among it), surrogates kept.
fn py_strip(text: &Str) -> Str {
    let all: Vec<u32> = text.code_points().collect();
    let space = |point: &u32| char::from_u32(*point).is_some_and(is_space);
    let start = all
        .iter()
        .position(|point| !space(point))
        .unwrap_or(all.len());
    let end = all
        .iter()
        .rposition(|point| !space(point))
        .map_or(start, |at| at + 1);
    Str::from_code_points(all[start..end.max(start)].iter().copied()).expect("code points of a str")
}

/// The installed program's icon, for Settings > Apps: the icon file the installer puts in the home, else the
/// Dashboard program's own (`,0`); None where neither is there.
pub fn display_icon(home: &Path) -> Option<String> {
    for (name, suffix) in [(ICON, ""), (WINDOW, ",0")] {
        if plain(&home.join(name), false) {
            return Some(format!("{}{suffix}", text(&home.join(name))));
        }
    }
    None
}

/// The command alone already names this home's kept script. Write it first
/// and complete the ownership pair before publishing any display values.
pub fn entry_values(home: &Path, name: &str, version: &str) -> Vec<(String, Value)> {
    let mut values = vec![
        (
            "UninstallString".to_string(),
            Value::Str(uninstall_command(home, false)),
        ),
        ("InstallLocation".to_string(), Value::Str(text(home))),
        ("DisplayName".to_string(), Value::Str(name.to_string())),
        (
            "DisplayVersion".to_string(),
            Value::Str(version.to_string()),
        ),
        ("Publisher".to_string(), Value::Str(PUBLISHER.to_string())),
        (
            "QuietUninstallString".to_string(),
            Value::Str(uninstall_command(home, true)),
        ),
        ("NoModify".to_string(), Value::Int(1)),
        ("NoRepair".to_string(), Value::Int(1)),
    ];
    if let Some(icon) = display_icon(home) {
        values.push(("DisplayIcon".to_string(), Value::Str(icon)));
    }
    values
}

/// The values of the key of this edition's name, or None when there is none.
pub fn read(
    registry: &dyn Registry,
    edition: &str,
) -> Result<Option<Vec<(String, Value)>>, StartupError> {
    startup::read_key(registry, &key_path(edition), &VALUE_NAMES)
}

fn get<'a>(values: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    values
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn same_values(left: &[(String, Value)], right: &[(String, Value)]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .all(|(name, value)| get(right, name) == Some(value))
}

/// True when this key describes the installation rooted at `home`: it is installed there, and what it runs to
/// uninstall is this home's kept uninstaller.
pub fn owned(values: Option<&[(String, Value)]>, home: &Path) -> bool {
    let Some(values) = values.filter(|values| !values.is_empty()) else {
        return false;
    };
    let (Some(Value::Str(location)), Some(Value::Str(command))) = (
        get(values, "InstallLocation"),
        get(values, "UninstallString"),
    ) else {
        return false;
    };
    if !startup::same_path(location, &text(home)) {
        return false;
    }
    let argv = parse_command(command);
    let script = text(&kept_script(home));
    argv.iter()
        .skip(1)
        .any(|argument| startup::same_path(argument, &script))
}

/// Write this edition's key for the installation at `home`, and take the other edition's away when it is this
/// installation's. Nothing is written unless the kept uninstaller is there, and nothing over a key that is not
/// this installation's. `editions` is every edition there is, the one registered among them (the editions are the
/// caller's to name: this crate belongs to every edition and names none). Returns what was done.
pub fn register(
    registry: &dyn Registry,
    home: &Path,
    edition: &str,
    editions: &[&str],
    version: &str,
    name: Option<&str>,
) -> Result<Vec<String>, StartupError> {
    let mut done = Vec::new();
    if !editions.contains(&edition)
        || !kept_uninstaller_present(home)
        || version.is_empty()
        || version == "unknown"
    {
        return Ok(done);
    }
    let existing = read(registry, edition)?;
    let values = entry_values(
        home,
        name.filter(|n| !n.is_empty())
            .unwrap_or(DEFAULT_DISPLAY_NAME),
        version,
    );
    // Only the exact first write can be resumed without both values. This
    // exception never authorises removal, or repair of a display name alone.
    if let Some(old) = existing.as_deref()
        && !owned(Some(old), home)
        && old != &values[..1]
    {
        return Ok(done);
    }
    if existing
        .as_deref()
        .is_none_or(|existing| !same_values(existing, &values))
    {
        startup::write_key(registry, &key_path(edition), &values)?;
        done.push(format!("wrote {}", key_name(edition)));
    }
    for &other in editions {
        if other != edition && remove_edition(registry, other, home)? {
            done.push(format!("removed {}", key_name(other)));
        }
    }
    Ok(done)
}

/// Delete this edition's key if it is this installation's. True when it was deleted.
pub fn remove_edition(
    registry: &dyn Registry,
    edition: &str,
    home: &Path,
) -> Result<bool, StartupError> {
    let values = read(registry, edition)?;
    if !owned(values.as_deref(), home) {
        return Ok(false);
    }
    startup::delete_key(registry, &key_path(edition))
}

/// Delete whichever of `editions`' keys is this installation's. The names of the keys removed.
pub fn unregister(
    registry: &dyn Registry,
    home: &Path,
    editions: &[&str],
) -> Result<Vec<String>, StartupError> {
    let mut removed = Vec::new();
    for &edition in editions {
        if remove_edition(registry, edition, home)? {
            removed.push(key_name(edition));
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seat covinst (diffs_covinst KeptUninstallerDiff, the read-only home): the tag's unlink fails on a read-only
    /// script, so the script and its folder stay and the answer is false; a writable one beside another file goes,
    /// its folder staying.
    #[test]
    #[allow(clippy::permissions_set_readonly_false)] // Windows: clears FILE_ATTRIBUTE_READONLY, nothing more
    fn a_read_only_kept_uninstaller_stays() {
        let scratch =
            std::env::temp_dir().join(format!("car-platform-remove-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let folder = scratch.join(KEPT_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        let script = folder.join(KEPT_SCRIPT);
        std::fs::write(&script, b"# kept\r\n").unwrap();
        let mut read_only = std::fs::metadata(&script).unwrap().permissions();
        read_only.set_readonly(true);
        std::fs::set_permissions(&script, read_only.clone()).unwrap();
        assert!(kept_uninstaller_present(&scratch));
        assert!(!remove_kept(&scratch), "a read-only script is not removed");
        assert!(script.is_file() && folder.is_dir());
        read_only.set_readonly(false);
        std::fs::set_permissions(&script, read_only).unwrap();
        std::fs::write(folder.join("notes.txt"), b"left").unwrap();
        assert!(remove_kept(&scratch), "a writable one is");
        assert!(!script.exists() && folder.join("notes.txt").is_file());
        let _ = std::fs::remove_dir_all(&scratch);
    }

    /// Seat covinst (diffs_covinst KeptUninstallerDiff, SystemRoot=C:/Windows): pathlib makes the root's slashes
    /// backslashes and tidies its separators; a PathBuf join kept them as given.
    #[test]
    fn powershell_is_under_the_system_folder_as_pathlib_tidies_it() {
        let want = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        for root in [
            r"C:\Windows",
            "C:/Windows",
            r"C:\Windows\",
            "C:/Windows/",
            r"C:\\Windows",
            "C:/./Windows",
        ] {
            assert_eq!(powershell_under(root).to_string_lossy(), want, "{root}");
        }
        assert_eq!(
            powershell_under("D:/Odd Root").to_string_lossy(),
            r"D:\Odd Root\System32\WindowsPowerShell\v1.0\powershell.exe"
        );
        assert_eq!(
            powershell_under("Windows").to_string_lossy(),
            r"Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        );
    }

    /// portfixc (AUDIT-v0628 88): a manifest nested past what `json.loads` reads raises RecursionError out of
    /// `display_name` (the reference catches OSError, ValueError, KeyError and TypeError); one below the limit is read.
    #[test]
    fn a_manifest_past_the_reader_s_depth_leaves_display_name() {
        car_machine::stack::run_deep(|| {
            let scratch = std::env::temp_dir().join("car-platform-display-name-test");
            let _ = std::fs::remove_dir_all(&scratch);
            std::fs::create_dir_all(&scratch).unwrap();
            let manifest = scratch.join("plugin.json");
            let write = |nested: &str| {
                std::fs::write(
                    &manifest,
                    format!(
                        "{{\"interface\": {{\"displayName\": \" Example \"}}, \"x\": {nested}}}"
                    ),
                )
                .unwrap();
            };
            for levels in [20_000_usize, 40_000] {
                write(&format!("{}{}", "[".repeat(levels), "]".repeat(levels)));
                assert_eq!(
                    display_name(&manifest).map(|name| name.as_str().unwrap_or("?").to_owned()),
                    Err("RecursionError"),
                    "{levels} lists"
                );
                write(&format!(
                    "{}1{}",
                    "{\"a\": ".repeat(levels),
                    "}".repeat(levels)
                ));
                assert_eq!(
                    display_name(&manifest).map(|name| name.as_str().unwrap_or("?").to_owned()),
                    Err("RecursionError"),
                    "{levels} objects"
                );
            }
            write(&format!("{}{}", "[".repeat(5_000), "]".repeat(5_000)));
            assert_eq!(
                display_name(&manifest).map(|name| name.as_str().unwrap_or("?").to_owned()),
                Ok("Example".to_owned())
            );
            std::fs::write(&manifest, "not json").unwrap();
            assert_eq!(
                display_name(&manifest).map(|name| name.as_str().unwrap_or("?").to_owned()),
                Ok(DEFAULT_DISPLAY_NAME.to_owned())
            );
            let _ = std::fs::remove_dir_all(&scratch);
        });
    }
}
