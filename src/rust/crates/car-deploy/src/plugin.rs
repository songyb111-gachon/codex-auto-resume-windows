//! A deferred package is deliberately
//! pathless: after the copy ask again with the installed verifier.
use crate::event::{Answer, Unreadable};
use car_machine::domain::ids::codex_app_family;
use car_platform::deployment::codex::{newest_in_bin, package_engine, store_package};
use car_platform::kernel::{PackageRecord, package_records};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Core {
    Archive,
    Verifier,
    Installed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Now(Core),
    Claimed,
}
pub enum Discovery {
    Missing,
    Unavailable(Unreadable),
    Deferred,
    Ready(Cli),
}
pub struct Cli(String);
#[cfg(test)]
impl Cli {
    pub(crate) fn fixture() -> Self {
        Self("fixture".into())
    }
}
impl Cli {
    pub fn image(&self) -> &str {
        &self.0
    }
}

/// The package catalog is for the requested family and current user only.
/// The selected core runs its existing engine-trusted role, not a PATH search.
pub trait Engines {
    fn local(&self) -> Option<String>;
    fn packages(&self, family: &str) -> Option<Vec<PackageRecord>>;
    fn healthy(&self, full_name: &str) -> bool;
    fn present(&self, path: &Path) -> bool;
    fn trusted(&self, core: Core, path: &Path) -> Answer<i32>;
}

pub struct Windows<F>(pub F);
impl<F: Fn(Core, &Path) -> Answer<i32>> Engines for Windows<F> {
    fn local(&self) -> Option<String> {
        if car_platform::realengine::switched() {
            None
        } else {
            newest_in_bin()
        }
    }
    fn packages(&self, family: &str) -> Option<Vec<PackageRecord>> {
        if car_platform::realengine::switched() {
            None
        } else {
            package_records(family)
        }
    }
    fn healthy(&self, name: &str) -> bool {
        car_platform::appxstatus::package_status_ok(name)
    }
    fn present(&self, path: &Path) -> bool {
        path.is_file()
    }
    fn trusted(&self, core: Core, path: &Path) -> Answer<i32> {
        (self.0)(core, path)
    }
}

impl Discovery {
    /// Keep the failed observation for diagnostics. The installer treats
    /// an unreadable catalog or verifier like a missing app, and removal
    /// can only use Ready. The verifier reports start refusals itself.
    pub fn find(source: &impl Engines, check: Check) -> Self {
        Self::query(source, check).unwrap_or_else(Self::Unavailable)
    }
    fn query(source: &impl Engines, check: Check) -> Answer<Self> {
        if let Some(image) = source.local() {
            return Self::ready(image);
        }
        let Some(list) = source.packages(&codex_app_family()) else {
            return Err(Unreadable::Denied);
        };
        let Some(package) = store_package(list, |name| source.healthy(name)) else {
            return Ok(Self::Missing);
        };
        let image = package_engine(&package);
        let text = image.to_str().ok_or(Unreadable::Invalid)?;
        if !image.is_absolute()
            || !source.present(&image)
            || car_platform::realengine::refused(cfg!(test), text)
        {
            return Ok(Self::Missing);
        }
        let Check::Now(core) = check else {
            return Ok(Self::Deferred);
        };
        if source.trusted(core, &image)? == 0 {
            Self::ready(text.to_owned())
        } else {
            Ok(Self::Missing)
        }
    }
    fn ready(image: String) -> Answer<Self> {
        let path = Path::new(&image);
        if !path.is_absolute()
            || !path
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("codex.exe"))
        {
            return Err(Unreadable::Invalid);
        }
        if car_platform::realengine::refused(cfg!(test), &image) {
            return Ok(Self::Missing);
        }
        Ok(Self::Ready(Cli(image)))
    }
}

pub const MARKET: &str = "codex-auto-resume-windows";
mod source;
pub mod transport;
pub use source::Source;
mod actions;
pub use actions::{Plugin, Removed, Support};
