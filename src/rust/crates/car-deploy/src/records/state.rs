//! Only the header is observed. Deciding to replace a database still
//! requires the engine to guard it and recheck the result under that guard.
use super::pick::{Backup, Pick, Restore};
use super::{Fault, Result, Store};
use car_platform::deployment::Kind;
use std::path::Path;

const STATE: &str = r"config\state.sqlite";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub form: u8,
    pub change: Option<u32>,
}
impl Header {
    /// Get-StateForm checks the completion marker and exact page count
    /// for the form-six backup made by the outgoing writer.
    pub fn read(bytes: &[u8], length: u64, six: bool) -> Result<Self> {
        if bytes.len() < 64 || !bytes.starts_with(b"SQLite format 3") || length < bytes.len() as u64
        {
            return Err(Fault::Damaged);
        }
        let word =
            |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
        let form = word(60);
        if form > 6 {
            return Err(Fault::Newer(u64::from(form)));
        }
        if six {
            let size = match u16::from_be_bytes([bytes[16], bytes[17]]) {
                1 => 65536,
                other => u64::from(other),
            };
            if bytes.len() < 72
                || form != 6
                || bytes[68..72] != [67, 65, 6, 5]
                || u64::from(word(28)) * size != length
            {
                return Err(Fault::Damaged);
            }
        }
        let change = (bytes[18..20] == [1, 1]).then(|| word(24));
        Ok(Self {
            form: form as u8,
            change,
        })
    }
}

impl Store<'_> {
    fn state_header(&self, name: &str, six: bool) -> Result<Header> {
        let (bytes, size) = self.home.prefix(Path::new(name))?;
        Header::read(&bytes, size, six)
    }
    pub fn prepare_pick(&self, version: &str, stopped: bool, from_six: bool) -> Result<Pick> {
        let before = self.state_backups()?;
        let observed = match self
            .home
            .inspect(Path::new(STATE))
            .map_err(Fault::Unreadable)?
        {
            None if !from_six => None,
            Some(Kind::File(_)) => {
                let header = self.state_header(STATE, false)?;
                if from_six && header.form != 6 {
                    return Err(Fault::Damaged);
                }
                Some((header.form, header.change.ok_or(Fault::Damaged)?))
            }
            _ => return Err(Fault::Damaged),
        };
        Pick::new(version, stopped, before, observed)
    }

    /// A stale pick cannot authorize recovery against another installation.
    pub fn review_pick(&self, version: &str) -> Result<Option<(Backup, Restore)>> {
        let Some(pick) = self.pick()?.filter(|p| p.installed() == version) else {
            return Ok(None);
        };
        let now = self.state_backups()?;
        // A pick made before the first database exists can have nothing
        // to restore. A vanished database or a new backup is different.
        if pick.without_state()
            && now == pick.before()
            && self
                .home
                .inspect(Path::new(STATE))
                .map_err(Fault::Unreadable)?
                .is_none()
        {
            return Ok(None);
        }
        let current = self.state_header(STATE, false)?;
        let Some(copy) = pick.candidate(version, &now, current.form)? else {
            return Ok(None);
        };
        let name = copy.name();
        let original =
            self.state_header(&format!(r"config\{name}"), name.starts_with("state.v6-"))?;
        if current.form >= original.form {
            return Ok(Some((copy.clone(), Restore::Unchanged)));
        }
        let mut writing = false;
        for suffix in ["-wal", "-journal"] {
            let path = format!("{STATE}{suffix}");
            writing |= self
                .home
                .inspect(Path::new(&path))
                .map_err(Fault::Unreadable)?
                .is_some();
        }
        let outcome = pick.restore(
            version,
            &now,
            current.form,
            original.form,
            current.change.ok_or(Fault::Damaged)?,
            writing,
        )?;
        Ok(Some((copy.clone(), outcome)))
    }
}
