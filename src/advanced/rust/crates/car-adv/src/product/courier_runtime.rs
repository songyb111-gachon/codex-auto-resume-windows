//! The advanced runtime as the courier's parts ask it ([`Runtime`]): the runtime itself, and the shared one the plug holds.

use car_adv_machine::raised::RuntimeResult;
use car_config::Paths;

use crate::arming::States;
use crate::courier::main::Runtime;
use crate::registry::Registry;
use crate::seam::Unavailable;
use crate::state::AdvancedState;
use crate::vocabulary::OffReason;

impl Runtime for crate::runtime::Runtime {
    fn state(&self) -> &AdvancedState {
        &self.state
    }

    fn registry(&self) -> &Registry {
        &self.registry
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn clock(&self) -> f64 {
        self.now()
    }

    fn states(&self) -> Result<States, ()> {
        crate::runtime::Runtime::states(self, true, &[]).map_err(|_| ())
    }

    fn unreadable(&self) -> bool {
        self.unreadable.get()
    }

    fn trip(&self, capability: &str, reason: OffReason) -> Result<bool, ()> {
        turned(self.arming().trip(capability, reason))
    }
}

/// Whether it was turned off, or that the state could not say.
fn turned(tripped: RuntimeResult<Result<bool, Unavailable>>) -> Result<bool, ()> {
    tripped.map_err(|_| ())?.map_err(|_| ())
}

/// The runtime as the plug holds it (`runtime::Shared`), seen as the courier's [`Runtime`]: state has its own connection lock.
pub struct SharedAdapter {
    shared: std::sync::Arc<crate::runtime::Shared>,
    registry: std::sync::Arc<Registry>,
    paths: Paths,
    state: std::sync::Arc<AdvancedState>,
}

impl SharedAdapter {
    pub fn new(shared: std::sync::Arc<crate::runtime::Shared>) -> SharedAdapter {
        let (registry, paths, state) = shared.enter(|runtime| {
            (
                runtime.registry.clone(),
                runtime.paths.clone(),
                runtime.state.clone(),
            )
        });
        SharedAdapter {
            shared,
            registry,
            paths,
            state,
        }
    }
}

impl Runtime for SharedAdapter {
    fn state(&self) -> &AdvancedState {
        &self.state
    }

    fn registry(&self) -> &Registry {
        &self.registry
    }

    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn clock(&self) -> f64 {
        self.shared.enter(|runtime| runtime.now())
    }

    fn states(&self) -> Result<States, ()> {
        self.shared
            .enter(|runtime| crate::runtime::Runtime::states(runtime, true, &[]))
            .map_err(|_| ())
    }

    fn unreadable(&self) -> bool {
        self.shared.enter(|runtime| runtime.unreadable.get())
    }

    fn trip(&self, capability: &str, reason: OffReason) -> Result<bool, ()> {
        self.shared
            .enter(|runtime| turned(runtime.arming().trip(capability, reason)))
    }
}
