//! SurfaceRenderWindows.TrayPlaceCase over a job's in-memory keys only.
use super::*;
use car_platform::{
    paths::{normcase, normpath},
    registry::{FakeRegistry, Root::CurrentUser, TYPE_DWORD, TYPE_SZ, Value as Stored},
    ui::tray::Placement,
};
use std::time::{Duration, Instant};

fn same(path: &str) -> Value {
    normcase(&normpath(path)).into()
}
fn numeric(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(x) => Some(f64::from(u8::from(*x))),
        _ => number(v),
    }
}
fn executable(s: &str, folders: &Value) -> Option<String> {
    let path = if s.starts_with('{')
        && let Some(i) = s.find('}')
    {
        let Value::Str(folder) = get(folders, &s[..=i]) else {
            return None;
        };
        folder.as_str()?.to_owned() + &s[i + 1..]
    } else {
        s.to_owned()
    };
    (!path.starts_with('{')).then_some(path)
}
// Translate the supplied values to the types Explorer uses. The live icon
// always has UID 1. Map a match against the supplied UID to that same ID.
fn registry(keys: &Value, folders: &Value, uid: f64) -> FakeRegistry {
    let reg = FakeRegistry::new();
    let Value::Object(keys) = keys else {
        return reg;
    };
    for (path, key) in keys {
        let Some(path) = path.as_str() else { continue };
        if crate::words::flag(key, "broken") {
            reg.deny_key(CurrentUser, path);
            continue;
        }
        let fields = get(key, "values");
        let mut values = vec![];
        if path == Placement::NOTIFY_KEY {
            let name = "SystemTrayChevronVisibility";
            if numeric(get(fields, name)) == Some(0.) {
                values.push((name, Stored::Int(0), TYPE_DWORD))
            }
        } else {
            if numeric(get(fields, "UID")) == Some(uid) {
                values.push(("UID", Stored::Int(1), TYPE_DWORD))
            }
            if get(fields, "IconGuid") != &Value::Null {
                values.push(("IconGuid", Stored::Int(1), TYPE_DWORD))
            }
            if let Value::Str(s) = get(fields, "ExecutablePath")
                && let Some(path) = s.as_str().and_then(|s| executable(s, folders))
            {
                values.push(("ExecutablePath", Stored::Str(path), TYPE_SZ))
            }
            values.push((
                "IsPromoted",
                Stored::Int(u32::from(crate::words::flag(fields, "IsPromoted"))),
                TYPE_DWORD,
            ));
        }
        reg.seed(CurrentUser, path, &values)
    }
    reg
}
fn open(windows: &Value) -> Value {
    [
        "TopLevelWindowForOverflowXamlIsland",
        "NotifyIconOverflowWindow",
    ]
    .into_iter()
    .any(|class| {
        list(windows)
            .iter()
            .filter(|w| string(at(w, 0)) == class)
            .take(16)
            .any(|w| car_machine::pyval::truthy(at(w, 1)) && n(at(w, 2)) == 0)
    })
    .into()
}
pub(super) fn plan(task: &Value) -> Answer<Value> {
    let mut placement = Placement::default();
    let start = Instant::now();
    let exe = text(task, "executable");
    let uid = number(get(task, "uid")).ok_or("uid")?;
    let mut answers = vec![];
    for step in list(get(task, "steps")) {
        let keys = get(step, "keys");
        let reg = registry(keys, get(task, "folders"), uid);
        let dt = Duration::try_from_secs_f64(number(get(step, "clock")).ok_or("clock")?)
            .map_err(|_| "clock")?;
        let entries = match get(get(keys, Placement::SETTINGS_KEY), "subkeys") {
            Value::Array(a) => Some(a.iter().map(|k| string(k).to_owned()).collect()),
            _ => None,
        };
        let answer = placement.recorded(&reg, entries, exe, start.checked_add(dt).ok_or("clock")?);
        answers.push(answer.map_or(Value::Null, Value::Bool))
    }
    Ok(object([
        ("answers", Value::Array(answers)),
        ("executable", same(exe)),
        ("paths", each(get(task, "paths"), |s| same(string(s)))),
        ("open", each(get(task, "overflow"), open)),
    ]))
}
#[test]
fn supplied_folders_only_and_the_sixteen_window_bound() {
    let dirs = object([("{folder}", "D:/ExampleUser".into())]);
    assert_eq!(
        executable("{folder}/app", &dirs).as_deref(),
        Some("D:/ExampleUser/app")
    );
    assert!(executable("{unknown}/app", &dirs).is_none());
    let item = |shown| {
        tuple([
            "NotifyIconOverflowWindow".into(),
            Value::Bool(shown),
            Value::Null,
        ])
    };
    let mut windows = vec![item(false); 16];
    windows.push(item(true));
    assert_eq!(open(&Value::Array(windows.clone())), Value::Bool(false));
    windows.remove(0);
    assert_eq!(open(&Value::Array(windows)), Value::Bool(true));
}
