//! The advanced edition's state: one file, `config/advanced/advanced.sqlite`, and nothing else (the package
//! `codex_auto_resume_advanced/state/`).
//!
//! The implementation is replaced, not the behaviour: the reference (the v0.6.26 tag; v0.6.26-beta.2 until it
//! exists) and this module open, migrate, write and read the same files to the same bytes, and each reads what the
//! other wrote (`tests/rustdiff/diffs_advstore*.py`). Schema 9, readable from 7.
//!
//! | Python | here |
//! |---|---|
//! | `state/session.py` | [`session`]: the file, its directory and marker, the opening and every upgrade, the transaction, `attach` |
//! | `state/schema.py` | [`schema`] and the generated `schema_gen.rs` |
//! | `state/arming.py`, `spend.py`, `records.py`, `journal.py`, `choices.py` | [`arming`], [`spend`], [`records`], [`journal`], [`choices`] |
//! | `state/resets.py`, `continuations.py`, `prompts.py`, `meter.py`, `runs.py`, `chat.py`, `analytics.py` | the modules of those names |
//! | `state/restarts.py`, `opens.py`, `account.py`, `steers.py` | [`small`] |
//! | `Scoped` and the tables' handles | [`scoped`] |
//! | `state/__init__.py` | this module ([`AdvancedState`]) |
//!
//! The methods take Python-model values (`car_machine::json::Value`) where the reference checks a value's type
//! itself, so a wrong type is refused exactly as there; [`calls`] is the reference's call surface by method name, which
//! the differential harness and a Python shim use. What it reads of other modules is in [`seam`].

pub(crate) mod agent_host;
pub mod analytics;
pub mod arming;
pub mod ask;
#[path = "../../tests/proxy/asked.rs"]
#[cfg(feature = "proxy-test")]
pub mod asked;
mod attempts;
#[path = "../../tests/proxy/builds.rs"]
#[cfg(any(test, feature = "proxy-test"))]
pub mod builds;
#[cfg(not(any(test, feature = "proxy-test")))]
mod builds {
    use super::schema;

    pub const fn version() -> i64 {
        schema::SCHEMA_VERSION
    }

    pub const fn tables() -> &'static [(&'static str, &'static [&'static str])] {
        schema::TABLES
    }

    pub const fn statements(_: &str, built: &'static [&'static str]) -> &'static [&'static str] {
        built
    }

    pub const fn statement(_: &str, built: &'static str) -> &'static str {
        built
    }
}
pub mod calls;
pub mod chat;
pub mod choices;
pub mod cloud;
mod cloud_schema;
mod cloud_settle;
pub mod continuations;
pub mod errors;
#[path = "../../tests/proxy/faults.rs"]
#[cfg(feature = "proxy-test")]
pub mod faults;
#[cfg(not(feature = "proxy-test"))]
pub mod faults {
    use std::sync::Arc;

    /// The runtime and control share the same interface in both builds.
    #[derive(Default)]
    pub struct Faults {}

    type Read = dyn Fn() -> super::Result<Vec<super::sql::Row>> + Send + Sync;

    impl Faults {
        pub fn raises(&self, _: &str) -> bool {
            false
        }

        pub fn replaced(&self, _: &str) -> Option<Arc<Read>> {
            None
        }
    }
}
mod fleet;
pub mod freshness;
pub mod homes;
pub mod journal;
pub mod marks;
pub mod meter;
mod occasion;
pub mod origin;
pub mod port;
mod prompt_before;
pub(crate) mod prompt_save;
#[cfg(test)]
mod prompt_tests;
pub mod prompts;
pub mod py;
pub mod records;
mod reset_home;
pub mod resets;
pub(crate) mod returns;
pub mod runs;
pub mod schema;
#[rustfmt::skip]
pub mod schema_gen;
pub mod scoped;
pub mod seam;
pub mod session;
pub mod small;
pub mod spend;
pub mod sql;
#[path = "../../tests/proxy/standin.rs"]
#[cfg(feature = "proxy-test")]
pub mod standin;
mod unlaunched;
mod usenow;

pub use errors::{Error, Result};
pub use journal::{EVENT_LIMIT, EVENT_MAX_AGE, WATCH_LIMIT};
pub use schema::{ATTACHED, FILE_NAME, SCHEMA_VERSION};
pub use session::{AdvancedState, Clock};
