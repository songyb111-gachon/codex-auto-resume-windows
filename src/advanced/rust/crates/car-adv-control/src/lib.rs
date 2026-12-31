//! The advanced edition's surfaces and what they command: the Dashboard's cards, the views the status and the tray carry, a
//! model's tools and the compatibility report. The runtime is lent to them (`control::context`).

#![forbid(unsafe_code)]

#[path = "../tests/proxy/asked.rs"]
#[cfg(any(test, feature = "proxy-test"))]
pub mod asked;
#[cfg(not(any(test, feature = "proxy-test")))]
pub mod asked {
    use car_machine::json::Value;

    pub fn ask(_: &str, _: &[Value]) -> Option<Result<Value, String>> {
        None
    }
}
pub mod control;
pub mod report;
pub mod surfaces;

use car_adv_codex::{autocheck, codex};
use car_adv_courier::courier;
use car_adv_hook::hook;
use car_adv_machine::{jsonx, pytime, vocabulary};
use car_adv_platform::credentials;
use car_adv_policy::{arming, assessment, policy, proof, registry};
use car_adv_store::{images, profiles, state, watchlog};
