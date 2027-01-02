//! Only two destinations can occur in a move journal. Reconstruct both
//! paths from the pinned home and a stamp. No path from JSON becomes a command.
use super::wire::*;
use super::{Fault, Records, Result, Store};
use car_machine::{json, lax::Decode};
use car_platform::deployment::Kind;
use std::path::Path;

pub const JOURNAL: &str = ".codex-auto-resume-install-journal.json";
const LIMIT: u32 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tree {
    App,
    Runtime,
}
impl Tree {
    pub fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Runtime => "runtime",
        }
    }
    /// Its name while the version in it is being replaced.
    pub(crate) fn aside(self, stamp: Stamp) -> String {
        format!("{}.old-{}", self.name(), stamp.digits())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stamp([u8; 14]);
impl Stamp {
    pub fn parse(value: &str) -> Result<Self> {
        if !value.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Fault::Damaged);
        }
        Ok(Self(
            value.as_bytes().try_into().map_err(|_| Fault::Damaged)?,
        ))
    }
    pub fn digits(&self) -> &str {
        std::str::from_utf8(&self.0).expect("decimal stamp")
    }
    /// This one and the hundred numbers below it: a name that is taken has a neighbour that is not.
    pub(crate) fn neighbours(self) -> impl Iterator<Item = Self> {
        let number: u64 = self.digits().parse().unwrap_or_default();
        (0..100).filter_map(move |n| Self::parse(&format!("{:014}", number.checked_sub(n)?)).ok())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Journal {
    stamp: Stamp,
    trees: Vec<Tree>,
    written: String,
    copied: Option<bool>,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Recovery {
    NoAside,
    Restore,
    ReplacePartial,
    PreserveBoth,
}

fn time_ok(value: &str) -> bool {
    let shape: String = value
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    matches!(
        shape.as_str(),
        "0000-00-00T00:00:00+00:00"
            | "0000-00-00T00:00:00-00:00"
            | "0000-00-00T00:00:00Z"
            | "0000-00-00T00:00:00"
    )
}
fn target(home: &str, tree: Tree) -> String {
    format!("{}\\{}", home.trim_end_matches('\\'), tree.name())
}
/// One folder in two spellings: another letter case, the long form of a path, or a short name in it (`RUNNER~1`).
fn same(left: &str, right: &str) -> bool {
    let plain = |path: &str| {
        let path = path.strip_prefix(r"\\?\").map_or_else(
            || path.to_owned(),
            |rest| match rest.strip_prefix(r"UNC\") {
                Some(share) => format!(r"\\{share}"),
                None => rest.to_owned(),
            },
        );
        car_platform::paths::normcase(path.trim_end_matches('\\'))
    };
    let whole = |path: &str| {
        car_platform::setup::long_path(Path::new(path))
            .and_then(|long| long.to_str().map(plain))
            .unwrap_or_else(|| plain(path))
    };
    plain(left) == plain(right)
        || ([left, right].iter().any(|path| path.contains('~')) && whole(left) == whole(right))
}
impl Journal {
    pub fn new(stamp: Stamp, trees: &[Tree], written: &str, copied: bool) -> Result<Self> {
        if !matches!(
            trees,
            [_] | [Tree::App, Tree::Runtime] | [Tree::Runtime, Tree::App]
        ) || !time_ok(written)
        {
            return Err(Fault::Damaged);
        }
        Ok(Self {
            stamp,
            trees: trees.into(),
            written: written.into(),
            copied: Some(copied),
        })
    }
    pub fn trees(&self) -> &[Tree] {
        &self.trees
    }
    pub fn copied(&self) -> Option<bool> {
        self.copied
    }
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }
    pub fn aside(&self, tree: Tree) -> String {
        tree.aside(self.stamp)
    }

    /// The same journal for this home, where the name of another folder stands in it.
    pub(crate) fn rebased(bytes: &[u8], here: &str) -> Result<Option<Vec<u8>>> {
        if !Self::previous_root(bytes, here)? {
            return Ok(None);
        }
        let mut journal = Self::read(bytes, &Self::root_of(bytes)?)?;
        // An old journal without this word was only ever about a finished copy.
        journal.copied.get_or_insert(true);
        journal.bytes(here).map(Some)
    }

    pub(crate) fn previous_root(bytes: &[u8], here: &str) -> Result<bool> {
        let old = Self::root_of(bytes)?;
        Self::read(bytes, &old)?;
        Ok(!same(&old, here))
    }
    fn root_of(bytes: &[u8]) -> Result<String> {
        let (body, _) = input(bytes, LIMIT)?;
        json::from_slice_bounded(body, 5)
            .map_err(|_| Fault::Damaged)?
            .into_object()
            .map_err(|_| Fault::Damaged)?
            .shift_remove("home")
            .and_then(|v| String::decode(&v))
            .ok_or(Fault::Damaged)
    }
    pub fn read(bytes: &[u8], home: &str) -> Result<Self> {
        let (bytes, members) = input(bytes, LIMIT)?;
        let mut fields = json::from_slice_bounded(bytes, 5)
            .map_err(|_| Fault::Damaged)?
            .into_object()
            .map_err(|_| Fault::Damaged)?;
        let count = fields.len();
        let mut take = |key: &str| fields.shift_remove(key);
        version(
            bytes,
            take("version")
                .and_then(|v| v.into_int().ok()?.as_u64())
                .ok_or(Fault::Damaged)?,
        )?;
        let copied = take("copied")
            .map(|v| bool::decode(&v).ok_or(Fault::Damaged))
            .transpose()?;
        let root = take("home")
            .and_then(|v| String::decode(&v))
            .ok_or(Fault::Damaged)?;
        let written = take("written")
            .and_then(|v| String::decode(&v))
            .ok_or(Fault::Damaged)?;
        let moved = take("moved")
            .and_then(|v| v.into_array().ok())
            .ok_or(Fault::Damaged)?;
        if !fields.is_empty()
            || !same(&root, home)
            || !(1..=2).contains(&moved.len())
            || members != count + 3 * moved.len()
        {
            return Err(Fault::Damaged);
        }
        let mut trees = Vec::new();
        let mut stamp = None;
        for entry in moved {
            let mut fields = entry.into_object().map_err(|_| Fault::Damaged)?;
            let mut word = |key: &str| {
                fields
                    .shift_remove(key)
                    .and_then(|v| String::decode(&v))
                    .ok_or(Fault::Damaged)
            };
            let tree = match word("name")?.as_str() {
                "app" => Tree::App,
                "runtime" => Tree::Runtime,
                _ => return Err(Fault::Damaged),
            };
            let dest = word("target")?;
            let aside = word("movedAside")?;
            // The installers before this one took the folder as it was given to them and named the home in full.
            let of_the_home = dest.rsplit_once('\\').is_some_and(|(parent, name)| {
                name.eq_ignore_ascii_case(tree.name()) && same(parent, &root)
            });
            if !fields.is_empty() || !of_the_home {
                return Err(Fault::Damaged);
            }
            let current = Stamp::parse(
                aside
                    .strip_prefix(&dest)
                    .and_then(|s| s.strip_prefix(".old-"))
                    .ok_or(Fault::Damaged)?,
            )?;
            if stamp.replace(current).is_some_and(|old| old != current) {
                return Err(Fault::Damaged);
            }
            trees.push(tree);
        }
        let mut result = Self::new(stamp.ok_or(Fault::Damaged)?, &trees, &written, false)?;
        result.copied = copied;
        Ok(result)
    }

    pub fn bytes(&self, home: &str) -> Result<Vec<u8>> {
        // Only newly planned or copied journals are published. Never turn
        // absence into an instruction to clear an existing target.
        let copied = self.copied.ok_or(Fault::Damaged)?;
        let mut entries = Vec::new();
        for &tree in &self.trees {
            let dest = target(home, tree);
            let aside = quote(&format!("{dest}.old-{}", self.stamp.digits()));
            let name = tree.name();
            let path = quote(&dest);
            entries.push(format!(
                concat!(
                    "                  {{\r\n",
                    "                      \"movedAside\":  {},\r\n",
                    "                      \"name\":  \"{}\",\r\n",
                    "                      \"target\":  {}\r\n",
                    "                  }}"
                ),
                aside, name, path
            ));
        }
        let bytes = format!(
            concat!(
                "\u{feff}{{\r\n    \"copied\":  {},\r\n    \"moved\":  [\r\n{}\r\n",
                "              ],\r\n    \"written\":  \"{}\",\r\n",
                "    \"version\":  1,\r\n    \"home\":  {}\r\n}}\r\n"
            ),
            copied,
            entries.join(",\r\n"),
            self.written,
            quote(home)
        )
        .into_bytes();
        if bytes.len() > LIMIT as usize {
            return Err(Fault::Damaged);
        }
        Ok(bytes)
    }

    /// Re-observe both names. Failure to restore leaves the claim in force.
    pub fn recovery(&self, home: &dyn Records, tree: Tree) -> Result<Recovery> {
        if !self.trees.contains(&tree) {
            return Err(Fault::Damaged);
        }
        let directory =
            |name: &str| match home.inspect(Path::new(name)).map_err(Fault::Unreadable)? {
                Some(Kind::Directory) => Ok(true),
                None => Ok(false),
                _ => Err(Fault::Damaged),
            };
        Ok(
            match (directory(tree.name())?, directory(&self.aside(tree))?) {
                (_, false) => Recovery::NoAside,
                (false, true) => Recovery::Restore,
                (true, true) if self.copied == Some(false) => Recovery::ReplacePartial,
                (true, true) => Recovery::PreserveBoth,
            },
        )
    }
}

impl Store<'_> {
    fn root(&self) -> Result<&str> {
        self.home.root().to_str().ok_or(Fault::Damaged)
    }
    pub fn journal(&self) -> Result<Option<Journal>> {
        self.home
            .read(JOURNAL, LIMIT)?
            .map(|(bytes, _)| Journal::read(&bytes, self.root()?))
            .transpose()
    }
    pub fn publish_journal(&self, journal: &Journal) -> Result<()> {
        let previous = self.journal()?;
        if let Some(old) = &previous
            && (old.copied != Some(false)
                || journal.copied != Some(true)
                || old.stamp != journal.stamp
                || old.trees != journal.trees)
        {
            return Err(Fault::Damaged);
        }
        if journal.copied == Some(true) && previous.is_none() {
            return Err(Fault::Damaged);
        }
        self.home
            .write(JOURNAL, &journal.bytes(self.root()?)?, previous.is_some())?;
        Ok(())
    }
}
