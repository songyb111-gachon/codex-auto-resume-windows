//! The installed-programs key outlives the engine. Never ask the core to
//! remove it early. Both editions have used Dashboard and script commands.
use crate::event::{Event, Output, VerifiedHome};
use crate::home::canonical;
use crate::output::Message as M;
use car_platform::{
    addremove,
    cmdline::parse_command,
    registry::{Registry, Value},
    startup::{self, StartupError},
};
use std::path::Path;

fn same(word: &str, path: &Path) -> bool {
    matches!((canonical(Path::new(word)), canonical(path)), (Ok(a), Ok(b)) if a == b)
}

fn launches(command: &str, home: &Path, quiet: bool) -> bool {
    if command.len() > 32767
        || command.contains(['\0', '\r', '\n'])
        || !command.matches('"').count().is_multiple_of(2)
    {
        return false;
    }
    let words = parse_command(command);
    let Some((exe, args)) = words.split_first() else {
        return false;
    };
    let script = addremove::kept_script(home);
    if !quiet
        && let [flag, file] = args
        && flag.eq_ignore_ascii_case(addremove::WINDOW_SWITCH)
    {
        return same(exe, &home.join(addremove::WINDOW)) && same(file, &script);
    }
    if !exe.eq_ignore_ascii_case("powershell.exe") && !same(exe, &addremove::powershell()) {
        return false;
    }
    let args = match args {
        [rest @ .., last] if quiet && last.eq_ignore_ascii_case("-Silent") => rest,
        _ if quiet => return false,
        _ => args,
    };
    let (args, uninstall) = match args {
        [rest @ .., last] if last.eq_ignore_ascii_case("-Uninstall") => (rest, true),
        _ => (args, false),
    };
    let Some((file, switches)) = args.split_last() else {
        return false;
    };
    let expected: &[&str] = match (uninstall, switches.len()) {
        (false, 1) if !quiet => &["-File"],
        (true, 2) => &["-NoLogo", "-File"],
        (true, 5) => &[
            "-NoLogo",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ],
        _ => return false,
    };
    switches
        .iter()
        .zip(expected)
        .all(|(a, b)| a.eq_ignore_ascii_case(b))
        && same(file, &script)
}

fn ours(values: &[(String, Value)], home: &Path) -> bool {
    let get = |name: &str| values.iter().find(|(key, _)| key == name).map(|(_, v)| v);
    matches!(get("InstallLocation"), Some(Value::Str(path)) if same(path, home))
        && matches!(get("UninstallString"), Some(Value::Str(command)) if launches(command,home,false))
        && match get("QuietUninstallString") {
            None => true,
            Some(Value::Str(command)) => launches(command, home, true),
            _ => false,
        }
}

pub fn unregister(
    proof: &VerifiedHome,
    registry: &dyn Registry,
    out: &mut dyn Output,
) -> Result<(), StartupError> {
    let unavailable = StartupError("Cannot read the current user's registry key");
    let folder = proof.home.ok_or(unavailable.clone())?;
    proof.check(folder).map_err(|_| unavailable)?;
    let home = folder.root();
    for edition in ["standard", "advanced"] {
        let key = addremove::key_path(edition);
        let read = || {
            startup::read_key(
                registry,
                &key,
                &["InstallLocation", "UninstallString", "QuietUninstallString"],
            )
        };
        let Some(values) = read()? else { continue };
        if ours(&values, home) {
            let _ = out.emit(Event::Line(M::RemoveEntry.line()));
            if let Some(current) = read()?
                && ours(&current, home)
            {
                startup::delete_key(registry, &key)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/support/removal_entry.rs"]
mod tests;
