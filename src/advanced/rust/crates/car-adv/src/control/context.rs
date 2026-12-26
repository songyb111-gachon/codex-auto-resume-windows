//! What a card of `control/` is lent of the advanced runtime (`runtime` in the reference): the runtime itself, seen
//! through this, for one call inside its turn. Nothing here is a copy: each answer is the runtime's own at the ask.

use std::sync::Weak;

use car_config::Paths;
use car_policy::plug::Point;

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
    /// `runtime.wants(point)`: whether a capability that stands on answers there.
    fn wants(&self, point: Point) -> bool;
    /// The runtime's owner, for a job that outlives this call. Weak: a job never keeps the runtime, nor its database.
    fn owner(&self) -> Weak<dyn Owner>;
    /// `fleet`'s calls on this PC's files.
    fn fleet(&self) -> &'static dyn super::fleet::Files;
    /// `powertasks.make(paths)` as the card holds it: the capability's own reading of each task.
    fn power_tasks(&self) -> Box<dyn super::powertasks::Stand>;
    /// A state method a test made raise, as the state's own refusal.
    fn faulted(&self, method: &str) -> Result<(), Error>;
}

/// Who holds the runtime while a job runs on a thread of its own.
pub trait Owner: Send + Sync {
    /// `body` with the runtime, inside its turn.
    fn enter(&self, body: &mut dyn FnMut(&dyn Context));
}
