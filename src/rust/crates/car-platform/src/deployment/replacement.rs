//! Operations on a pinned deployment folder. Every relative name goes through
//! the same component checks as a record. A move never merges directories.
use super::{Folder, Kind, OPEN, kind};
use crate::files::{regular_identity, rename};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Evidence {
    Folder(String, u64),
    File {
        identity: (u32, u64),
        born: u64,
        written: u64,
        size: u64,
    },
}

impl Evidence {
    pub fn directory(&self) -> bool {
        matches!(self, Self::Folder(..))
    }
}

fn require(matches: bool) -> io::Result<()> {
    if matches {
        Ok(())
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

impl Folder {
    /// A file with a second name is never a replacement target or copy source.
    pub fn evidence(&self, child: &Path) -> io::Result<Evidence> {
        let _guard = self.parent(child)?;
        let path = self.path.join(child);
        let file = super::attributes(&path)?;
        match kind(&file)? {
            Kind::Directory => {
                let (id, created) = self.child_folder(child)?.directory_id()?;
                Ok(Evidence::Folder(id, created))
            }
            Kind::File(size) => Ok(Evidence::File {
                identity: regular_identity(&path).ok_or(ErrorKind::InvalidData)?,
                born: file.metadata()?.creation_time(),
                written: file.metadata()?.last_write_time(),
                size,
            }),
            Kind::Link => Err(ErrorKind::InvalidData.into()),
        }
    }

    pub fn check_entry(&self, child: &Path, expected: &Evidence) -> io::Result<()> {
        require(self.evidence(child)? == *expected)
    }

    /// [`Self::check_entry`] of what was given its name just now. A name that was vacated a moment ago hands the next file
    /// of that name its creation time, so a file is known by its index, last write and length. Where nothing was renamed
    /// the creation time counts.
    pub fn check_moved(&self, child: &Path, expected: &Evidence) -> io::Result<()> {
        let mut moved = self.evidence(child)?;
        if let (Evidence::File { born, .. }, Evidence::File { born: prior, .. }) =
            (&mut moved, expected)
        {
            *born = *prior;
        }
        require(&moved == expected)
    }

    pub fn move_sibling(&self, name: &Path, aside: &Path, expected: &Evidence) -> io::Result<()> {
        require(name.parent() == aside.parent())?;
        let _guard = self.parent(name)?;
        if self.inspect(aside)?.is_some() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        super::patiently(|| {
            self.check_entry(name, expected)?;
            rename(&self.path.join(name), &self.path.join(aside))
        })?;
        self.check_moved(aside, expected)?;
        require(self.inspect(name)?.is_none())
    }

    pub fn create_folder(&self, name: &Path) -> io::Result<Self> {
        let _guard = self.parent(name)?;
        fs::create_dir(self.path.join(name))?;
        self.child_folder(name)
    }

    /// Include empty directories and hidden files. Bound both metadata and
    /// the amount of file data a malformed archive can ask setup to copy.
    pub fn members(&self) -> io::Result<Vec<(PathBuf, Evidence)>> {
        let mut entries = Vec::new();
        let mut pending = vec![PathBuf::new()];
        let mut bytes = 4_u64 * 1024 * 1024 * 1024;
        let mut names = 8_usize * 1024 * 1024;
        while let Some(parent) = pending.pop() {
            let relative = (!parent.as_os_str().is_empty()).then_some(parent.as_path());
            let start = pending.len();
            self.visit(relative, |name| {
                let child = parent.join(name);
                require(entries.len() < 65_536 && child.components().count() <= 64)?;
                names = names
                    .checked_sub(child.as_os_str().len())
                    .ok_or(ErrorKind::InvalidData)?;
                let proof = self.evidence(&child)?;
                match proof {
                    Evidence::Folder(..) => pending.push(child.clone()),
                    Evidence::File { size, .. } => {
                        bytes = bytes.checked_sub(size).ok_or(ErrorKind::InvalidData)?;
                    }
                }
                entries.push((child, proof));
                Ok(true)
            })?;
            pending[start..].reverse();
        }
        Ok(entries)
    }

    /// Bind a release to its file names, lengths and contents across a move.
    /// Use fixed-size chunks so no single file has to fit in memory.
    pub fn tree_manifest(&self, exclude: Option<&Path>) -> io::Result<[u8; 32]> {
        use car_machine::hash::sha256;
        let mut members = self.members()?;
        members.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut inventory = Vec::new();
        let mut buffer = vec![0; 128 * 1024];
        for (name, proof) in members {
            if Some(name.as_path()) == exclude {
                require(matches!(proof, Evidence::File { size: 0, .. }))?;
                continue;
            }
            let mut entry = name.as_os_str().as_encoded_bytes().to_vec();
            entry.push(0);
            if let Evidence::File { size, .. } = proof {
                let mut file = self.ordinary(&name)?;
                self.check_entry(&name, &proof)?;
                entry.extend(size.to_le_bytes());
                let mut left = size;
                while left > 0 {
                    let count = left.min(buffer.len() as u64) as usize;
                    file.read_exact(&mut buffer[..count])?;
                    entry.extend(sha256(&buffer[..count]));
                    left -= count as u64;
                }
            }
            self.check_entry(&name, &proof)?;
            inventory.extend(sha256(&entry));
        }
        Ok(sha256(&inventory))
    }

    /// New trees use create-new exclusively. The root replacements are the
    /// only overwrites. Check the existing file while it is held, before truncating.
    pub fn copy_member(
        &self,
        source: &Self,
        child: &Path,
        expected: &Evidence,
        overwrite: Option<&Evidence>,
    ) -> io::Result<Evidence> {
        let Evidence::File { size, .. } = *expected else {
            return Err(ErrorKind::InvalidInput.into());
        };
        let _from = source.parent(child)?;
        let _to = self.parent(child)?;
        let mut original = source.ordinary(child)?;
        source.check_entry(child, expected)?;
        let mut target = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(super::FILE_SHARE_READ.0)
            .custom_flags(OPEN)
            .create_new(overwrite.is_none())
            .open(self.path.join(child))?;
        require(matches!(kind(&target)?, Kind::File(_)))?;
        if let Some(old) = overwrite {
            self.check_entry(child, old)?;
            target.set_len(0)?;
        }
        let n = io::copy(&mut Read::by_ref(&mut original).take(size), &mut target)?;
        require(n == size)?;
        target.sync_all()?;
        let identity = regular_identity(&self.path.join(child)).ok_or(ErrorKind::InvalidData)?;
        drop(target);
        // Reopen without write or delete sharing. Recheck both names after
        // comparing, including the file id across the close/reopen interval.
        let mut copy = self.ordinary(child)?;
        original.rewind()?;
        equal(&mut original, &mut copy, size)?;
        source.check_entry(child, expected)?;
        let proof = self.evidence(child)?;
        require(matches!(proof,Evidence::File{identity:id,size:len,..}
            if id == identity && len == size))?;
        Ok(proof)
    }

    /// Never recurse by name. The caller supplies the recorded identity
    /// of an ordinary file or an already emptied directory.
    pub fn retire_member(&self, child: &Path, expected: &Evidence) -> io::Result<()> {
        let _guard = self.parent(child)?;
        self.check_entry(child, expected)?;
        if let Evidence::File { identity, born, .. } = expected {
            crate::setup::retire_matching(&self.path.join(child), None, Some((*identity, *born)))?;
        } else {
            fs::remove_dir(self.path.join(child))?;
        }
        require(self.inspect(child)?.is_none())
    }
}

fn equal(a: &mut impl Read, b: &mut File, mut left: u64) -> io::Result<()> {
    let mut first = [0; 16384];
    let mut second = [0; 16384];
    while left > 0 {
        let n = left.min(first.len() as u64) as usize;
        a.read_exact(&mut first[..n])?;
        b.read_exact(&mut second[..n])?;
        require(first[..n] == second[..n])?;
        left -= n as u64;
    }
    require(a.read(&mut first)? == 0 && b.read(&mut second)? == 0)
}

impl Folder {
    /// Check a possibly interrupted copy without materialising a whole member.
    pub fn check_copy_prefix(
        &self,
        src: &Folder,
        name: &Path,
        expected: &Evidence,
    ) -> io::Result<()> {
        let from = src.ordinary(name)?;
        let mut to = self.ordinary(name)?;
        self.check_entry(name, expected)?;
        let size = to.metadata()?.len();
        require(size <= from.metadata()?.len())?;
        equal(&mut from.take(size), &mut to, size)?;
        self.check_entry(name, expected)
    }

    pub fn restore_backup(
        &self,
        copy: &Path,
        dest: &Path,
        saved: &Evidence,
        current: Option<&Evidence>,
    ) -> io::Result<()> {
        require(!saved.directory() && copy.parent() == dest.parent())?;
        let _pin = self.parent(dest)?;
        self.check_entry(copy, saved)?;
        if let Some(now) = current {
            require(!now.directory())?;
            self.check_entry(dest, now)?;
            crate::files::replace(&self.path.join(copy), &self.path.join(dest))?;
        } else {
            rename(&self.path.join(copy), &self.path.join(dest))?;
        }
        self.check_moved(dest, saved)?;
        require(self.inspect(copy)?.is_none())
    }
}

impl Folder {
    /// Keep the database closed to writers and the backup closed to writers
    /// and renames. Recheck the pick and its sidecars under those handles.
    pub fn restore_history(
        &self,
        backup: &Path,
        state: &Path,
        original: &Evidence,
        current: &Evidence,
        readable: impl Fn(&Path) -> bool,
        eligible: impl Fn() -> bool,
    ) -> io::Result<()> {
        use windows::Win32::Storage::FileSystem::FILE_SHARE_DELETE;
        let _pin = self.parent(state)?;
        require(state.parent() == backup.parent())?;
        let mut source = self.ordinary(backup)?;
        let held = OpenOptions::new()
            .read(true)
            .share_mode(super::FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
            .custom_flags(OPEN)
            .open(self.path.join(state))?;
        require(matches!(kind(&held)?, Kind::File(_)))?;
        self.check_entry(backup, original)?;
        self.check_entry(state, current)?;
        require(eligible() && readable(&self.path.join(backup)))?;
        let size = source.metadata()?.len();
        require(size <= 4 * 1024 * 1024 * 1024_u64)?;
        // An abandoned copy may be torn at any byte. Never use it as input.
        // Exclude a live writer, but leave the occupant where it was found.
        let legacy = state.with_extension("sqlite.writing");
        let _legacy = self
            .inspect(&legacy)?
            .map(|_| self.ordinary(&legacy))
            .transpose()?;
        let token = crate::random::token_hex(16).map_err(|_| ErrorKind::Other)?;
        let sibling = state.with_extension(format!("sqlite.restore-{token}"));
        let previous = state.with_extension(format!("sqlite.displaced-{token}"));
        let mut stage = self.temporary(&sibling)?;
        stage.dest = self.path.join(state);
        #[cfg(test)]
        tests::space("copy")?;
        let copied = io::copy(&mut Read::by_ref(&mut source).take(size), &mut stage.file)?;
        require(copied == size)?;
        #[cfg(test)]
        tests::space("flush")?;
        stage.file.sync_all()?;
        drop(stage.file);
        let leaf = stage
            .cleanup
            .path
            .file_name()
            .ok_or(ErrorKind::InvalidData)?;
        let staged = Path::new(leaf);
        let mut written = stage.parent.ordinary(staged)?;
        require(crate::files::open_identity(&written) == stage.cleanup.identity)?;
        source.rewind()?;
        equal(&mut source, &mut written, size)?;
        drop(written);
        self.check_entry(backup, original)?;
        self.check_entry(state, current)?;
        require(eligible() && regular_identity(&stage.cleanup.path) == stage.cleanup.identity)?;
        // Unlike ordinary record moves, the destination must stay open to
        // exclude writers. std retries with FileRenameInfoEx on Windows.
        let length = held.metadata()?.len();
        require(length <= 4 * 1024 * 1024 * 1024_u64)?;
        // Clean up a failed copy even on a full disk. After a successful
        // replacement keep this file until the new database reopens.
        let mut displaced;
        let mut saved = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(self.path.join(&previous))?;
        let id = crate::files::open_identity(&saved).ok_or(ErrorKind::InvalidData)?;
        displaced = super::Unpublished {
            path: self.path.join(&previous),
            identity: Some(id),
            born: saved.metadata()?.creation_time(),
        };
        let mut current_file = &held;
        require(io::copy(&mut current_file, &mut saved)? == length)?;
        #[cfg(test)]
        tests::space("displaced")?;
        saved.sync_all()?;
        drop(saved);
        let saved = self.ordinary(&previous)?;
        require(
            crate::files::open_identity(&saved) == displaced.identity
                && saved.metadata()?.creation_time() == displaced.born,
        )?;
        let saved_id = self.evidence(&previous)?;
        self.check_entry(state, current)?;
        require(eligible() && regular_identity(&stage.cleanup.path) == stage.cleanup.identity)?;
        require(
            super::attributes(&stage.cleanup.path)?
                .metadata()?
                .creation_time()
                == stage.cleanup.born,
        )?;
        #[cfg(test)]
        tests::space("rename")?;
        std::fs::rename(&stage.cleanup.path, &stage.dest)?;
        displaced.identity = None;
        #[cfg(test)]
        tests::space("installed")?;
        let id = stage.cleanup.identity.take();
        // The displaced database is still open under the writer guard.
        // Keep a durable copy as well until the new database has reopened.
        require(regular_identity(&stage.dest) == id && readable(&stage.dest))?;
        drop(held);
        drop(saved);
        self.retire_member(&previous, &saved_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static FULL: Cell<&'static str> = const { Cell::new("") };
    }
    pub(super) fn space(step: &str) -> io::Result<()> {
        if std::env::var("CAR_TEST_HISTORY_CUT").as_deref() == Ok(step) {
            std::process::exit(82);
        }
        if FULL.get() == step {
            FULL.set("");
            return Err(io::Error::from_raw_os_error(112));
        }
        Ok(())
    }

    fn scratch(test: impl FnOnce(&Folder)) {
        let dir = std::env::temp_dir().join(crate::random::token_hex(12).unwrap());
        fs::create_dir(&dir).unwrap();
        test(&Folder::open(&dir).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn same_file_number_with_a_different_birth_is_preserved() {
        scratch(|home| {
            let mut temp = home.temporary(Path::new("note")).unwrap();
            let path = temp.cleanup.path.clone();
            temp.cleanup.born ^= 1;
            drop(temp);
            assert!(path.exists());
        });
    }

    /// Another program that has just opened what was written shares everything but a rename over it or of its folder.
    fn read_for_a_moment(path: PathBuf) -> std::thread::JoinHandle<()> {
        let held = OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(path)
            .unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        })
    }

    #[test]
    fn a_record_another_program_reads_for_a_moment_is_still_replaced() {
        scratch(|home| {
            let note = Path::new("note");
            home.publish(note, b"before", false).unwrap();
            let reader = read_for_a_moment(home.path.join(note));
            home.publish(note, b"after", true).unwrap();
            reader.join().unwrap();
            assert_eq!(fs::read(home.path.join(note)).unwrap(), b"after");
        });
    }

    #[test]
    fn a_folder_another_program_reads_in_for_a_moment_still_moves() {
        scratch(|home| {
            let (from, to) = (Path::new("app"), Path::new("app.old"));
            fs::create_dir(home.path.join(from)).unwrap();
            fs::write(home.path.join("app").join("part"), "whole").unwrap();
            let proof = home.evidence(from).unwrap();
            let reader = read_for_a_moment(home.path.join("app").join("part"));
            home.move_sibling(from, to, &proof).unwrap();
            reader.join().unwrap();
            assert_eq!(
                fs::read(home.path.join("app.old").join("part")).unwrap(),
                b"whole"
            );
        });
    }

    /// Windows keeps the creation time of a name for some seconds after it is vacated, for the next file of that name.
    #[test]
    fn a_copy_goes_back_where_a_file_of_that_name_went_a_moment_ago() {
        scratch(|home| {
            let (copy, kept) = (Path::new("kept.ps1.previous"), Path::new("kept.ps1"));
            for occupied in [false, true] {
                fs::write(home.path.join(kept), "before").unwrap();
                std::thread::sleep(std::time::Duration::from_millis(50));
                fs::write(home.path.join(copy), "the copy").unwrap();
                fs::remove_file(home.path.join(kept)).unwrap();
                if occupied {
                    fs::write(home.path.join(kept), "after").unwrap();
                }
                let saved = home.evidence(copy).unwrap();
                let now = occupied.then(|| home.evidence(kept).unwrap());
                home.restore_backup(copy, kept, &saved, now.as_ref())
                    .unwrap();
                assert_eq!(fs::read(home.path.join(kept)).unwrap(), b"the copy");
                fs::write(home.path.join(copy), "aside").unwrap();
                fs::remove_file(home.path.join(copy)).unwrap();
                home.move_sibling(kept, copy, &home.evidence(kept).unwrap())
                    .unwrap();
                fs::remove_file(home.path.join(copy)).unwrap();
            }
        });
    }

    #[test]
    fn full_disk_leaves_history_and_can_retry_beside_abandoned_stages() {
        scratch(|home| {
            let backup = Path::new("backup.sqlite");
            let state = Path::new("state.sqlite");
            let current = home.path.join(state);
            let prior = home.path.join(backup);
            let foreign = home.path.join("state.sqlite.restore-0.writing");
            fs::write(&foreign, "foreign").unwrap();
            fs::write(&current, "reduced").unwrap();
            fs::write(&prior, "complete").unwrap();
            let copy = home.evidence(backup).unwrap();
            let original = home.evidence(state).unwrap();
            let restore =
                || home.restore_history(backup, state, &copy, &original, |_| true, || true);
            for step in ["copy", "flush", "displaced", "rename"] {
                FULL.set(step);
                assert_eq!(restore().unwrap_err().raw_os_error(), Some(112));
                assert_eq!(fs::read(&current).unwrap(), b"reduced");
                assert_eq!(fs::read(&prior).unwrap(), b"complete");
                assert_eq!(fs::read_dir(&home.path).unwrap().count(), 3);
            }
            restore().unwrap();
            assert_eq!(fs::read(current).unwrap(), b"complete");
            assert_eq!(fs::read(foreign).unwrap(), b"foreign");
        });
    }

    #[test]
    fn failed_reopen_retains_displaced_history() {
        scratch(|home| {
            let backup = Path::new("backup.sqlite");
            let state = Path::new("state.sqlite");
            fs::write(home.path.join(state), "reduced").unwrap();
            fs::write(home.path.join(backup), "complete").unwrap();
            let result = home.restore_history(
                backup,
                state,
                &home.evidence(backup).unwrap(),
                &home.evidence(state).unwrap(),
                |path| path.ends_with(backup),
                || true,
            );
            assert!(result.is_err());
            let mut files = fs::read_dir(&home.path)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| {
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("state.sqlite.displaced-")
                });
            let saved = files.next().unwrap();
            assert!(files.next().is_none());
            assert_eq!(fs::read(saved).unwrap(), b"reduced");
        });
    }

    const CHILD: &str = "CAR_TEST_HISTORY_FOLDER";
    #[test]
    fn restoration_child() {
        let Ok(name) = std::env::var(CHILD) else {
            return;
        };
        assert!(name.len() == 24 && name.bytes().all(|b| b.is_ascii_hexdigit()));
        let home = Folder::open(&std::env::temp_dir().join(name)).unwrap();
        let state = Path::new("state.sqlite");
        let backup = Path::new("backup.sqlite");
        assert_eq!(fs::read(home.path.join(backup)).unwrap(), b"complete");
        assert_eq!(fs::read(home.path.join(state)).unwrap(), b"reduced");
        home.restore_history(
            backup,
            state,
            &home.evidence(backup).unwrap(),
            &home.evidence(state).unwrap(),
            |_| true,
            || true,
        )
        .unwrap();
    }

    #[test]
    fn power_loss_never_uses_up_the_last_slot() {
        use crate::spawn::{Spawn, Stream, SystemStarter};
        scratch(|home| {
            let state = home.path.join("state.sqlite");
            fs::write(&state, "reduced").unwrap();
            fs::write(home.path.join("backup.sqlite"), "complete").unwrap();
            for i in 0..11 {
                let step = match i {
                    0..=4 => "copy",
                    5..=8 => "rename",
                    9 => "installed",
                    _ => "done",
                };
                let mut env: Vec<_> = std::env::vars_os().collect();
                env.push((CHILD.into(), home.path.file_name().unwrap().into()));
                env.push(("CAR_TEST_HISTORY_CUT".into(), step.into()));
                let child = Spawn::new([
                    std::env::current_exe().unwrap().to_str().unwrap(),
                    "deployment::replacement::tests::restoration_child",
                    "--exact",
                ])
                .with_env(env)
                .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
                let status = SystemStarter
                    .start_listed(&child)
                    .unwrap()
                    .wait_with_output()
                    .unwrap();
                assert_eq!(
                    status.status.code(),
                    Some(if i == 10 { 0 } else { 82 }),
                    "cut {i}: {status:?}"
                );
                if i == 9 {
                    assert_eq!(fs::read(&state).unwrap(), b"complete");
                    fs::write(&state, "reduced").unwrap();
                }
            }
            assert_eq!(fs::read(state).unwrap(), b"complete");
            assert_eq!(fs::read_dir(&home.path).unwrap().count(), 16);
        });
    }

    #[test]
    fn earlier_retained_material_cannot_exhaust_preservation() {
        scratch(|home| {
            for i in 0..12 {
                fs::write(home.path.join("note.writing"), [i]).unwrap();
                home.preserve(Path::new("note.writing")).unwrap();
            }
            let mut bytes: Vec<_> = fs::read_dir(&home.path)
                .unwrap()
                .map(|e| fs::read(e.unwrap().path()).unwrap()[0])
                .collect();
            bytes.sort();
            assert_eq!(bytes, (0..12).collect::<Vec<_>>());
        });
    }
}
