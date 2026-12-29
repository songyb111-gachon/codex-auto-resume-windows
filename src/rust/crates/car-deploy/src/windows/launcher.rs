//! Launchers alone can be released by force. The observed name never suffices.
use super::*;
use crate::output::Message;

pub trait Release {
    /// The platform checks both fields again on the termination handle.
    fn release(&self, who: Identity, image: &str) -> bool;
}
impl Release for System {
    fn release(&self, who: Identity, image: &str) -> bool {
        deployment::release_launcher(who.pid, who.created, image)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Uninstall,
    CacheBusy,
    Stale,
}
impl Installation<'_> {
    pub fn release_launchers(
        &self,
        why: Reason,
        adapter: &impl Release,
        out: &mut dyn crate::event::Output,
    ) -> Answer<bool> {
        let scan = self.scan()?;
        let mut any = false;
        for row in scan
            .rows
            .iter()
            .filter(|r| r.launcher && r.pid != scan.installer)
        {
            if !any {
                let message = match why {
                    Reason::Uninstall => Message::ReleaseFiles,
                    Reason::CacheBusy => Message::ReleasePlugin,
                    Reason::Stale => Message::RestartPlugin,
                };
                let _ = out.emit(crate::event::Event::Line(message.line()));
                any = true;
            }
            if let Ok(who) = row.identity() {
                adapter.release(who, &row.displayed);
            }
        }
        if any && why != Reason::Stale {
            self.clock.pause(std::time::Duration::from_millis(800));
        }
        Ok(any)
    }
}
