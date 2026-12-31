//! `every_conversation`'s code (seat S7.2e1; `engine/everyconversation.py`): every desktop conversation but Codex's
//! own kinds taken up (P19). It answers one closed word, EVERY_DESKTOP (`Widening`), and decides nothing else.

use car_config::Paths;
use car_policy::plug::{Answer, Widening};

use crate::capabilities::{Code, Reply};

pub const CAPABILITY: &str = "every_conversation";

/// `EveryConversation(paths)`: its answer at P19.
pub struct EveryConversation {
    pub paths: Paths,
}

impl Code for EveryConversation {
    /// P19: `frozenset({Widening.EVERY_DESKTOP})`.
    fn eligibility(&mut self) -> Reply<Vec<Widening>> {
        Ok(Answer::Is(vec![Widening::EveryDesktop]))
    }
}

/// `make(paths)`.
pub fn make(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(EveryConversation {
        paths: paths.clone(),
    }))
}
