//! The historical ASCII records have no length or checksum. A cut within the
//! version can itself be a valid shorter version, including the empty string.
use crate::event::{Unreadable, VerifiedHome};
use crate::home::{Home, REMOVING, unreadable};
use crate::request::{Edition, Removal};
use car_platform::deployment::{Folder, Kind};
use std::path::Path;

pub const PENDING: &str = ".codex-auto-resume-installing";
pub const CHOICE: &str = ".codex-auto-resume-installing.choice";
pub const TAG: &str = r"app\.codex-auto-resume-installing";
const MANIFEST: &str = r"app\.codex-plugin\plugin.json";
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

pub fn removal(bytes: &[u8]) -> Result<Removal> {
    match bytes {
        KEEP => Ok(Removal::Keep),
        PURGE => Ok(Removal::Purge),
        _ => Err(Fault::Damaged),
    }
}

pub trait Records: Home {
    fn retire(&self, name: &str) -> Result<()>;
    fn read(&self, name: &str, limit: u32) -> Result<Option<(Vec<u8>, u64)>>;
    fn write(&self, name: &str, bytes: &[u8], replace: bool) -> Result<u64>;
}
impl Records for Folder {
    fn retire(&self, name: &str) -> Result<()> {
        self.retire(Path::new(name))
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
    fn read(&self, name: &str, limit: u32) -> Result<Option<(Vec<u8>, u64)>> {
        self.record(Path::new(name), limit)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::InvalidData => Fault::Damaged,
                _ => Fault::Unreadable(unreadable(e)),
            })
    }
    fn write(&self, name: &str, bytes: &[u8], replace: bool) -> Result<u64> {
        self.publish(Path::new(name), bytes, replace)
            .map_err(|e| Fault::Unreadable(unreadable(e)))
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum State {
    Interrupted(Pending, Option<Choice>),
    OwedStart,
    Clear,
}

pub fn pending(home: &dyn Records, version: &str) -> Result<State> {
    let Some((bytes, stamp)) = home.read(PENDING, 4096)? else {
        return Ok(State::Clear);
    };
    if matches!(
        home.inspect(Path::new(MANIFEST))
            .map_err(Fault::Unreadable)?,
        Some(Kind::File(_))
    ) && home.read(TAG, 0)?.is_none()
    {
        return Ok(if Pending::read(&bytes).is_ok_and(|p| p.owed(version)) {
            State::OwedStart
        } else {
            State::Clear
        });
    }
    let record = Pending::read(&bytes)?;
    let side = home.read(CHOICE, 32).ok().flatten();
    let choice = record.choice(side.as_ref().map(|(b, _)| (b.as_slice(), stamp)));
    Ok(State::Interrupted(record, choice))
}

/// The choice is best-effort. Required publication failures must reach the coordinator.
pub struct Store<'a> {
    home: &'a dyn Records,
}
impl<'a> Store<'a> {
    pub fn new(proof: &'a VerifiedHome<'_>, home: &'a dyn Records) -> Result<Self> {
        proof.check(home).map_err(Fault::Unreadable)?;
        Ok(Self { home })
    }
    pub fn save(&self, p: &Pending, provisional: Choice) -> Result<()> {
        let bytes = p.bytes();
        if bytes.len() > 4096 {
            return Err(Fault::Damaged);
        }
        let stamp = self.home.write(PENDING, &bytes, true)?;
        let _ = self.home.retire(CHOICE);
        if p.suffix == Suffix::None && !matches!(p.origin, Origin::Existing(_)) {
            let _ = self.home.write(CHOICE, &provisional.bytes(stamp), true);
        }
        if matches!(
            self.home
                .inspect(Path::new("app"))
                .map_err(Fault::Unreadable)?,
            Some(Kind::Directory)
        ) && self.home.read(TAG, 0)?.is_none()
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
        if mode == Removal::Keep
            && let Some((bytes, _)) = self.home.read(REMOVING, 256)?
        {
            removal(&bytes)?;
            return Ok(());
        }
        let bytes = if mode == Removal::Keep { KEEP } else { PURGE };
        self.home.write(REMOVING, bytes, mode == Removal::Purge)?;
        Ok(())
    }
}
