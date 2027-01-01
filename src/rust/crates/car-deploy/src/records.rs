//! The historical ASCII records have no length or checksum. A cut within the
//! version can itself be a valid shorter version, including the empty string.
use crate::event::{Unreadable, VerifiedHome};
use crate::home::{Home, REMOVING, unreadable};
use crate::request::{Edition, Removal};
use car_platform::deployment::{Folder, Kind};
use std::path::Path;
pub mod backup;
pub mod journal;
pub mod left;
pub mod owner;
pub mod phase;
pub mod pick;
pub mod state;
mod wire;

pub const KEPT: &str = r"uninstall\install.ps1";
const SCRIPT_LIMIT: u32 = 4 * 1024 * 1024;

pub const PENDING: &str = ".codex-auto-resume-installing";
pub const CHOICE: &str = ".codex-auto-resume-installing.choice";
pub const TAG: &str = r"app\.codex-auto-resume-installing";
pub(crate) const MANIFEST: &str = r"app\.codex-plugin\plugin.json";
const KEEP: &[u8] = b"An uninstall of Codex Auto Resume is under way here.\r\n";
const PURGE: &[u8] = b"purge\r\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Damaged,
    Unreadable(Unreadable),
    Newer(u64),
}
type Result<T> = std::result::Result<T, Fault>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    First,
    Returning,
    Existing(Edition),
}
impl Origin {
    fn word(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Returning => "first-advanced",
            Self::Existing(Edition::Standard) => "standard",
            Self::Existing(Edition::Advanced) => "advanced",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    New,
    Keep,
    Set,
}
impl Choice {
    pub fn bytes(self, stamp: u64) -> Vec<u8> {
        let kind = match self {
            Self::New => "new",
            Self::Keep => "keep",
            Self::Set => "set",
        };
        format!("{kind} {stamp}").into_bytes()
    }
    pub fn read(bytes: &[u8], stamp: u64) -> Option<Self> {
        [Self::New, Self::Keep, Self::Set]
            .into_iter()
            .find(|c| c.bytes(stamp) == bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Suffix {
    None,
    New,
    Keep,
    Set,
    SetNew,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub origin: Origin,
    pub running: bool,
    pub skip: bool,
    suffix: Suffix,
    version: String,
}

fn legal(version: &str) -> bool {
    version
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
}
impl Pending {
    pub fn new(
        origin: Origin,
        running: bool,
        skip: bool,
        version: &str,
        commit: Option<Choice>,
    ) -> Self {
        let suffix = match (origin, commit) {
            (Origin::Existing(_), _) | (_, None) => Suffix::None,
            (_, Some(Choice::New)) if skip => Suffix::SetNew,
            (_, Some(Choice::New)) => Suffix::New,
            (_, Some(Choice::Keep)) => Suffix::Keep,
            (_, Some(Choice::Set)) => Suffix::Set,
        };
        Self {
            origin,
            running,
            skip,
            suffix,
            version: if legal(version) {
                version.into()
            } else {
                String::new()
            },
        }
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn bytes(&self) -> Vec<u8> {
        let watch = if self.running { "running" } else { "stopped" };
        let suffix = match self.suffix {
            Suffix::None => "",
            Suffix::New => "-new",
            Suffix::Keep => "-keep",
            Suffix::Set => "-set",
            Suffix::SetNew => "-set-new",
        };
        let sign_in = if self.skip { "off" } else { "on" };
        format!(
            "{} {watch}{suffix} {sign_in} {}",
            self.origin.word(),
            self.version
        )
        .into_bytes()
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| Fault::Damaged)?;
        let mut fields = text.strip_prefix('\u{feff}').unwrap_or(text).split(' ');
        let origin = match fields.next() {
            Some("first") => Origin::First,
            Some("first-advanced") => Origin::Returning,
            Some("standard") => Origin::Existing(Edition::Standard),
            Some("advanced") => Origin::Existing(Edition::Advanced),
            _ => return Err(Fault::Damaged),
        };
        let watch = fields.next().ok_or(Fault::Damaged)?;
        let (running, suffix) = if let Some(tail) = watch.strip_prefix("running") {
            (true, tail)
        } else {
            (false, watch.strip_prefix("stopped").ok_or(Fault::Damaged)?)
        };
        let suffix = match suffix {
            "" => Suffix::None,
            "-new" => Suffix::New,
            "-keep" => Suffix::Keep,
            "-set" => Suffix::Set,
            "-set-new" => Suffix::SetNew,
            _ => return Err(Fault::Damaged),
        };
        let skip = match fields.next() {
            Some("on") => false,
            Some("off") => true,
            _ => return Err(Fault::Damaged),
        };
        let version = fields.next().ok_or(Fault::Damaged)?;
        if fields.next().is_some() || !legal(version) {
            return Err(Fault::Damaged);
        }
        Ok(Self {
            origin,
            running,
            skip,
            suffix,
            version: version.into(),
        })
    }
    pub fn choice(&self, side: Option<(&[u8], u64)>) -> Option<Choice> {
        match self.suffix {
            Suffix::None if matches!(self.origin, Origin::Existing(_)) => None,
            Suffix::None => side.and_then(|(b, stamp)| Choice::read(b, stamp)),
            Suffix::Keep => Some(Choice::Keep),
            Suffix::Set => Some(Choice::Set),
            Suffix::New | Suffix::SetNew => Some(Choice::New),
        }
    }
    pub fn owed(&self, installed: &str) -> bool {
        self.running
            && matches!(self.origin, Origin::Existing(_))
            && self.suffix == Suffix::None
            && !installed.is_empty()
            && self.version == installed
    }
}

/// The reader also accepts a purge note whose trailing newline was lost.
/// Keep the byte-exact publication check separate from this legacy rule.
pub fn removal(bytes: &[u8]) -> Result<Removal> {
    let text = std::str::from_utf8(bytes).map_err(|_| Fault::Damaged)?;
    if text.trim_start_matches('\u{feff}').trim() == "purge" {
        return Ok(Removal::Purge);
    }
    published_removal(bytes)
}

pub(crate) fn published_removal(bytes: &[u8]) -> Result<Removal> {
    match bytes {
        KEEP => Ok(Removal::Keep),
        PURGE => Ok(Removal::Purge),
        _ => Err(Fault::Damaged),
    }
}

pub trait Records: Home {
    fn discard(&self, name: &str) -> Result<()>;
    fn prefix(&self, child: &Path) -> Result<(Vec<u8>, u64)>;
    fn directory_id(&self, child: &Path) -> Result<(String, u64)>;
    fn remark(&self, child: &Path, expected: &(String, u64)) -> Result<()>;
    fn stamp(&self, child: &Path) -> Result<(u64, u64)>;
    /// Neither hidden nor a system file, as `Get-ChildItem` lists them.
    fn listed(&self, child: &Path) -> Result<bool>;
    fn ensure_uninstall(&self) -> Result<()>;
    fn backup_settings(&self) -> Result<()>;
    fn discard_settings(&self) -> Result<()>;
    fn identity(&self) -> Result<String>;
    fn retire(&self, name: &str) -> Result<()>;
    fn read(&self, name: &str, limit: u32) -> Result<Option<(Vec<u8>, u64)>>;
    fn write(&self, name: &str, bytes: &[u8], replace: bool) -> Result<u64>;
}
impl Records for Folder {
    fn discard(&self, name: &str) -> Result<()> {
        if !PUBLICATIONS.contains(&name) {
            return Err(Fault::Damaged);
        }
        if name == pick::PICK_SCRIPT
            && Home::inspect(self, Path::new(pick::PICK))
                .map_err(Fault::Unreadable)?
                .is_none()
            && Home::inspect(self, Path::new(name))
                .map_err(Fault::Unreadable)?
                .is_some()
        {
            self.preserve(Path::new(name))
                .map_err(|e| Fault::Unreadable(unreadable(e)))?;
        }
        let temp = format!("{name}.writing");
        match Home::inspect(self, Path::new(&temp)).map_err(Fault::Unreadable)? {
            None => Ok(()),
            // The power went while this very record was written. Nobody else begins a file so, and nothing reads it.
            Some(Kind::File(_))
                if name == phase::PHASE
                    && self.prefix(Path::new(&temp)).is_ok_and(|(bytes, _)| {
                        bytes.iter().all(|byte| *byte == 0) || bytes.starts_with(b"CAR 1 ")
                    }) =>
            {
                Records::retire(self, &temp)
            }
            Some(Kind::File(_)) => self
                .preserve(Path::new(&temp))
                .map_err(|e| Fault::Unreadable(unreadable(e))),
            _ => Err(Fault::Damaged),
        }
    }
    fn listed(&self, child: &Path) -> Result<bool> {
        self.visible_file(child)
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn prefix(&self, child: &Path) -> Result<(Vec<u8>, u64)> {
        self.prefix(child)
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn directory_id(&self, child: &Path) -> Result<(String, u64)> {
        self.child_folder(child)
            .and_then(|folder| folder.directory_id())
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn remark(&self, child: &Path, expected: &(String, u64)) -> Result<()> {
        let map = |e| Fault::Unreadable(unreadable(e));
        let folder = self.child_folder(child).map_err(map)?;
        if &folder.directory_id().map_err(map)? != expected {
            return Err(Fault::Damaged);
        }
        let name = crate::home::OWNER;
        match folder.inspect(Path::new(name)).map_err(map)? {
            Some(Kind::File(_)) => Ok(()),
            None => folder.write(name, owner::MARK, false).map(|_| ()),
            _ => Err(Fault::Damaged),
        }
    }
    fn stamp(&self, child: &Path) -> Result<(u64, u64)> {
        self.file_stamp(child)
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn identity(&self) -> Result<String> {
        car_platform::homelock::folder_identity(self.path())
            .ok_or(Fault::Unreadable(Unreadable::Invalid))
    }
    fn ensure_uninstall(&self) -> Result<()> {
        #[cfg(test)]
        let target = Path::new(KEPT).parent().unwrap();
        #[cfg(test)]
        let created = matches!(self.inspect(target), Ok(None));
        self.ensure_directory(Path::new("uninstall"))
            .map_err(|e| Fault::Unreadable(unreadable(e)))?;
        #[cfg(test)]
        if created {
            crate::points::at("folder", target.to_str().unwrap()).map_err(Fault::Unreadable)?;
        }
        Ok(())
    }
    fn backup_settings(&self) -> Result<()> {
        self.save_settings()
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn discard_settings(&self) -> Result<()> {
        self.discard_settings_stage()
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn retire(&self, name: &str) -> Result<()> {
        #[cfg(test)]
        let present = matches!(self.inspect(Path::new(name)), Ok(Some(Kind::File(_))));
        self.retire(Path::new(name))
            .map_err(|e| Fault::Unreadable(unreadable(e)))?;
        #[cfg(test)]
        if present {
            crate::points::at("retired", name).map_err(Fault::Unreadable)?;
        }
        Ok(())
    }
    fn read(&self, name: &str, limit: u32) -> Result<Option<(Vec<u8>, u64)>> {
        self.record(Path::new(name), limit)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::InvalidData => Fault::Damaged,
                _ => Fault::Unreadable(unreadable(e)),
            })
    }
    fn write(&self, name: &str, bytes: &[u8], replace: bool) -> Result<u64> {
        if !PUBLICATIONS.contains(&name) {
            return Err(Fault::Damaged);
        }
        let map = |e| Fault::Unreadable(unreadable(e));
        let temp = match self.temporary(Path::new(name)) {
            // Save-PendingInstall uses CreateNew for this optional note.
            // A collision cannot authorize removal of the temporary.
            Err(e) if name == CHOICE && e.kind() == std::io::ErrorKind::AlreadyExists => {
                return self.create_note(Path::new(name), bytes).map_err(map);
            }
            result => result.map_err(map)?,
        };
        #[cfg(test)]
        crate::points::at("created", name).map_err(Fault::Unreadable)?;
        let staged = temp.flush(bytes).map_err(map)?;
        #[cfg(test)]
        crate::points::at("flushed", name).map_err(Fault::Unreadable)?;
        let stamp = staged.publish(replace).map_err(map)?;
        #[cfg(test)]
        crate::points::at("published", name).map_err(Fault::Unreadable)?;
        Ok(stamp)
    }
}

// Only these protocol names own a temporary sibling at entry. Once
// the store is open, only the writer can retire its own temporary.
pub(crate) const PUBLICATIONS: &[&str] = &[
    phase::PHASE,
    crate::home::OWNER,
    r"config\.owned-by-codex-auto-resume",
    r"logs\.owned-by-codex-auto-resume",
    PENDING,
    CHOICE,
    TAG,
    REMOVING,
    journal::JOURNAL,
    pick::PICK,
    pick::PICK_SCRIPT,
    KEPT,
    left::SIGN_IN,
    left::EDITION,
    "CodexAutoResumeSettings.exe.migrating",
    "codex-auto-resume.ico.migrating",
    r"uninstall\install.ps1.migrating",
];

#[derive(Debug, PartialEq, Eq)]
pub enum State {
    Interrupted(Pending, Option<Choice>),
    OwedStart,
    Clear,
}

fn leaf(home: &dyn Records, name: &str) -> Result<Option<u64>> {
    match home.inspect(Path::new(name)).map_err(Fault::Unreadable)? {
        Some(Kind::File(size)) => Ok(Some(size)),
        None => Ok(None),
        _ => Err(Fault::Damaged),
    }
}

pub fn pending(home: &dyn Records, version: &str) -> Result<State> {
    let Some(size) = leaf(home, PENDING)? else {
        return Ok(State::Clear);
    };
    // Get-PendingInstall checks the tree before opening the record. A
    // superseded line can still match Test-OwedStart for a known version.
    let superseded = leaf(home, MANIFEST)?.is_some() && leaf(home, TAG)?.is_none();
    if superseded && (version.is_empty() || size > 4096) {
        return Ok(State::Clear);
    }
    let (bytes, stamp) = home
        .read(PENDING, 4096)?
        .ok_or(Fault::Unreadable(Unreadable::Changed))?;
    if superseded {
        return Ok(if Pending::read(&bytes).is_ok_and(|p| p.owed(version)) {
            State::OwedStart
        } else {
            State::Clear
        });
    }
    let record = Pending::read(&bytes)?;
    let choice = if record.suffix == Suffix::None
        && !matches!(record.origin, Origin::Existing(_))
        && matches!(leaf(home, CHOICE), Ok(Some(0..=32)))
    {
        home.read(CHOICE, 32)
            .ok()
            .flatten()
            .and_then(|(b, _)| Choice::read(&b, stamp))
    } else {
        record.choice(None)
    };
    Ok(State::Interrupted(record, choice))
}

/// The choice is best-effort. Required publication failures must reach the coordinator.
pub struct Store<'a> {
    home: &'a dyn Records,
}
impl<'a> Store<'a> {
    pub(crate) fn inspect_only(proof: &'a VerifiedHome<'_>, home: &'a dyn Records) -> Result<Self> {
        proof.check(home).map_err(Fault::Unreadable)?;
        Ok(Self { home })
    }
    pub fn new(proof: &'a VerifiedHome<'_>, home: &'a dyn Records) -> Result<Self> {
        let store = Self::inspect_only(proof, home)?;
        // Leave a newer coordinator's files for that coordinator.
        store.coordinator()?;
        if store.journal().is_ok() && store.pick().is_ok() {
            store.discard_unpublished()?;
        }
        Ok(store)
    }

    /// Only on entry under the installer lock. The rename is the commit
    /// point, even a complete temporary is never a substitute for its target.
    fn discard_unpublished(&self) -> Result<()> {
        for &name in PUBLICATIONS {
            let discard = self.home.discard(name);
            if name.ends_with(crate::home::OWNER)
                || matches!(name, CHOICE | left::SIGN_IN | left::EDITION | KEPT)
            {
                let _ = discard;
            } else {
                discard?;
            }
        }
        let _ = self.home.discard_settings();
        Ok(())
    }
    fn keep_script(&self, name: &str, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() || bytes.len() > SCRIPT_LIMIT as usize {
            return Err(Fault::Damaged);
        }
        self.home.write(name, bytes, true)?;
        Ok(())
    }

    pub fn save(&self, p: &Pending, provisional: Choice) -> Result<()> {
        let bytes = p.bytes();
        if bytes.len() > 4096 {
            return Err(Fault::Damaged);
        }
        // Save-PendingInstall leaves an already paired choice untouched.
        // Replacing it would open a new interruption window before .choice.
        let choice = p.choice(None).unwrap_or(provisional);
        if !matches!(p.origin, Origin::Existing(_))
            && matches!(choice, Choice::New | Choice::Keep)
            && matches!(pending(self.home, "")?,
                State::Interrupted(ref old, Some(saved)) if old == p && saved == choice)
        {
            return self.ensure_tag();
        }
        let stamp = self.home.write(PENDING, &bytes, true)?;
        let _ = self.home.retire(CHOICE);
        if p.suffix == Suffix::None && !matches!(p.origin, Origin::Existing(_)) {
            let _ = self.home.write(CHOICE, &provisional.bytes(stamp), true);
        }
        self.ensure_tag()
    }

    fn ensure_tag(&self) -> Result<()> {
        if matches!(
            self.home
                .inspect(Path::new("app"))
                .map_err(Fault::Unreadable)?,
            Some(Kind::Directory)
        ) && leaf(self.home, TAG)?.is_none()
        {
            self.home.write(TAG, &[], false)?;
        }
        Ok(())
    }
    /// Keep an owed start until confirmed. A leftover app tag warrants the existing warning.
    pub fn complete(&self, owed_start: bool) -> Result<bool> {
        if !owed_start {
            self.home.retire(PENDING)?;
            let _ = self.home.retire(CHOICE);
        }
        Ok(self.home.retire(TAG).is_ok())
    }

    pub fn removing(&self, mode: Removal) -> Result<()> {
        if mode == Removal::Keep && leaf(self.home, REMOVING)?.is_some() {
            return Ok(());
        }
        let bytes = if mode == Removal::Keep { KEEP } else { PURGE };
        self.home.write(REMOVING, bytes, mode == Removal::Purge)?;
        Ok(())
    }
}
