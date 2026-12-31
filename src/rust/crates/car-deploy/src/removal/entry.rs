//! The installed-programs key outlives the engine. Never ask the core to
//! remove it early. Both editions have used Dashboard and script commands.
use crate::event::{Event, Output, VerifiedHome};
use crate::home::canonical;
use crate::output::Message as M;
use car_platform::{
    addremove,
    cmdline::parse_command,
    registry::Registry,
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

/// What the entry of an edition says about its installation. A value of another kind than text is no answer.
struct Written {
    location: Option<String>,
    window: Option<String>,
    /// `Some(None)`: written, but not as text.
    silent: Option<Option<String>>,
}

impl Written {
    fn ours(&self, home: &Path) -> bool {
        let text = |each: &Option<String>, means: &dyn Fn(&str) -> bool| {
            each.as_deref().is_some_and(means)
        };
        text(&self.location, &|path| same(path, home))
            && text(&self.window, &|command| launches(command, home, false))
            && self
                .silent
                .as_ref()
                .is_none_or(|command| text(command, &|command| launches(command, home, true)))
    }
}

fn written(registry: &dyn Registry, key: &str) -> Result<Option<Written>, StartupError> {
    const NAMES: [&str; 3] = ["InstallLocation", "UninstallString", "QuietUninstallString"];
    let values = startup::read_key(registry, key, &NAMES)?;
    Ok(values.map(|values| {
        let [location, window, silent] = NAMES.map(|name| {
            let found = values.iter().find(|(key, _)| key == name);
            found.map(|(_, value)| value.text().map(str::to_owned))
        });
        Written {
            location: location.flatten(),
            window: window.flatten(),
            silent,
        }
    }))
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
        let read = || written(registry, &key);
        let Some(written) = read()? else { continue };
        if written.ours(home) {
            let _ = out.emit(Event::Line(M::RemoveEntry.line()));
            if let Some(current) = read()?
                && current.ours(home)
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
