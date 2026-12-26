//! car-adv: the advanced edition's composition crate (D19). Mirrors the Python package `codex_auto_resume_advanced`.
//!
//! Seat S7.1a: the advanced store - [`state`] (advanced.sqlite), [`ledger`] (P11, inside core's claim), [`profiles`]
//! (the saved accounts), [`watchlog`] (what a watched capability would have done) and [`images`] (a queued prompt's
//! pictures).
//!
//! Seat S7.1b: the capabilities' registry, arming, statements, vocabulary and policy - `registry`, `arming`,
//! `statement`, `vocabulary`, `policy`, `standards`, `measured` - and the seams they reach the rest through
//! (`seam`). The `_gen` files are written by `tests/rustdiff/gen_advpolicy.py` from the reference tag's own package.
//!
//! Seat S7.2c: reading and talking to Codex - [`codex`] (`protocol`, `inuse` and the readers), [`autocheck`] (the
//! automatic compatibility check; it replaced S7.1b's `seam_autocheck`), [`compatdata`] (the advanced compatibility data)
//! and [`pytime`] (`time.strptime` for the forms they read).
//!
//! Seat S7.2c remainder (adv72d): [`win`] (`stopflag`, `waketimer`; their Windows calls are car-platform's `wake`),
//! `codex::{tokens, wmi_escape, headless, ipc}`, `protocol::Session` and `turns::booted_of`.
//!
//! Seat S7.3c: the in-app compatibility report - [`report`] (it reads through car-control's `ownreport`, the one port
//! of core's reader since Integration 8) - and the Stop hook: [`hook`], `engine::hookclaims`, `control::hookplugin`.
//!
//! Seat S7.2a: the plug and its bindings: [`plug`]
//! (`AdvancedPlug`, the one thing core reaches), [`runtime`] (the registry's capabilities asked at the plug's points),
//! [`capabilities`] (a capability's code, `Code`, and the `make` table), [`credentials`] (the saved secrets over
//! car-platform's Credential Manager).

#![forbid(unsafe_code)]

pub mod asked;
pub mod capabilities;
/// Keep the product runner available beside the Codex account contract.
pub mod codex {
    pub use car_adv_codex::codex::*;

    pub mod account {
        pub use crate::product::account_runner::ProcessRunner;
        pub use car_adv_codex::codex::account::*;
    }
}
pub mod control;
/// Keep the adapter of the live runtime beside the courier's contracts.
pub mod courier {
    pub use car_adv_courier::courier::*;

    pub mod main {
        pub use crate::product::courier_runtime::SharedAdapter;
        pub use car_adv_courier::courier::main::*;
    }
}
pub mod engine;
pub mod evidence;
pub mod measure;
#[cfg(feature = "soak-probe")]
mod memprobe;
pub mod plug;
pub mod product;
pub mod report;
pub mod runtime;
/// Compose the store with its live Windows adapter at the original public paths.
pub mod state {
    pub use car_adv_store::state::*;

    pub mod seam {
        pub use car_adv_store::state::seam::{Tokens, hooks};

        pub mod accounts {
            pub use crate::codex::live_profiles::{Seal, Windows, install_seal, live_profiles};
            pub use car_adv_store::state::seam::accounts::*;
        }
    }
}
pub mod surfaces;

pub use car_adv_codex::{autocheck, compatdata};
pub use car_adv_hook::hook;
use car_adv_machine::kept;
#[cfg(test)]
use car_adv_machine::reference as vocabulary_gen;
pub use car_adv_machine::{jsonx, pytime, vocabulary};
pub use car_adv_platform::{credentials, win};
pub use car_adv_policy::{
    arming, assessment, compat_views, measured, policy, proof, proof_view, registry, seam,
    standards, statement, try_result,
};
pub use car_adv_store::{images, ledger, profiles, watchlog};
