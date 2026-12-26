//! What a card of `control/` is lent of the advanced runtime (`runtime` in the reference): the runtime itself, seen
//! through this, for one call inside its turn. Nothing here is a copy: each answer is the runtime's own at the ask.

use car_config::Paths;

use crate::arming::{Arming, States};
use crate::registry::Registry;
use crate::state::faults::Faults;
use crate::state::{AdvancedState, Error};

pub trait Context {
    fn state(&self) -> &AdvancedState;
    /// What a test made a state method raise (the advanced proxy's `patch.object`).
    fn faults(&self) -> &Faults;
    fn registry(&self) -> &Registry;
    fn paths(&self) -> &Paths;
    /// `runtime.clock()`.
    fn now(&self) -> f64;
    /// `runtime.states(fresh=, live=)`: what every capability stands at.
    fn states(&self, fresh: bool, live: &[&str]) -> States;
    /// `runtime.arming`, over the same state, faults, views and memo as the runtime's own.
    fn arming(&self) -> Arming<'_>;
    /// A state method a test made raise, as the state's own refusal.
    fn faulted(&self, method: &str) -> Result<(), Error>;
}
