//! The offline Cloud picker as `fake.json` scripts it.
use serde_json::Value;
use std::path::Path;

#[path = "cloud_picker.rs"]
mod picker;

pub fn list(script: &Value, folder: &Path) -> i32 {
    let Some(ids) = script["ids"].as_array() else {
        return 2;
    };
    let script = picker::Script {
        scenario: script["scenario"].as_str().unwrap_or_default(),
        ids: ids.iter().filter_map(Value::as_str).collect(),
        page: script["page"].as_u64().unwrap_or(25) as usize,
        title: script["title"].as_str(),
    };
    picker::list(&script, folder)
}
