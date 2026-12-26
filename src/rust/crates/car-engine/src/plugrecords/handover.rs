//! The one hand-over to a channel of the plug's, and what stands for one that was refused.
use car_machine::json::{Str, Value};
use car_machine::pyval::Py;

use crate::seam::LaunchGuard;

/// `plughands.Channel.send(thread, prompt, launch_guard=guard, client_id=client)`: the guard entered first, and the
/// plug's channel called only where it permitted the launch. A channel that first starts a session of its own asks the
/// guard again once that is open: consent and quiet hours as they are then, and nothing of Codex's a second time.
pub(crate) fn guarded_send(
    channel: &dyn car_policy::plug::Channel,
    thread_id: &str,
    words: &Str,
    client_id: Option<&str>,
    guard: &dyn LaunchGuard,
) -> Py<Value> {
    let permitted = guard.enter(&mut Value::Bool)?;
    if !matches!(permitted, Value::Bool(true)) {
        return Ok(refused_launch());
    }
    let still = || matches!(guard.enter(&mut Value::Bool), Ok(Value::Bool(true)));
    Ok(channel.send(thread_id, words, client_id, &still))
}

/// What a channel or a route answers when its launch guard refused it.
pub(crate) fn refused_launch() -> Value {
    Value::Object(crate::py::row(vec![
        ("outcome", Value::from("not_started")),
        ("error_code", Value::from("queue_consent_refused")),
    ]))
}
