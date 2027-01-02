//! A pick is an inventory taken *before* conversion. A missing change
//! counter in a historical pick can never authorize replacing the database.
use super::wire::*;
use super::{Fault, Result, Store, legal};
use car_machine::{json, lax::Decode};
use std::collections::BTreeSet;

pub const PICK: &str = ".codex-auto-resume-pick.json";
pub const PICK_SCRIPT: &str = ".codex-auto-resume-pick-uninstaller.ps1";
pub(super) const LIMIT: u32 = 1024 * 1024;
const MAX_KEYS: usize = 4096;
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Backup {
    name: String,
    ticks: u64,
    size: u64,
}
impl Backup {
    pub fn new(name: &str, ticks: u64, size: u64) -> Result<Self> {
        let lower = name.to_ascii_lowercase();
        if !lower.starts_with("state.v")
            || !lower.contains("-backup-")
            || !lower.ends_with(".sqlite")
            || name.len() > 768
            || name.contains(['|', '\\', '/', ':', '"', '\0'])
            || name.chars().any(char::is_control)
        {
            return Err(Fault::Damaged);
        }
        Ok(Self {
            name: name.into(),
            ticks,
            size,
        })
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.name, self.ticks, self.size)
    }
    fn parse(value: &str) -> Result<Self> {
        let mut pieces = value.split('|');
        let mut part = || pieces.next().ok_or(Fault::Damaged);
        let name = part()?;
        let ticks = part()?.parse().map_err(|_| Fault::Damaged)?;
        let size = part()?.parse().map_err(|_| Fault::Damaged)?;
        let result = Self::new(name, ticks, size)?;
        if result.key() != value {
            return Err(Fault::Damaged);
        }
        Ok(result)
    }
    fn candidate(&self) -> bool {
        let Some(rest) = self.name.strip_prefix("state.v") else {
            return false;
        };
        let Some((version, stamp)) = rest.split_once("-backup-") else {
            return false;
        };
        matches!(version, "3" | "4" | "5" | "6")
            && stamp
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect::<String>()
                == "00000000T000000Z.sqlite"
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Pick {
    installed: String,
    stopped: bool,
    before: Vec<Backup>,
    form: Option<u8>,
    change: Option<u64>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Restore {
    Unchanged,
    KeepWithWarning,
    Eligible,
}

impl Pick {
    pub fn new(
        installed: &str,
        stopped: bool,
        before: Vec<Backup>,
        state: Option<(u8, u32)>,
    ) -> Result<Self> {
        if installed.is_empty()
            || !legal(installed)
            || installed.len() > 256
            || before.len() > MAX_KEYS
            || state.is_some_and(|(form, _)| !(1..=6).contains(&form))
        {
            return Err(Fault::Damaged);
        }
        let mut names = BTreeSet::new();
        for entry in &before {
            if !names.insert(entry.name.to_ascii_lowercase()) {
                return Err(Fault::Damaged);
            }
        }
        Ok(Self {
            installed: installed.into(),
            stopped,
            before,
            form: state.map(|(form, _)| form),
            change: state.map(|(_, v)| u64::from(v.wrapping_add(1))),
        })
    }
    pub fn installed(&self) -> &str {
        &self.installed
    }
    pub(super) fn without_state(&self) -> bool {
        self.form.is_none() && self.change.is_none()
    }
    pub fn before(&self) -> &[Backup] {
        &self.before
    }
    pub fn was_running(&self, installed: &str) -> bool {
        self.installed == installed && !self.stopped
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let (bytes, members) = input(bytes, LIMIT)?;
        let mut fields = json::from_slice_bounded(bytes, 5)
            .map_err(|_| Fault::Damaged)?
            .into_object()
            .map_err(|_| Fault::Damaged)?;
        let count = fields.len();
        let mut number = |key: &str| {
            fields
                .shift_remove(key)
                .map(|v| {
                    v.into_int()
                        .ok()
                        .and_then(|n| n.as_u64())
                        .ok_or(Fault::Damaged)
                })
                .transpose()
        };
        if let Some(v) = number("version")? {
            version(bytes, v)?;
            return Err(Fault::Damaged);
        }
        let form = number("form")?;
        if let Some(v @ 7..) = form {
            return Err(newer(bytes, v));
        }
        // Every accepted pick has a flat object and a list of strings.
        if count != members {
            return Err(Fault::Damaged);
        }
        let change = number("change")?;
        // beta.4 used unwrapped +1 and did not save the form.
        if form == Some(0)
            || (form.is_some() && change.is_none_or(|n| n > u64::from(u32::MAX)))
            || change.is_some_and(|n| n > 1 << 32)
            || fields.len() != 3
        {
            return Err(Fault::Damaged);
        }
        let before = fields
            .shift_remove("before")
            .and_then(|v| v.into_array().ok())
            .ok_or(Fault::Damaged)?;
        if before.len() > MAX_KEYS {
            return Err(Fault::Damaged);
        }
        let entries = before
            .iter()
            .map(|v| Backup::parse(&String::decode(v).ok_or(Fault::Damaged)?))
            .collect::<Result<_>>()?;
        let stopped = fields
            .shift_remove("stopped")
            .and_then(|v| bool::decode(&v))
            .ok_or(Fault::Damaged)?;
        let installed = fields
            .shift_remove("installed")
            .and_then(|v| String::decode(&v))
            .ok_or(Fault::Damaged)?;
        let mut result = Self::new(&installed, stopped, entries, None)?;
        result.form = form.map(|v| v as u8);
        result.change = change;
        Ok(result)
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        let mut out = format!(
            "{{\r\n    \"stopped\":  {},\r\n    \"before\":  [\r\n",
            self.stopped
        );
        for (index, entry) in self.before.iter().enumerate() {
            if index > 0 {
                out.push_str(",\r\n");
            }
            out.push_str("                   ");
            out.push_str(&quote(&entry.key()));
        }
        out.push_str("\r\n               ],\r\n");
        if let Some(form) = self.form {
            out.push_str(&format!("    \"form\":  {form},\r\n"));
        }
        if let Some(change) = self.change {
            out.push_str(&format!("    \"change\":  {change},\r\n"));
        }
        out.push_str(&format!("    \"installed\":  \"{}\"\r\n}}", self.installed));
        if out.len() > LIMIT as usize {
            return Err(Fault::Damaged);
        }
        Ok(out.into_bytes())
    }

    /// Supply a fresh, complete inventory of ordinary files under config.
    pub fn candidate<'a>(
        &self,
        installed: &str,
        now: &'a [Backup],
        form: u8,
    ) -> Result<Option<&'a Backup>> {
        if installed != self.installed {
            return Ok(None);
        }
        if now.len() > MAX_KEYS {
            return Err(Fault::Damaged);
        }
        let known: BTreeSet<_> = self.before.iter().map(Backup::key).collect();
        let candidate = now
            .iter()
            .filter(|b| b.candidate() && !known.contains(&b.key()))
            .max_by(|a, b| a.name.cmp(&b.name));
        if self.form == Some(6)
            && form != 6
            && candidate.is_none_or(|b| !b.name.starts_with("state.v6-"))
        {
            return Err(Fault::Damaged);
        }
        Ok(candidate)
    }

    /// Eligibility only. The engine still needs to hold the database guard,
    /// verify both headers and check sidecars again through replacement.
    pub fn restore(
        &self,
        installed: &str,
        now: &[Backup],
        form: u8,
        original: u8,
        counter: u32,
        sidecars: bool,
    ) -> Result<Restore> {
        if self.candidate(installed, now, form)?.is_none() || form >= original {
            return Ok(Restore::Unchanged);
        }
        if sidecars || self.change != Some(u64::from(counter)) {
            return Ok(Restore::KeepWithWarning);
        }
        Ok(Restore::Eligible)
    }
}

impl Store<'_> {
    pub fn pick(&self) -> Result<Option<Pick>> {
        self.home
            .read(PICK, LIMIT)?
            .map(|(bytes, _)| Pick::read(&bytes))
            .transpose()
    }
    /// Publish the optional script first. A script alone is never a pick.
    pub fn publish_pick(&self, value: &Pick, script: Option<&[u8]>) -> Result<()> {
        if self.pick()?.is_some() || (value.change.is_some() && value.form.is_none()) {
            return Err(Fault::Damaged);
        }
        let bytes = value.bytes()?;
        if let Some(script) = script {
            self.keep_script(PICK_SCRIPT, script)?;
        } else {
            self.home.retire(PICK_SCRIPT)?;
        }
        self.home.write(PICK, &bytes, false)?;
        Ok(())
    }
    pub fn retire_pick(&self) -> Result<()> {
        self.home.retire(PICK)?;
        self.home.retire(PICK_SCRIPT)
    }
}
