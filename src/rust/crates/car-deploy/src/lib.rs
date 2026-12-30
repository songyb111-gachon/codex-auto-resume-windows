//! Shared installation decisions and protocols. Native calls stay in car-platform.
pub mod cores;
pub mod entry;
pub mod event;
pub mod forward;
pub mod home;
pub mod outcome;
pub mod output;
pub mod plan;
pub mod plugin;
#[cfg(test)]
#[path = "../tests/support/points.rs"]
pub(crate) mod points;
pub mod records;
pub mod removal;
pub mod request;
pub mod transaction;
pub mod windows;
