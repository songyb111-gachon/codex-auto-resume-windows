use car_machine::json::{Map, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval::Py;
use car_policy::classify::value::{arithmetic, text, truthy};
use car_policy::settings::managed::Managed;

/// The live seam borrows static words. Reuse every known class spelling, including
/// the fallback for a class name containing an unpaired surrogate.
pub(crate) fn static_word(name: &str) -> &'static str {
    match FaultKind::from_class(name) {
        Some(kind) => kind.class(),
        None => Box::leak(name.to_owned().into_boxed_str()),
    }
}

pub(crate) fn exception(reply: &Map) -> Option<&'static str> {
    let Value::Str(name) = reply.get("raise")? else {
        return None;
    };
    Some(
        name.as_str()
            .map_or(FaultKind::UnexpectedPanic.class(), static_word),
    )
}

pub(crate) fn boolean(found: Py<Value>) -> Py<bool> {
    found.map(|value| truthy(&value))
}

pub(crate) fn integer(found: Py<Value>) -> Py<i64> {
    car_engine::py::int_of(&found?).map_err(|fault| fault.class())
}

pub(crate) fn map(found: Py<Value>) -> Py<Map> {
    found?
        .into_object()
        .map_err(|_| FaultKind::WrongKind.class())
}

pub(crate) fn opt_map(found: Py<Value>) -> Py<Option<Map>> {
    match found?.into_object() {
        Ok(map) => Ok(Some(map)),
        Err(Value::Null) => Ok(None),
        Err(_) => Err(FaultKind::WrongKind.class()),
    }
}

pub(crate) fn maps(found: Py<Value>) -> Py<Vec<Map>> {
    values(found)?
        .into_iter()
        .map(|item| map(Ok(item)))
        .collect()
}

pub(crate) fn values(found: Py<Value>) -> Py<Vec<Value>> {
    found?
        .into_array()
        .map_err(|_| FaultKind::WrongKind.class())
}

pub(crate) fn texts(found: Py<Value>) -> Py<Vec<String>> {
    Ok(values(found)?
        .iter()
        .filter_map(|item| text(item).map(str::to_owned))
        .collect())
}

pub(crate) fn number(value: Option<&Value>) -> f64 {
    value.and_then(arithmetic).unwrap_or(0.0)
}

/// An administrator's policy keys, as `managed.Managed`'s fields name them.
pub(crate) fn managed(value: &Value) -> Option<Managed> {
    let Value::Object(fields) = value else {
        return None;
    };
    let flag = |name: &str| fields.get(name).is_some_and(truthy);
    Some(Managed {
        disable_auto_resume: flag("disable_auto_resume"),
        force_observe_only: flag("force_observe_only"),
        disable_update_check: flag("disable_update_check"),
        disable_status_file: flag("disable_status_file"),
        max_recovery_attempts: fields
            .get("max_recovery_attempts")
            .and_then(|value| car_engine::py::int_of(value).ok()),
        quiet_hours: match fields.get("quiet_hours") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| match item {
                    Value::Object(map) => Some(map.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        },
        disable_power_action: flag("disable_power_action"),
    })
}
