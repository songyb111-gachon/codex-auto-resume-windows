//! The runtime as the control layer's cards are lent it (`control::context`): borrowed, inside its turn, never copied.

use car_config::Paths;

use crate::arming::{Arming, States};
use crate::control::context::Context;
use crate::registry::Registry;
use crate::runtime::Runtime;
use crate::state::faults::Faults;
use crate::state::{AdvancedState, Error};

impl Context for Runtime {
    fn state(&self) -> &AdvancedState {
        &self.state
    }

    fn faults(&self) -> &Faults {
        &self.faults
    }

    fn registry(&self) -> &Registry {
        &self.registry
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn now(&self) -> f64 {
        Runtime::now(self)
    }

    fn states(&self, fresh: bool, live: &[&str]) -> States {
        Runtime::states(self, fresh, live)
    }

    fn arming(&self) -> Arming<'_> {
        Runtime::arming(self)
    }

    fn faulted(&self, method: &str) -> Result<(), Error> {
        Runtime::faulted(self, method)
    }
}
