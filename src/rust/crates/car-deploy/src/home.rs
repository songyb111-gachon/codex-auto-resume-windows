//! Checks after claim-home or verify-home. The core still decides whether this is a
//! second installation and whether it may create a marker. A root marker alone
//! never authorizes replacing someone else's files.
use crate::event::{Answer, Unreadable, VerifiedHome};
use crate::request::Claim;
use crate::transaction::Locked;
use car_platform::deployment::{Folder, Kind};
use std::io;
use std::path::Path;

pub const OWNER: &str = ".owned-by-codex-auto-resume";
const CONFIG: &str = r"config\.owned-by-codex-auto-resume";
pub const REMOVING: &str = ".codex-auto-resume-removing";
const EVIDENCE: &[&str] = &[
    CONFIG,
    r"config\settings.json",
    r"config\state.sqlite",
    "runtime.json",
    ".codex-auto-resume-installing",
    ".codex-auto-resume-install-journal.json",
    REMOVING,
    "CodexAutoResumeSettings.exe",
    r"app\bin\codex-auto-resume.exe",
    r"app\src\codex_auto_resume\__init__.py",
    r"app\scripts\plugin_setup.py",
];

pub(crate) fn unreadable(err: io::Error) -> Unreadable {
    match err.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => Unreadable::Invalid,
        io::ErrorKind::PermissionDenied => Unreadable::Denied,
        _ => Unreadable::System(err.raw_os_error().unwrap_or_default()),
    }
}

pub(crate) fn canonical(path: &Path) -> Answer<String> {
    let text = path
        .to_str()
        .filter(|s| !s.is_empty())
        .ok_or(Unreadable::Invalid)?;
    if !path.is_absolute() {
        return Err(Unreadable::Invalid);
    }
    let resolved = car_platform::paths::try_realpath(text).map_err(Unreadable::System)?;
    Ok(car_platform::paths::normcase(&resolved))
}

pub(crate) fn inside(path: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches('\\');
    !folder.is_empty()
        && (path == folder
            || path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('\\')))
}

pub trait Home {
    fn root(&self) -> &Path;
    fn inspect(&self, child: &Path) -> Answer<Option<Kind>>;
    fn header(&self, child: &Path) -> Answer<Vec<u8>>;
    fn visit(&self, child: Option<&Path>, each: &mut dyn FnMut(&str) -> bool) -> Answer<()>;
    fn consume(&self) -> Answer<Option<[u8; 32]>>;
    fn protect(&self) -> Answer<()>;
}

impl Home for Folder {
    fn root(&self) -> &Path {
        self.path()
    }
    fn inspect(&self, child: &Path) -> Answer<Option<Kind>> {
        self.inspect(child).map_err(unreadable)
    }
    fn header(&self, child: &Path) -> Answer<Vec<u8>> {
        self.header(child).map_err(unreadable)
    }
    fn visit(&self, child: Option<&Path>, each: &mut dyn FnMut(&str) -> bool) -> Answer<()> {
        self.visit(child, |name| Ok(each(name))).map_err(unreadable)
    }
    fn consume(&self) -> Answer<Option<[u8; 32]>> {
        self.take_claim().map_err(unreadable)
    }
    fn protect(&self) -> Answer<()> {
        self.private_to_installer().map_err(unreadable)
    }
}

fn file(home: &dyn Home, name: &str) -> Answer<bool> {
    match home.inspect(Path::new(name))? {
        Some(Kind::File(_)) => Ok(true),
        Some(Kind::Link) => Err(Unreadable::Invalid),
        _ => Ok(false),
    }
}

fn evidence(home: &dyn Home, names: &[&str]) -> Answer<bool> {
    for name in names {
        if file(home, name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn can_restart(home: &dyn Home) -> bool {
    let present = |path: &str| file(home, path).unwrap_or(false);
    present(r"app\bin\codex-auto-resume.exe")
        || (present(&car_platform::startup::BUNDLED_PYTHON.join("\\"))
            && present(r"app\scripts\plugin_setup.py"))
}

pub fn installed(home: &dyn Home) -> Answer<bool> {
    evidence(home, EVIDENCE)
}

/// Before creating a root use an absent home. Once the core has answered, re-open
/// the candidate and compare it with the expected absolute path under the lock.
pub fn location(
    path: &Path,
    home: Option<&dyn Home>,
    app_data: [Option<&Path>; 3],
) -> Answer<bool> {
    let root = canonical(path)?;
    if let Some(home) = home {
        if root != canonical(home.root())? {
            return Err(Unreadable::Changed);
        }
        if evidence(home, &[OWNER, CONFIG, "runtime.json"])? {
            return Ok(true);
        }
    }
    for excluded in app_data.into_iter().flatten() {
        if inside(&root, &canonical(excluded)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug)]
pub enum Data {
    Config,
    Logs,
    Accounts,
}
pub fn marked(home: &dyn Home, which: Data) -> Answer<bool> {
    file(
        home,
        match which {
            Data::Config => CONFIG,
            Data::Logs => r"logs\.owned-by-codex-auto-resume",
            Data::Accounts => r"accounts\.owned-by-codex-auto-resume",
        },
    )
}

fn script(home: &dyn Home, name: &str, path: &Path) -> Answer<bool> {
    if !matches!(home.inspect(path)?, Some(Kind::File(_))) {
        return Ok(false);
    }
    if name.eq_ignore_ascii_case("install.ps1.writing") {
        return Ok(true);
    }
    if !name.eq_ignore_ascii_case("install.ps1") {
        return Ok(false);
    }
    let bytes = home.header(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    Ok(lines.next() == Some("<#")
        && matches!(
            lines.next(),
            Some(
                "    Installer for codex-auto-resume-windows."
                    | "    Installer for codex-auto-resume-windows, from v0.6.27: the Rust payload (PLAN 6.1)."
            )
        ))
}

fn all(
    home: &dyn Home,
    dir: Option<&Path>,
    mut allow: impl FnMut(&str) -> Answer<bool>,
) -> Answer<bool> {
    let mut result = Ok(true);
    home.visit(dir, &mut |name| {
        result = allow(name);
        result == Ok(true)
    })?;
    result
}

fn empty(home: &dyn Home, path: &Path, depth: u8) -> Answer<bool> {
    if depth == 0 {
        return Err(Unreadable::Invalid);
    }
    all(home, Some(path), |name| {
        let child = path.join(name);
        if home.inspect(&child)? != Some(Kind::Directory) {
            return Ok(false);
        }
        empty(home, &child, depth - 1)
    })
}

/// The second check after the core has claimed a home, including on replay.
pub fn free_to_replace(home: &dyn Home) -> Answer<bool> {
    Ok(not_ours(home)?.is_empty())
}

/// What an installation here would have moved aside, by the names a person sees.
/// One that cannot be read whole is not an empty one.
pub fn not_ours(home: &dyn Home) -> Answer<Vec<String>> {
    let mut names = Vec::new();
    all(home, None, |name| {
        let key = name.trim_end_matches(['.', ' ']).to_ascii_lowercase();
        let path = Path::new(name);
        let folder = || -> Answer<bool> { Ok(home.inspect(path)? == Some(Kind::Directory)) };
        if key == "uninstall" {
            let mut foreign = Vec::new();
            let read = folder()?
                && all(home, Some(path), |leaf| {
                    if !script(home, leaf, &path.join(leaf)).unwrap_or(false) {
                        foreign.push(format!("{name}\\{leaf}"));
                    }
                    Ok(true)
                })
                .is_ok();
            if read {
                names.append(&mut foreign);
            } else {
                names.push(name.to_owned());
            }
        } else if (matches!(key.as_str(), "app" | "runtime" | "runtimes") || key.contains(".old-"))
            && !(folder()? && empty(home, path, 64).unwrap_or(false))
        {
            names.push(name.to_owned());
        }
        Ok(names.len() < 1024)
    })?;
    Ok(names)
}

/// The name saved accounts wait under from their approval until they are deleted.
pub(crate) fn staged_accounts(name: &str) -> bool {
    name.strip_prefix(".accounts-").is_some_and(|id| {
        id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The folder without which the core calls nothing installed.
pub(crate) const PACKAGE: &str = r"app\src\codex_auto_resume";

/// What was approved of such a folder, beside it, where the setup that began the deletion could not end it.
pub(crate) fn staged_approval(name: &str) -> bool {
    name.strip_suffix(APPROVED).is_some_and(staged_accounts)
}
pub(crate) const APPROVED: &str = ".approved";

pub fn payload(archive: &dyn Home) -> Answer<bool> {
    for required in REQUIRED {
        if !file(archive, required)? {
            return Ok(false);
        }
    }
    Ok(missing_watcher(archive)?.is_none())
}

pub(crate) const REQUIRED: [&str; 6] = names::payload();

mod names {
    pub const fn payload() -> [&'static str; 6] {
        [
            r"app\bin\codex-auto-resume.exe",
            r"runtime\python.exe",
            r"runtime\pythonw.exe",
            r"app\scripts\plugin_setup.py",
            "CodexAutoResumeSettings.exe",
            "codex-auto-resume.ico",
        ]
    }
}

pub(crate) const WATCHER: [&str; 2] = [r"app\bin\CodexAutoResume.exe", r"app\bin\car_core.dll"];

pub(crate) fn missing_watcher(archive: &dyn Home) -> Answer<Option<&'static str>> {
    for critical in WATCHER {
        if !matches!(archive.inspect(Path::new(critical))?, Some(Kind::File(1..))) {
            return Ok(Some(&critical[4..]));
        }
    }
    Ok(None)
}

pub struct Consumed<'a> {
    home: &'a dyn Home,
    token: Claim,
}

pub enum Authority<'a> {
    /// The last line from the archive core, compared only, never used to open a path.
    Core(&'a str),
    Answer(Consumed<'a>),
    InterruptedRemoval,
}

impl Locked<'_> {
    pub fn answer<'a>(
        &'a self,
        home: &'a dyn Home,
        archive: &dyn Home,
        reply: &str,
    ) -> Answer<Option<Consumed<'a>>> {
        // One that is held, or is no plain file, is no answer either, and the core is asked.
        let Ok(Some(bytes)) = home.consume() else {
            return Ok(None);
        };
        let Ok(token) = std::str::from_utf8(&bytes) else {
            return Ok(None);
        };
        if !file(home, OWNER)? || !file(archive, r"app\bin\codex-auto-resume.exe")? {
            return Ok(None);
        }
        let root = canonical(home.root())?;
        let core = canonical(&archive.root().join(r"app\bin\codex-auto-resume.exe"))?;
        Ok(Claim::from_reply(reply, token, |h, c| {
            canonical(Path::new(h)).as_ref() == Ok(&root)
                && canonical(Path::new(c)).as_ref() == Ok(&core)
        })
        .map(|token| Consumed { home, token }))
    }

    pub fn verify<'a>(
        &'a self,
        home: &'a dyn Home,
        authority: Authority<'_>,
    ) -> Answer<VerifiedHome<'a>> {
        let root = canonical(home.root())?;
        match authority {
            Authority::Core(claimed) => {
                if canonical(Path::new(claimed))? != root {
                    return Err(Unreadable::Changed);
                }
                if !evidence(home, &[OWNER, CONFIG, "runtime.json"])? {
                    return Err(Unreadable::Invalid);
                }
            }
            Authority::Answer(token) => {
                if !std::ptr::addr_eq(token.home, home) {
                    return Err(Unreadable::Changed);
                }
                let _ = token.token.consume();
                if !file(home, OWNER)? {
                    return Err(Unreadable::Changed);
                }
            }
            Authority::InterruptedRemoval => {
                if !file(home, OWNER)? || !file(home, REMOVING)? {
                    return Err(Unreadable::Invalid);
                }
            }
        }
        for dir in [
            "app",
            "runtime",
            "runtimes",
            "uninstall",
            "config",
            "logs",
            "accounts",
        ] {
            if !matches!(home.inspect(Path::new(dir))?, None | Some(Kind::Directory)) {
                return Err(Unreadable::Invalid);
            }
        }
        if !installed(home)? && !free_to_replace(home)? {
            return Err(Unreadable::Denied);
        }
        Ok(VerifiedHome {
            root,
            home: Some(home),
        })
    }
}

impl VerifiedHome<'_> {
    pub(crate) fn check(&self, home: &dyn Home) -> Answer<()> {
        if self.home.is_some_and(|p| std::ptr::addr_eq(p, home))
            && canonical(home.root())? == self.root
        {
            Ok(())
        } else {
            Err(Unreadable::Changed)
        }
    }
    /// A protection failure is reported separately. It does not revoke ownership.
    pub fn protect_moved(&self, home: &dyn Home, profile: &Path) -> Answer<bool> {
        self.check(home)?;
        if inside(&self.root, &canonical(profile)?) {
            return Ok(false);
        }
        home.protect()?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "../tests/support/home.rs"]
mod tests;
