//! A typed view of the already-coerced settings map. Persistence retains the map's order and values.

use super::*;
use car_machine::json::NULL;
use car_machine::lax::{Decode, Lax};
use car_machine::pyval;
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;

use keys::{Scalar, SettingKey};

/// A complete, ordered snapshot of the configurable fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub(super) values: Map,
}

/// A value that can be read directly from its ordered settings entry.
pub trait BorrowSetting<'a>: Sized {
    fn from_entry(raw: &'a Value) -> Option<Self>;
}

macro_rules! borrowed {
    ($ty:ty, $pattern:pat => $found:expr) => {
        impl<'a> BorrowSetting<'a> for $ty {
            fn from_entry(raw: &'a Value) -> Option<Self> {
                match raw {
                    $pattern => Some($found),
                    _ => None,
                }
            }
        }
    };
}

borrowed!(&'a Str, Value::Str(text) => text);
borrowed!(&'a [Value], Value::Array(items) => items);
borrowed!(&'a Map, Value::Object(items) => items);

impl<'a, T: BorrowSetting<'a>> BorrowSetting<'a> for Option<T> {
    fn from_entry(raw: &'a Value) -> Option<Self> {
        match raw {
            Value::Null => Some(None),
            _ => T::from_entry(raw).map(Some),
        }
    }
}

impl Settings {
    /// Decode known fields in schema order, falling back to each field?s default.
    pub fn read(os: &dyn Os, raw: &Value) -> Self {
        let mut values = defaults();
        if let Value::Object(given) = raw {
            for field in FIELDS {
                if let Some(found) = given.get(field.name) {
                    let coerced = coerce_field(os, field, found);
                    values.insert(
                        Str::lit(field.name),
                        storable(coerced, field.default.value()),
                    );
                }
            }
        }
        Self { values }
    }

    pub fn as_map(&self) -> &Map {
        &self.values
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

    /// Borrow text or collections, keeping an unexpected entry intact for output.
    pub fn borrow<'a, T: BorrowSetting<'a>>(&'a self, key: SettingKey<T>) -> Result<T, &'a Value> {
        let raw = self.raw(key.name());
        T::from_entry(raw).ok_or(raw)
    }

    pub(super) fn read_text(&self, name: &str) -> Lax<Str> {
        let raw = self.raw(name);
        Str::decode(raw).map_or_else(|| Lax::Odd(raw.clone()), Lax::Typed)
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
        self.switch_enabled(keys::recovery(category.as_str()))
    }

    fn switch_enabled(&self, key: Option<SettingKey<bool>>) -> bool {
        key.is_none_or(|key| self.read_key(key).typed().copied().unwrap_or(true))
    }

    pub fn notification_enabled(&self, event: &str) -> bool {
        self.notifications().typed() != Some(&false)
            && self.switch_enabled(keys::notification(event))
    }
}
