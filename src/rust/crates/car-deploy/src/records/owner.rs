//! Root provenance during removal and the two markers an older core
//! can remove during purge. Never mark a previously unmarked data folder.
use super::{Fault, Result, Store};
use crate::home::OWNER;
use car_platform::deployment::Kind;
use std::path::Path;

pub const MARK: &[u8] = concat!(
    "Created by codex-auto-resume. Deleting this file makes ",
    "`uninstall` skip this directory.\r\n"
)
.as_bytes();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surviving {
    Config,
    Logs,
}
impl Surviving {
    fn name(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Logs => "logs",
        }
    }
}

pub struct Marked {
    which: Surviving,
    folder: (String, u64),
    home: String,
}

impl Store<'_> {
    pub fn mark_root(&self) -> Result<()> {
        match self
            .home
            .inspect(Path::new(OWNER))
            .map_err(Fault::Unreadable)?
        {
            Some(Kind::File(_)) => Ok(()),
            None => self.home.write(OWNER, MARK, false).map(|_| ()),
            _ => Err(Fault::Damaged),
        }
    }
    pub fn remember_marker(&self, which: Surviving) -> Result<Option<Marked>> {
        let name = Path::new(which.name());
        if self
            .home
            .inspect(name)
            .map_err(Fault::Unreadable)?
            .is_none()
        {
            return Ok(None);
        }
        let folder = self.home.directory_id(name)?;
        match self
            .home
            .inspect(&name.join(OWNER))
            .map_err(Fault::Unreadable)?
        {
            Some(Kind::File(_)) => Ok(Some(Marked {
                which,
                folder,
                home: self.home.identity()?,
            })),
            None => Ok(None),
            _ => Err(Fault::Damaged),
        }
    }
    pub fn restore_marker(&self, prior: Marked) -> Result<()> {
        if prior.home != self.home.identity()? {
            return Err(Fault::Damaged);
        }
        self.home
            .remark(Path::new(prior.which.name()), &prior.folder)
    }
}
