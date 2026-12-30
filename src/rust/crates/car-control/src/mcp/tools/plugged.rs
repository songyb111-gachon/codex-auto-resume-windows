use super::*;

/// `PLUGGED_KEYS`: what a plug's tool is let through as.
const PLUGGED_KEYS: &[&str] = &["name", "title", "description", "inputSchema", "annotations"];

/// `PLUGGED_NAME.fullmatch(name)`: `[a-z][a-z0-9_]{2,63}`.
fn plugged_name(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let rest = characters.as_str();
    first.is_ascii_lowercase()
        && (2..=63).contains(&rest.len())
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn declared(tool: &Map) -> bool {
    if !matches!(tool.get("description"), Some(Value::Str(_))) {
        return false;
    }
    if !matches!(tool.get("title"), None | Some(Value::Str(_))) {
        return false;
    }
    let Some(Value::Object(schema)) = tool.get("inputSchema") else {
        return false;
    };
    if schema.get("type") != Some(&Value::from("object"))
        || schema.get("additionalProperties") != Some(&Value::Bool(false))
    {
        return false;
    }
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return false;
    };
    if !properties
        .values()
        .all(|value| matches!(value, Value::Object(_)))
    {
        return false;
    }
    if let Some(required) = schema.get("required") {
        let Value::Array(items) = required else {
            return false;
        };
        if !items
            .iter()
            .all(|key| matches!(key,Value::Str(name) if properties.contains_key(name)))
        {
            return false;
        }
    }
    let Some(Value::Object(notes)) = tool.get("annotations") else {
        return false;
    };
    ["readOnlyHint", "destructiveHint"]
        .iter()
        .all(|hint| matches!(notes.get(*hint), Some(Value::Bool(_))))
}

/// `plugged_tools(declared)`: the tools a plug declared that may be offered, in its order, each once, after core's.
pub fn plugged_tools(declared_tools: Option<&Value>) -> Vec<Value> {
    let Some(Value::Array(declared_tools)) = declared_tools else {
        return Vec::new();
    };
    let mut taken: Vec<&str> = definitions().into_iter().map(|tool| tool.name).collect();
    let mut kept = Vec::new();
    for tool in declared_tools {
        let Value::Object(map) = tool else { continue };
        let Some(Value::Str(name)) = map.get("name") else {
            continue;
        };
        let Some(name) = name
            .as_str()
            .filter(|name| plugged_name(name) && !taken.contains(name))
        else {
            continue;
        };
        if declared(map) {
            taken.push(name);
            let mut out = Map::new();
            for key in PLUGGED_KEYS {
                if let Some(value) = map.get(*key) {
                    out.insert(Str::from(*key), value.clone());
                }
            }
            kept.push(Value::Object(out));
        }
    }
    kept
}
