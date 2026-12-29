//! Only two destinations can occur in a move journal. Reconstruct both
//! paths from the pinned home and a stamp. No path from JSON becomes a command.
use super::wire::*;
use super::{Fault, Records, Result, Store};
use car_machine::json::Value;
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
        format!("{}.old-{}", tree.name(), self.stamp.digits())
    }

    pub fn read(bytes: &[u8], home: &str) -> Result<Self> {
        let map = parse(bytes, LIMIT)?;
        version(&map)?;
        let copied = field(&map, "copied").map(boolean).transpose()?;
        if map.len() != 4 + usize::from(copied.is_some())
            || !word(&map, "home")?.eq_ignore_ascii_case(home)
        {
            return Err(Fault::Damaged);
        }
        let moved = array(&map, "moved")?;
        if !(1..=2).contains(&moved.len()) {
            return Err(Fault::Damaged);
        }
        let mut trees = Vec::new();
        let mut stamp = None;
        for entry in moved {
            let Value::Object(fields) = entry else {
                return Err(Fault::Damaged);
            };
            let tree = match word(fields, "name")? {
                "app" => Tree::App,
                "runtime" => Tree::Runtime,
                _ => return Err(Fault::Damaged),
            };
            let dest = word(fields, "target")?;
            if fields.len() != 3 || !dest.eq_ignore_ascii_case(&target(home, tree)) {
                return Err(Fault::Damaged);
            }
            let current = Stamp::parse(
                word(fields, "movedAside")?
                    .strip_prefix(dest)
                    .and_then(|s| s.strip_prefix(".old-"))
                    .ok_or(Fault::Damaged)?,
            )?;
            if stamp.replace(current).is_some_and(|old| old != current) {
                return Err(Fault::Damaged);
            }
            trees.push(tree);
        }
        let mut result = Self::new(
            stamp.ok_or(Fault::Damaged)?,
            &trees,
            word(&map, "written")?,
            false,
        )?;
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
