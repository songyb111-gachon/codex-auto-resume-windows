//! A typed view of the already-coerced settings map. Persistence retains the map's order and values.

use car_machine::json::{Map, NULL, Str, Value};
use car_machine::lax::{Decode, Lax};
use car_machine::pyval;
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;

use super::{
    GOVERNED_BY, Os, coerce,
    keys::{self, Scalar, SettingKey},
    words,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    values: Map,
}

macro_rules! getters {
    ($kind:ty; $($name:ident),* $(,)?) => {
        $(
            pub fn $name(&self) -> Lax<$kind> {
                self.get(stringify!($name))
            }
        )*
    };
}

impl Settings {
    /// Decode once using the existing coercers. Unknown keys and invalid values are handled by coerce.
    pub fn read(os: &dyn Os, raw: &Value) -> Self {
        Self {
            values: coerce(os, raw),
        }
    }

    pub fn to_map(&self) -> Map {
        self.values.clone()
    }

    pub fn into_map(self) -> Map {
        self.values
    }

    /// Read one field without changing its JSON kind, including optional nulls.
    pub fn get<T: Decode>(&self, name: &str) -> Lax<T> {
        let raw = match keys::scalar(name) {
            Some(Scalar::Switch(key)) => key.lookup(&self.values),
            Some(Scalar::Integer(key)) => key.lookup(&self.values),
            Some(Scalar::Number(key)) => key.lookup(&self.values),
            None => return Lax::decode(self.raw(name).clone()),
        };
        Lax::decode(raw.unwrap_or(&NULL).clone())
    }

    fn raw(&self, name: &str) -> &Value {
        self.values.get(name).unwrap_or(&NULL)
    }

    /// The key selects the result type. Only an unexpected value needs an owned copy.
    pub fn read_key<T: Decode>(&self, key: SettingKey<T>) -> Lax<T> {
        let raw = key.lookup(&self.values).unwrap_or(&NULL);
        T::decode(raw).map_or_else(|| Lax::Odd(raw.clone()), Lax::Typed)
    }

    getters!(Str;
        retry_timing, theme, panel_theme, design, codex_exe, interface_language, continuation_language,
        continuation_style, custom_message_mode, custom_message, custom_message_usage_limit,
        custom_message_rate_limit_transient, custom_message_network_transient,
        custom_message_timeout, custom_message_server_5xx, custom_message_stream_interrupted,
        quiet_hours_start, quiet_hours_end, quiet_hours_days, default_tier,
        new_conversation_policy, project_policy, retry_wait_1, retry_wait_2, retry_wait_3,
        retry_wait_4, retry_wait_5, chain_time_ceiling, task_changed_guard, context_guard, notice_click, stall_after, project_keys_always, project_keys_never, ask_after_sleep_minutes, keep_awake, keep_awake_hours, memory_guard, memory_guard_limit,
    );

    pub fn custom_message_by_thread(&self) -> Lax<Map> {
        match self.raw("custom_message_by_thread") {
            Value::Object(map) => Lax::Typed(map.clone()),
            value => Lax::Odd(value.clone()),
        }
    }

    fn array(&self, name: &str) -> Lax<Vec<Value>> {
        match self.raw(name) {
            Value::Array(items) => Lax::Typed(items.clone()),
            value => Lax::Odd(value.clone()),
        }
    }

    pub fn codex_homes(&self) -> Lax<Vec<Value>> {
        self.array("codex_homes")
    }

    pub fn home_suggestions_dismissed(&self) -> Lax<Vec<Value>> {
        self.array("home_suggestions_dismissed")
    }

    pub fn notices_stay(&self) -> Lax<Vec<Value>> {
        self.array("notices_stay")
    }

    /// The validated default tier, unless the conversation supplies a recognised tier of its own.
    pub fn tier_of(&self, own: &Value) -> Lax<Str> {
        if pyval::in_tuple(own, words::TIERS) {
            Lax::decode(own.clone())
        } else {
            self.default_tier()
        }
    }

    /// A category without a configurable switch remains enabled, as in the existing policy.
    pub fn category_enabled(&self, category: FailureCategory) -> bool {
        self.switch_enabled(&format!("recover_{}", category.as_str()))
    }

    fn switch_enabled(&self, name: &str) -> bool {
        match keys::scalar(name) {
            Some(Scalar::Switch(key)) => self.read_key(key).typed().copied().unwrap_or(true),
            _ => true,
        }
    }

    pub fn notification_enabled(&self, event: &str) -> bool {
        if self.notifications().typed() == Some(&false) {
            return false;
        }
        let governed = GOVERNED_BY
            .iter()
            .find(|(name, _)| *name == event)
            .map_or(event, |(_, by)| *by);
        self.switch_enabled(&format!("notify_{governed}"))
    }
}
