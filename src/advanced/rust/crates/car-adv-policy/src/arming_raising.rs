//! The operations of [`Arming`] for the callers that still take an answer alone: the decision points, the surfaces and
//! the comparison programs. A failure the state does not refuse with leaves here as a panic with its own diagnostic, as
//! it always did for them. Each goes when its last caller reads the `try_` operation beside it.

use super::*;

macro_rules! raising {
    ($($name:ident = $tried:ident($($argument:ident: $kind:ty),*) -> $answer:ty;)*) => {
        impl Arming<'_> {
            $(pub fn $name(&self, $($argument: $kind),*) -> $answer {
                StateFault::finish(self.$tried($($argument),*))
            })*
        }
    };
}

raising! {
    current = try_current(view: Option<&Value>, policy: Option<&Policy>) -> States;
    read = try_read(view: Option<&Value>, policy: Option<&Policy>, live: &[&str]) -> Read;
    trip = try_trip(capability: &str, reason: OffReason) -> Result<bool, Unavailable>;
    kept = try_kept(capability: &str) -> bool;
    sweep = try_sweep(core_view: &dyn CoreView) -> ();
    resender = try_resender(record: &Value, states: &States) -> Option<(String, ArmingState)>;
    moved = try_moved(record: &Value, state: &str) -> bool;
    arm = try_arm(request: &ArmRequest) -> Result<Value, Undecodable>;
    disarm = try_disarm(capability: &Value, actor: &Value) -> Value;
    all_off = try_all_off(actor: &Value) -> Value;
    set_keep_on = try_set_keep_on(request: &KeepRequest) -> Value;
    set_global_hourly = try_set_global_hourly(value: &Value, generation: &Value, actor: &Value) -> Value;
    set_option = try_set_option(
        capability: &Value, key: &Value, value: &Value, generation: &Value, actor: &Value
    ) -> Value;
    wordings_view = try_wordings_view(capability: &Value) -> Value;
    set_wording = try_set_wording(
        capability: &Value, key: &Value, words: &Value, generation: &Value, actor: &Value
    ) -> Value;
    remove_rule = try_remove_rule(rule: &Value, generation: &Value, actor: &Value) -> Value;
    rules_view = try_rules_view() -> Value;
    samples_view = try_samples_view() -> Value;
    listing = try_listing() -> Value;
}

impl Arming<'_> {
    pub fn edition_entered(&self) -> StateResult<i64> {
        match self.try_edition_entered() {
            Err(other @ StateFault::Other { .. }) => other.raise(),
            answer => answer,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_rule(
        &self,
        tag: &Value,
        status_from: &Value,
        status_to: &Value,
        category: &Value,
        generation: &Value,
        actor: &Value,
    ) -> Value {
        StateFault::finish(self.try_add_rule(
            tag,
            status_from,
            status_to,
            category,
            generation,
            actor,
        ))
    }
}
