//! Session badges and the reason a pending conversation must wait for VS Code.
use super::*;

/// The columns `surfaces::rows` and [`add`] read of a listed record: the status is asked at every look, and the
/// newest [`ROWS_READ`] whole records are 1.5 MB.
pub(super) const LISTED: &[&str] = &[
    "interruption_id",
    "home_key",
    "thread_id",
    "state",
    "last_error",
    "category",
    "gate_eval",
];

pub(super) fn add(
    runtime: &Runtime,
    listed: &[Map],
    shown: &mut Map,
    kinds_wanted: bool,
    background: bool,
) {
    let Some(source) = Reader::of(runtime) else {
        return;
    };
    let waiting = kinds_wanted && runtime.state.host_waiting().unwrap_or(true);
    let mut found = Map::new();
    let mut needed = Vec::new();
    let mut paused = Vec::new();
    let mut held = Vec::new();
    for row in listed {
        if pyval::truthy(&get(row, "home_key")) {
            continue;
        }
        let thread = get(row, "thread_id");
        let id = get(row, "interruption_id");
        let kind = if kinds_wanted {
            let Some(kind) = kind_of(&source, &thread) else {
                return;
            };
            if let Some(kind) = kind {
                found.insert(Str::new(&crate::state::py::py_str(&id)), text(kind));
            }
            kind
        } else {
            None
        };
        let state = get(row, "state");
        let host = kind == Some("agent_host");
        let error = get(row, "last_error");
        if host && waiting && kit::among(&state, car_machine::vocab_gen::domain_states::WAITING) {
            paused.push(id);
        } else if host && (is(&error, "held_by_other_session") || is(&state, "queued")) {
            held.push(id);
        } else if background
            && (is(&state, "waiting_for_app") || is(&error, "notLoaded"))
            && (host
                || crate::runtime::agent_host::requires_vscode(source.home().as_ref(), &thread)
                    == Some(true))
        {
            needed.push(id);
        }
    }
    if !found.is_empty() {
        shown.insert(Str::new("kinds"), Value::Object(found));
    }
    for (name, ids) in [
        ("agent_host_wait", paused),
        ("agent_host_held", held),
        ("vscode_required", needed),
    ] {
        if !ids.is_empty() {
            shown.insert(Str::new(name), Value::Array(ids));
        }
    }
}
