//! What a runtime operation fails with: a failure of the state's that is no refusal, or a capability whose own failure
//! ends the whole call. The plug tells core only that the hook failed. The class, the diagnostic, the cause and the
//! place stay here for whoever asks.

use car_adv_machine::raised::{CapabilityFault, Raised, RuntimeFault};
use car_machine::lax::Fault;

use crate::state::Error as StateError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookFault {
    Runtime(RuntimeFault),
    Capability(CapabilityFault),
}

pub type HookResult<T> = Result<T, HookFault>;

impl HookFault {
    /// A failure of the runtime's own reading, with nothing more to say.
    #[cfg(feature = "proxy-test")]
    pub(crate) fn of(kind: car_machine::lax::FaultKind) -> HookFault {
        RuntimeFault::from(Fault::new(kind, "")).into()
    }

    /// The name the failure has outside.
    pub fn class(&self) -> &str {
        match self {
            HookFault::Runtime(fault) => fault.class,
            HookFault::Capability(fault) => fault.diagnostic.class(),
        }
    }
}

impl From<RuntimeFault> for HookFault {
    fn from(fault: RuntimeFault) -> HookFault {
        HookFault::Runtime(fault)
    }
}

impl From<Raised> for HookFault {
    fn from(raised: Raised) -> HookFault {
        HookFault::Capability(raised.into())
    }
}

/// The names the decision points, the claim and the plug still use for a [`HookFault`] and its result.
pub type Raise = HookFault;
pub type Py<T> = HookResult<T>;

/// A failure known by its class alone.
#[allow(non_snake_case)]
pub fn Raise(class: &'static str) -> HookFault {
    RuntimeFault::from(Fault::from_class(class)).into()
}

/// A refusal of the state is nothing here; any failure it does not refuse with goes on.
pub(crate) fn caught<T>(result: Result<T, StateError>) -> HookResult<Option<T>> {
    match result {
        Ok(found) => Ok(Some(found)),
        Err(StateError::Python(class, message)) => {
            Err(RuntimeFault::from(Fault::of(class, message)).into())
        }
        Err(_) => Ok(None),
    }
}
