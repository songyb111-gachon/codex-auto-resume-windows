//! An inventory describes names, never paths supplied by a caller or record.
//! Root files and the two scripts remain opaque, byte-for-byte copies.
use super::journal::{Journal, Stamp, Tree};
use super::pick::{Backup, PICK_SCRIPT};
use super::{Fault, KEPT, Records, Result, SCRIPT_LIMIT, Store};
use car_platform::deployment::Kind;
use std::path::Path;

pub const SETTINGS: &str = r"config\advanced";
pub const SETTINGS_BACKUP: &str = r"config\advanced.migrating";
/// Where the settings of the other edition go when the older ones come back.
pub(crate) fn settings_aside(stamp: Stamp) -> String {
    format!("{SETTINGS}.rust-{}", stamp.digits())
}
const MAX_FILE: u32 = 128 * 1024 * 1024;
const MAX_NAMES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootFile {
    Dashboard,
    Icon,
    Uninstaller,
}
impl RootFile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dashboard => "CodexAutoResumeSettings.exe",
            Self::Icon => "codex-auto-resume.ico",
            Self::Uninstaller => KEPT,
        }
    }
    pub fn backup(self) -> String {
        format!("{}.migrating", self.name())
    }
    pub(crate) fn limit(self) -> u32 {
        if self == Self::Uninstaller {
            SCRIPT_LIMIT
        } else {
            MAX_FILE
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Tree(Tree),
    File(RootFile),
}
impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tree(t) => t.name(),
            Self::File(f) => f.name(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Original,
    Displaced,
    Sweep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aside {
    item: Item,
    stamp: Stamp,
    purpose: Purpose,
}
impl Aside {
    pub fn new(item: Item, stamp: Stamp, purpose: Purpose) -> Result<Self> {
        if matches!(item, Item::File(RootFile::Uninstaller))
            || (purpose == Purpose::Sweep && matches!(item, Item::File(_)))
        {
            return Err(Fault::Damaged);
        }
        Ok(Self {
            item,
            stamp,
            purpose,
        })
    }
    pub fn name(self) -> String {
        let suffix = match self.purpose {
            Purpose::Original => "",
            Purpose::Displaced => "-new",
            Purpose::Sweep => ".sweep",
        };
        format!("{}.old-{}{suffix}", self.item.name(), self.stamp.digits())
    }
    pub fn parse(name: &str) -> Option<Self> {
        let (base, tail) = name
            .to_ascii_lowercase()
            .split_once(".old-")
            .map(|(base, tail)| (base.to_owned(), tail.to_owned()))?;
        let item = [
            Item::Tree(Tree::App),
            Item::Tree(Tree::Runtime),
            Item::File(RootFile::Dashboard),
            Item::File(RootFile::Icon),
        ]
        .into_iter()
        .find(|item| item.name().eq_ignore_ascii_case(&base))?;
        let (stamp, purpose) = if let Some(s) = tail.strip_suffix("-new") {
            (s, Purpose::Displaced)
        } else if let Some(s) = tail.strip_suffix(".sweep") {
            (s, Purpose::Sweep)
        } else {
            (tail.as_str(), Purpose::Original)
        };
        Self::new(item, Stamp::parse(stamp).ok()?, purpose).ok()
    }
    /// A name every sweep takes, the watcher's too, for what is no installation's any more: nothing bears it yet.
    pub(crate) fn unused(home: &dyn Records, item: Item, stamp: Stamp) -> Result<String> {
        let purpose = match item {
            Item::Tree(_) => Purpose::Sweep,
            Item::File(_) => Purpose::Original,
        };
        for stamp in stamp.neighbours() {
            let name = Self::new(item, stamp, purpose)?.name();
            if kind(home, &name)?.is_none() {
                return Ok(name);
            }
        }
        Err(Fault::Damaged)
    }
    pub(crate) fn stamp(self) -> Stamp {
        self.stamp
    }
    pub(crate) fn original(self) -> Option<(Tree, Stamp)> {
        match (self.purpose, self.item) {
            (Purpose::Original, Item::Tree(tree)) => Some((tree, self.stamp)),
            _ => None,
        }
    }
    pub(crate) fn stale(self, current: Stamp) -> Option<Item> {
        (self.stamp != current).then_some(self.item)
    }

    pub(crate) fn tree(self) -> bool {
        matches!(self.item, Item::Tree(_))
    }

    pub fn claimed(self, journal: &Journal) -> bool {
        self.stamp == journal.stamp()
            && self.purpose == Purpose::Original
            && matches!(self.item,Item::Tree(tree) if journal.trees().contains(&tree))
    }
}

/// Missing parents are separate undo obligations. A present empty file
/// and an absent file differ. All lengths belong to the pre-move snapshot.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Inventory {
    pub app: bool,
    pub runtime: bool,
    pub settings: bool,
    pub uninstall_folder: bool,
    pub dashboard: Option<u64>,
    pub icon: Option<u64>,
    pub uninstaller: Option<u64>,
    pub asides: Vec<Aside>,
}
impl Inventory {
    pub fn original(&self, file: RootFile) -> Option<u64> {
        match file {
            RootFile::Dashboard => self.dashboard,
            RootFile::Icon => self.icon,
            RootFile::Uninstaller => self.uninstaller,
        }
    }
    pub fn moves(&self, stamp: Stamp, written: &str) -> Result<Option<Journal>> {
        let mut trees = Vec::new();
        if self.app {
            trees.push(Tree::App);
        }
        if self.runtime {
            trees.push(Tree::Runtime);
        }
        if trees.is_empty() {
            return Ok(None);
        }
        let plan = Journal::new(stamp, &trees, written, false)?;
        if self.asides.iter().any(|a| a.claimed(&plan)) {
            return Err(Fault::Damaged);
        }
        Ok(Some(plan))
    }
}

fn kind(home: &dyn Records, name: &str) -> Result<Option<Kind>> {
    home.inspect(Path::new(name)).map_err(Fault::Unreadable)
}
fn directory(home: &dyn Records, name: &str) -> Result<bool> {
    match kind(home, name)? {
        Some(Kind::Directory) => Ok(true),
        None => Ok(false),
        _ => Err(Fault::Damaged),
    }
}
fn length(home: &dyn Records, name: &str) -> Result<Option<u64>> {
    match kind(home, name)? {
        Some(Kind::File(n)) => Ok(Some(n)),
        None => Ok(None),
        _ => Err(Fault::Damaged),
    }
}
fn collect<T>(
    home: &dyn Records,
    dir: Option<&Path>,
    mut entry: impl FnMut(&str) -> Result<Option<T>>,
) -> Result<Vec<T>> {
    let mut items = Vec::new();
    let mut failure = None;
    home.visit(dir, &mut |name| {
        match entry(name) {
            Ok(None) => return true,
            Ok(Some(value)) if items.len() < MAX_NAMES => {
                items.push(value);
                return true;
            }
            Ok(Some(_)) => failure = Some(Fault::Damaged),
            Err(e) => failure = Some(e),
        }
        false
    })
    .map_err(Fault::Unreadable)?;
    failure.map_or(Ok(items), Err)
}

impl Store<'_> {
    pub fn inventory(&self) -> Result<Inventory> {
        let mut asides = collect(self.home, None, |name| {
            let Some(aside) = Aside::parse(name) else {
                return Ok(None);
            };
            let exists = match aside.item {
                Item::File(_) => length(self.home, name)?.is_some(),
                Item::Tree(_) => directory(self.home, name)?,
            };
            if !exists {
                return Err(Fault::Damaged);
            }
            Ok(Some(aside))
        })?;
        asides.sort_by_key(|a| a.name());
        Ok(Inventory {
            app: directory(self.home, "app")?,
            runtime: directory(self.home, "runtime")?,
            uninstall_folder: directory(self.home, "uninstall")?,
            settings: directory(self.home, SETTINGS)?,
            dashboard: length(self.home, RootFile::Dashboard.name())?,
            icon: length(self.home, RootFile::Icon.name())?,
            uninstaller: length(self.home, KEPT)?,
            asides,
        })
    }
    /// The stamp of a run: its own second, or the nearest before it that nothing in the installation bears yet. Two runs
    /// in one second, or a clock that was set back, would else take what an earlier one left for their own.
    pub(crate) fn unused_stamp(&self, found: &Inventory, now: Stamp) -> Result<Stamp> {
        for stamp in now.neighbours() {
            if found.asides.iter().all(|aside| aside.stamp() != stamp)
                && kind(self.home, &settings_aside(stamp))?.is_none()
            {
                return Ok(stamp);
            }
        }
        Err(Fault::Damaged)
    }
    pub fn state_backups(&self) -> Result<Vec<Backup>> {
        if !directory(self.home, "config")? {
            return Ok(vec![]);
        }
        collect(self.home, Some(Path::new("config")), |name| {
            let lower = name.to_ascii_lowercase();
            if !lower.starts_with("state.v")
                || !lower.contains("-backup-")
                || !lower.ends_with(".sqlite")
            {
                return Ok(None);
            }
            let path = Path::new("config").join(name);
            // The list a pick was made against has no hidden one: it would pass for the copy that pick made.
            if !self.home.listed(&path)? {
                return Ok(None);
            }
            let (stamp, size) = self.home.stamp(&path)?;
            // FILETIME starts in 1601, DateTime.Ticks in year 1.
            let ticks = stamp
                .checked_add(504_911_232_000_000_000)
                .ok_or(Fault::Damaged)?;
            Backup::new(name, ticks, size).map(Some)
        })
    }

    /// Read without granting permission to run the bytes.
    pub fn kept(&self, pick: bool) -> Result<Option<Vec<u8>>> {
        let name = if pick { PICK_SCRIPT } else { KEPT };
        self.home
            .read(name, SCRIPT_LIMIT)?
            .map(|(data, _)| {
                if data.is_empty() {
                    Err(Fault::Damaged)
                } else {
                    Ok(data)
                }
            })
            .transpose()
    }
    /// Opaque scripts have no internal length marker. Only compare them
    /// to independent, already verified source bytes, including the last byte.
    pub fn matches_script(&self, pick: bool, source: &[u8]) -> Result<bool> {
        let name = if pick { PICK_SCRIPT } else { KEPT };
        Ok(!source.is_empty()
            && self
                .home
                .read(name, SCRIPT_LIMIT)?
                .is_some_and(|(b, _)| b == source))
    }

    pub fn keep_uninstaller(&self, source: &[u8]) -> Result<()> {
        self.home.ensure_uninstall()?;
        self.keep_script(KEPT, source)
    }
    pub fn save_original(&self, snapshot: &Inventory, file: RootFile) -> Result<()> {
        let Some(expected) = snapshot.original(file) else {
            return if length(self.home, file.name())?.is_none()
                && length(self.home, &file.backup())?.is_none()
            {
                Ok(())
            } else {
                Err(Fault::Damaged)
            };
        };
        let (bytes, _) = self
            .home
            .read(file.name(), file.limit())?
            .ok_or(Fault::Damaged)?;
        if bytes.len() as u64 != expected {
            return Err(Fault::Damaged);
        }
        self.home.write(&file.backup(), &bytes, false)?;
        Ok(())
    }
    pub fn original_copy(&self, file: RootFile, expected: u64) -> Result<Vec<u8>> {
        let (bytes, _) = self
            .home
            .read(&file.backup(), file.limit())?
            .ok_or(Fault::Damaged)?;
        if bytes.len() as u64 != expected {
            return Err(Fault::Damaged);
        }
        Ok(bytes)
    }
    pub fn save_settings(&self, snapshot: &Inventory) -> Result<()> {
        if directory(self.home, SETTINGS_BACKUP)?
            || directory(self.home, SETTINGS)? != snapshot.settings
        {
            return Err(Fault::Damaged);
        }
        if snapshot.settings {
            self.home.backup_settings()?;
        }
        Ok(())
    }
    /// Existing backups are evidence even if no private record survived.
    pub fn migration(&self) -> Result<Migration> {
        let copied = |file: RootFile| length(self.home, &file.backup());
        Ok(Migration {
            dashboard: copied(RootFile::Dashboard)?,
            icon: copied(RootFile::Icon)?,
            uninstaller: copied(RootFile::Uninstaller)?,
            settings: directory(self.home, SETTINGS_BACKUP)?,
        })
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct Migration {
    pub dashboard: Option<u64>,
    pub icon: Option<u64>,
    pub uninstaller: Option<u64>,
    pub settings: bool,
}
