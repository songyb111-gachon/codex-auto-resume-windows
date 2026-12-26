//! What a page asks the shell to run in the setup window, over this one (InstallUpdate, InstallPick).
use crate::bootstrap::Hearing;
use car_installer::{Edition, Flow, look};
use std::path::Path;

/// The run itself, on that window's worker. It answers the code the window ends on.
type Work = Box<dyn FnOnce(&dyn Hearing) -> i32 + Send>;
pub struct Setup {
    pub(crate) flow: Flow,
    pub(crate) work: Work,
}
impl Setup {
    /// `edition` is the one asked for: a pick's, or none for the update of the one that is here.
    pub(crate) fn new(
        root: &Path,
        version: &str,
        edition: Option<Edition>,
        work: impl FnOnce(&dyn Hearing) -> i32 + Send + 'static,
    ) -> Self {
        let kept = || look::edition(&root.join("app"));
        let facts = look::installed(root, edition.unwrap_or_else(kept), version.into());
        Self {
            flow: Flow::update(facts, edition.is_some()),
            work: Box::new(work),
        }
    }
}

/// How that window closed.
#[derive(Default)]
pub struct Ended {
    /// The run's code, or nothing where the window closed before it: the bootstrap may still be at work.
    pub code: Option<i32>,
    /// The new version's Dashboard is this one's to open.
    pub dashboard: bool,
    pub log: String,
    /// Closed for another installation, which this window answers now: nothing more is said or opened here.
    pub taken: bool,
}
