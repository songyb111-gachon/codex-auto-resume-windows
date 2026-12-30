//! What the advanced store reads of other modules, behind seams so that the store can be tested without them. The registry
//! and the vocabulary are not among them: the store reads `crate::registry` and `crate::vocabulary` directly.
//!
//! | here | stands in for | replaced by |
//! |---|---|---|
//! | [`hooks`] | `engine/hookclaims.py` `held`/`spent_on`, `control/sendnow.py` `fresh` | S7.2, S7.3 |
//! | [`Tokens`] | `secrets.token_hex` | car-platform's random source, at the entry points |

pub mod accounts;
pub mod hooks;

pub use car_adv_machine::contracts::Tokens;
