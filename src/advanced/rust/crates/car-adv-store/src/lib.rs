//! Advanced state, saved accounts, claim ledger and local files.

#![forbid(unsafe_code)]

pub mod images;
pub mod ledger;
pub mod profiles;
pub mod state;
pub mod watchlog;

use car_adv_machine::vocabulary;
use car_adv_platform::win;
use car_adv_policy::{registry, seam};

// Control's standalone integration tests and advserve both enable the store's dev feature.
// Keep the two callbacks they share under that one switch, including their call sites.
#[cfg(feature = "proxy-test")]
#[macro_export]
macro_rules! proxy_only {
    ($($body:tt)*) => { $($body)* };
}

#[cfg(not(feature = "proxy-test"))]
#[macro_export]
macro_rules! proxy_only {
    ($($body:tt)*) => {};
}
