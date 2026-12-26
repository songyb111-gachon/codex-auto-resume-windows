//! The runtime as the control layer's cards are lent it (`control::context`): borrowed, inside its turn, never copied.

use std::sync::Weak;

use car_config::Paths;
use car_machine::json::Value;
use car_policy::plug::Point;

use crate::arming::{Arming, States};
use crate::control::context::{Context, Owner};
use crate::control::{fleet as fleet_card, powertasks as power_card};
use crate::engine::{fleet, powertasks};
use crate::registry::Registry;
use crate::runtime::{Runtime, Shared};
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

    fn wants(&self, point: Point) -> bool {
        Runtime::wants(self, point)
    }

    fn owner(&self) -> Weak<dyn Owner> {
        self.me.borrow().clone()
    }

    fn fleet(&self) -> &'static dyn fleet_card::Files {
        &FleetFiles
    }

    fn power_tasks(&self) -> Box<dyn power_card::Stand> {
        Box::new(powertasks::of(&self.paths))
    }

    fn faulted(&self, method: &str) -> Result<(), Error> {
        Runtime::faulted(self, method)
    }
}

impl Owner for Shared {
    fn enter(&self, body: &mut dyn FnMut(&dyn Context)) {
        Shared::enter(self, |runtime| body(runtime));
    }
}

/// The fleet's own file calls (`engine::fleet`), which a test may stand in for on the calling thread.
struct FleetFiles;

impl fleet_card::Files for FleetFiles {
    fn guarded(&self, paths: &Paths) -> Vec<String> {
        fleet::installed().guarded(paths)
    }

    fn folder_problem(&self, folder: &Value, guarded: &[String]) -> Option<&'static str> {
        fleet::folder_problem(folder, guarded)
    }

    fn read_seen(&self, paths: &Paths) -> Option<Value> {
        fleet::read_seen(paths)
    }

    fn forget_seen(&self, paths: &Paths) {
        fleet::forget_seen(paths);
    }

    fn remove_old_name(&self, folder: &str, alias: &str) -> bool {
        fleet::remove_old_name(folder, alias)
    }
}

impl power_card::Stand for powertasks::PowerAfterTasks {
    fn stand(&mut self, document: &Value) -> Result<Vec<&'static str>, String> {
        powertasks::PowerAfterTasks::stand(self, document).map_err(|error| error.class.to_string())
    }
}
