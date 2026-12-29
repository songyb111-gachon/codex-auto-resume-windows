//! Bounded snapshot of one settings directory. Only the unpublished sibling
//! can be discarded. Never traverse a reparse point, even during cleanup.
use super::{Folder, Kind};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const SOURCE: &str = r"config\advanced";
const STAGE: &str = r"config\advanced.migrating.writing";
const BACKUP: &str = r"config\advanced.migrating";
const MAX_ITEMS: usize = 4096;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(PartialEq, Eq, Debug)]
struct Entry {
    relative: PathBuf,
    kind: Kind,
}

impl Folder {
    pub fn ensure_directory(&self, child: &Path) -> io::Result<()> {
        let _guard = self.parent(child)?;
        match self.inspect(child)? {
            Some(Kind::Directory) => Ok(()),
            None => fs::create_dir(self.path.join(child)),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    pub fn file_stamp(&self, child: &Path) -> io::Result<(u64, u64)> {
        use std::os::windows::fs::MetadataExt;
        let info = self.ordinary(child)?.metadata()?;
        Ok((info.last_write_time(), info.len()))
    }

    fn inventory(&self) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        let mut pending = vec![PathBuf::new()];
        let mut remaining = MAX_BYTES;
        while let Some(parent) = pending.pop() {
            self.visit(
                if parent.as_os_str().is_empty() {
                    None
                } else {
                    Some(&parent)
                },
                |name| {
                    let relative = parent.join(name);
                    if entries.len() >= MAX_ITEMS
                        || relative.components().count() > 32
                        || relative.as_os_str().len() > 4096
                    {
                        return Err(ErrorKind::InvalidData.into());
                    }
                    let kind = self.inspect(&relative)?.ok_or(ErrorKind::NotFound)?;
                    match kind {
                        Kind::Directory => pending.push(relative.clone()),
                        Kind::File(len) => {
                            remaining = remaining.checked_sub(len).ok_or(ErrorKind::InvalidData)?
                        }
                        Kind::Link => return Err(ErrorKind::InvalidData.into()),
                    }
                    entries.push(Entry { relative, kind });
                    Ok(true)
                },
            )?;
        }
        entries.sort_by(|a, b| a.relative.cmp(&b.relative));
        Ok(entries)
    }

    pub fn discard_settings_stage(&self) -> io::Result<()> {
        let stage = Path::new(STAGE);
        if self.inspect(stage)?.is_none() {
            return Ok(());
        }
        let _guard = self.parent(stage)?;
        let folder = Self::open(&self.path.join(stage))?;
        for entry in folder.inventory()?.into_iter().rev() {
            let child = &entry.relative;
            if entry.kind == Kind::Directory {
                let _pin = folder.parent(child)?;
                fs::remove_dir(folder.path.join(child))?;
            } else {
                folder.retire(child)?;
            }
        }
        let root = folder.path.clone();
        drop(folder);
        fs::remove_dir(root)
    }

    pub fn save_settings(&self) -> io::Result<()> {
        let source = Self::open(&self.path.join(SOURCE))?;
        if self.inspect(Path::new(BACKUP))?.is_some() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let items = source.inventory()?;
        let stage = self.path.join(STAGE);
        fs::create_dir(&stage)?;
        let target = Self::open(&stage)?;
        for item in &items {
            let child = &item.relative;
            let _guard = target.parent(child)?;
            let path = target.path.join(child);
            if let Kind::File(len) = item.kind {
                let (data, _) = source
                    .record(child, len as u32)?
                    .ok_or(ErrorKind::NotFound)?;
                if data.len() as u64 != len {
                    return Err(ErrorKind::InvalidData.into());
                }
                let mut file = fs::File::create_new(path)?;
                file.write_all(&data)?;
                file.sync_all()?;
            } else {
                fs::create_dir(path)?;
            }
        }
        if source.inventory()? != items || target.inventory()? != items {
            return Err(ErrorKind::InvalidData.into());
        }
        drop(target);
        crate::files::rename(&stage, &self.path.join(BACKUP))
    }
}
