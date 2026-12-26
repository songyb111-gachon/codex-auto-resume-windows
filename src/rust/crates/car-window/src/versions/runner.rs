//! What the picker asks of the installation around it. The UI owns a receiver, never a child process or a pipe: dropping
//! a listing abandons its answer.
use crate::bootstrap::{self, Hearing, Output, Request};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

/// The pick itself, for the setup window's worker.
pub(super) type Install = Box<dyn FnOnce(&dyn Hearing) -> Output + Send>;

pub(super) trait Runner {
    fn root(&self) -> PathBuf;
    fn listing(&self) -> Receiver<Output>;
    fn install(&self, request: Request) -> Install;
    fn accounts(&self) -> bool;
    fn open_dashboard(&self, page: Option<&str>) -> bool;
    fn has_dashboard(&self) -> bool;
}

pub(super) struct Installed(PathBuf);
impl Installed {
    pub fn here() -> Option<Self> {
        let root = bootstrap::home()?;
        bootstrap::script(&root).is_file().then_some(Self(root))
    }
}
impl Runner for Installed {
    fn root(&self) -> PathBuf {
        self.0.clone()
    }
    fn listing(&self) -> Receiver<Output> {
        let (tx, rx) = mpsc::channel();
        let root = self.0.clone();
        let _ = bootstrap::worker("version listing", move || {
            let _ = tx.send(bootstrap::run(&root, &Request::listing(), None));
        });
        rx
    }
    fn install(&self, request: Request) -> Install {
        let root = self.0.clone();
        // A pick shows no notes: the bootstrap never asks it anything.
        Box::new(move |window| bootstrap::run(&root, &request, Some((window, &|_| None))))
    }
    fn accounts(&self) -> bool {
        car_installer::look::accounts(&self.0)
    }
    fn has_dashboard(&self) -> bool {
        self.0.join("CodexAutoResumeSettings.exe").is_file()
    }
    fn open_dashboard(&self, page: Option<&str>) -> bool {
        car_installer::dashboard::open(&self.0, page)
    }
}
