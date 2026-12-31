//! Get-InstallationHolder and the strict interrupted-uninstall question.
use super::*;
use crate::output::{Line, Location, Message, Name};
use std::time::{Duration, Instant};

pub trait Wait {
    fn now(&self) -> Duration;
    fn pause(&self, delay: Duration);
}

pub struct Timer(Instant);
impl Default for Timer {
    fn default() -> Self {
        Self(Instant::now())
    }
}
impl Wait for Timer {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
    fn pause(&self, delay: Duration) {
        std::thread::sleep(delay);
    }
}

pub struct Installation<'a> {
    pub proof: &'a VerifiedHome<'a>,
    pub catalog: &'a dyn Catalog,
    pub search: Search<'a>,
    pub clock: &'a dyn Wait,
}
impl Installation<'_> {
    pub(crate) fn scan(&self) -> Answer<Observation<'_>> {
        observe(self.proof, self.catalog, self.search)
    }

    /// For a question that is asked once. A program on its way out has no image to tell for a moment: one that bears
    /// a name of ours is looked at again, for two seconds at most. What still hides then hides.
    pub(crate) fn settled(&self) -> Answer<Observation<'_>> {
        for _ in 0..20 {
            let seen = self.scan()?;
            if !seen.hides() {
                return Ok(seen);
            }
            self.clock.pause(Duration::from_millis(100));
        }
        self.scan()
    }

    /// No engine available on this removal route. Even a candidate, or
    /// an unreadable watcher path, prevents authority to finish removal.
    pub fn confirmed_stopped(&self) -> Answer<bool> {
        let scan = self.scan()?;
        if scan
            .rows
            .iter()
            .any(|r| r.possible_watcher() && r.image.is_none())
        {
            return Err(Unreadable::Denied);
        }
        Ok(!scan.rows.iter().any(|r| r.host || r.runtime))
    }

    /// A diagnostic is never a process handle. Keep the spelling supplied
    /// by Windows, even for a path we could not read (an empty last field).
    pub fn holders(&self) -> Answer<Vec<Line>> {
        let deadline = self.clock.now().saturating_add(Duration::from_secs(10));
        for tick in 0..=20 {
            let scan = self.scan()?;
            let mut held = scan
                .rows
                .iter()
                .filter(|row| {
                    !row.spared
                        && row.pid != scan.installer
                        && (row.owned || (row.image.is_none() && row.possible_watcher()))
                })
                .peekable();
            if held.peek().is_none() || tick == 20 || self.clock.now() >= deadline {
                return Ok(held
                    .map(|r| Message::Holder(Name(&r.name), r.pid, Location(&r.displayed)).line())
                    .collect());
            }
            self.clock.pause(Duration::from_millis(500));
        }
        unreachable!()
    }

    /// The caller asks the windows first. An unsaved or stuck window
    /// skips the process wait but never skips either root file probe.
    pub fn blockers(
        &self,
        folder: &deployment::Folder,
        unsaved: bool,
        stuck: bool,
    ) -> Answer<Vec<Line>> {
        let mut out = Vec::new();
        if unsaved {
            out.push(Message::SaveChanges.line());
        }
        if stuck {
            out.push(Message::CloseWindow.line());
        }
        if out.is_empty() {
            out = self.holders()?;
        }
        for (file, state) in root_files(self.proof, folder)? {
            if state == deployment::FileUse::InUse {
                let path = folder.path().join(file.name());
                let name = path.to_str().ok_or(Unreadable::Invalid)?;
                out.push(Message::FileHeld(Location(name)).line());
            }
        }
        if !out.is_empty() {
            out.insert(0, Message::InUse.line());
            out.push(Message::CloseHolder.line());
        }
        Ok(out)
    }
}
