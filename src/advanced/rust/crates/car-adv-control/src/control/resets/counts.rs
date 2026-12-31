//! How many of the reset actions wait.

use super::*;

/// `counts(runtime)`: what P10's status shows of the reset actions - counts only; empty where none waits.
pub fn counts(runtime: &dyn Context) -> Map {
    let Ok(rules) = state(runtime, "reset_rules")
        .and_then(|store| store.reset_rules(&NULL, &Value::Bool(true)))
    else {
        return Map::new();
    };
    if rules.is_empty() {
        return Map::new();
    }
    let count =
        |test: &dyn Fn(&Row) -> bool| int(rules.iter().filter(|rule| test(rule)).count() as i64);
    let mut map = Map::new();
    map.insert(
        Str::new("messages"),
        count(&|rule| is(&get(rule, "capability"), MESSAGE)),
    );
    map.insert(
        Str::new("credit_rules"),
        count(&|rule| is(&get(rule, "capability"), CREDIT)),
    );
    map.insert(
        Str::new("ready"),
        count(&|rule| is(&get(rule, "state"), RuleState::Ready.as_str())),
    );
    map
}
