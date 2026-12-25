//! The installer window shared by setup, maintenance and the Dashboard.
//! All machine observations come in as values. No setup or launch happens here.
#![forbid(unsafe_code)]
pub mod flow;
pub mod input;
mod language;
pub mod lines;
pub mod native;
pub mod notes;
mod pages;
pub mod progress;
#[cfg(any(test, feature = "render-job"))]
pub mod render_job;
mod reveal;
pub mod runner;
mod sheet;
pub mod view;
pub mod window;
pub mod words;
pub use flow::*;
pub use words::Words;
