//! `_tool(name, arguments)`: the MCP server's answer to each of its own tools.

use super::*;

/// Said after the count when the list is as long as it may be (v0.6.29).
const OLDER_LEFT_OUT: &str =
    " That is as many as one list holds: finished recoveries older than these are not in it.";

use super::answer::{
    Start, Status, changed, events, history, message, note, preview_text, statistics,
};

impl Server<'_> {
    pub(super) fn tool(&self, call: Call<'_>) -> Out<Value> {
        let control = self.control;
        match call {
            Call::OpenSettings => {
                let data = self.snapshot()?;
                let summary = Status::panel(&data)?;
                Ok(reply(
                    summary,
                    &data,
                    Some(object([("openai/outputTemplate", string(SETTINGS_UI))])),
                ))
            }
            Call::GetStatus => {
                let status = self.status()?;
                let summary = Status::summary(&status)?;
                Ok(reply(summary, &status, None))
            }
            Call::ListPending { include_finished } => {
                let (rows, left) = if include_finished {
                    control.history_and_waiting()?
                } else {
                    (control.list_pending(false, None)?, false)
                };
                let mut summary = format!(
                    "{} recover{} listed.",
                    rows.len(),
                    if rows.len() == 1 { "y" } else { "ies" }
                );
                if left {
                    summary.push_str(OLDER_LEFT_OUT);
                }
                Ok(reply(
                    summary,
                    &object([("pending", Value::Array(rows))]),
                    None,
                ))
            }
            Call::UpdateSettings { changes, names } => {
                let values = control.update_settings(changes)?;
                let mut said = b"Updated ".to_vec();
                for (index, key) in names.iter().enumerate() {
                    if index > 0 {
                        said.extend_from_slice(b", ");
                    }
                    said.extend_from_slice(key.as_bytes());
                }
                said.push(b'.');
                Ok(reply(
                    Str::from_surrogatepass(said).unwrap_or_default(),
                    &object([("settings", Value::Object(values))]),
                    None,
                ))
            }
            Call::PreviewRecoveryMessage { category, changes } => {
                let preview =
                    control.preview_continuation(category, changes, &Value::Null, &Value::Null)?;
                let said = preview_text(&preview)?;
                Ok(reply(said, &object([("preview", preview)]), None))
            }
            Call::RestoreDefaultSettings => {
                let mut saved = control.restore_settings(true)?;
                // Keep Dashboard text on disk and out of the reset reply.
                let mut kept = false;
                for (name, value) in &mut saved {
                    if name
                        .as_str()
                        .is_some_and(car_policy::settings::is_custom_text)
                        && *value != Value::Null
                    {
                        kept = true;
                        *value = Value::Null;
                    }
                }
                let summary = if kept {
                    "Settings restored to their defaults. Custom and conversation messages were kept."
                } else {
                    "Settings restored to their defaults."
                };
                Ok(reply(
                    summary,
                    &object([("settings", Value::Object(saved))]),
                    None,
                ))
            }
            Call::PauseAutoRecovery => {
                let done = control.set_enabled(false)?;
                Ok(reply(
                    "Automatic recovery is paused. Nothing will be sent until it is resumed.",
                    &done,
                    None,
                ))
            }
            Call::TurnOffPowerAction => {
                let done = control.disarm_power_action("mcp")?;
                let changed = changed(&done);
                Ok(reply(
                    if changed {
                        "The power action is off: this PC stays on when the recoveries finish."
                    } else {
                        "The power action was already off."
                    },
                    &done,
                    None,
                ))
            }
            Call::ResumeAutoRecovery => {
                let done = control.set_enabled(true)?;
                Ok(reply(
                    "Automatic recovery is on again. Every check still applies.",
                    &done,
                    None,
                ))
            }
            Call::CancelRecovery(id) => {
                let done = control.cancel_interruption(id, "mcp")?;
                let said = format!("{}.", capitalised(&message(&done)?));
                Ok(reply(said, &done, None))
            }
            Call::ResetRecoveryBudget(id) => {
                let done = control.reset_recovery_budget(id, "mcp")?;
                let mut said =
                    "Attempts restored; it is waiting again. Nothing was sent.".to_owned();
                if let Some(note) = answer::optional_note(&done)? {
                    said.push_str(" Note: ");
                    said.push_str(&note);
                    said.push('.');
                }
                Ok(reply(said, &done, None))
            }
            Call::PostponeRecovery {
                id,
                thread,
                preset,
                minutes,
            } => {
                let done = control.postpone(id, thread, &Value::Null, preset, &minutes, "mcp")?;
                Ok(reply(
                    "Postponed: nothing is sent for it before not_before. Nothing was sent; every check still applies.",
                    &done,
                    None,
                ))
            }
            Call::ReleaseHold { id, thread } => {
                let done = control.release_hold(id, thread, "mcp")?;
                Ok(reply(
                    "It may continue now. Nothing was sent; the watcher still runs every check.",
                    &done,
                    None,
                ))
            }
            Call::DisableConversationRecovery(thread) => {
                let done = control.cancel_thread(thread, "mcp")?;
                Ok(reply(
                    "Automatic recovery is off for that conversation.",
                    &done,
                    None,
                ))
            }
            Call::EnableConversationRecovery(thread) => {
                let done = control.set_thread_enabled(thread, true, "mcp")?;
                Ok(reply(
                    "Automatic recovery is on again for that conversation. Nothing was sent; every check still applies.",
                    &done,
                    None,
                ))
            }
            Call::GetRecoveryStatistics(days) => {
                let done = control.statistics(days.as_ref())?;
                let said = statistics(&done)?;
                Ok(reply(said, &done, None))
            }
            Call::GetRecoveryTimeline(id) => {
                let done = control.timeline(id)?;
                let events = events(&done)?;
                Ok(reply(format!("{events} events."), &done, None))
            }
            Call::ClearRecoveryHistory => {
                let done = control.clear_history(&Default::default(), "mcp")?;
                let said = history(&done)?;
                Ok(reply(said, &done, None))
            }
            Call::StartWatcher => {
                let done = control.start_watcher()?;
                let launch = Start::read(&done);
                let mut said = launch.wording.to_owned();
                let mut done = done;
                if launch.started {
                    let ends = control.launch_ends_with_job();
                    if let Value::Object(map) = &mut done {
                        map.insert(
                            Str::from("ends_with_codex"),
                            ends.map_or(Value::Null, Value::Bool),
                        );
                    }
                    if ends != Some(false) && !launch.exited {
                        said.push(' ');
                        said.push_str(ends_with_codex(ends));
                    }
                }
                Ok(reply(said, &done, None))
            }
            Call::RetryNow(id) => {
                let done = control.request_retry_now(id, "mcp")?;
                let said = format!(
                    "{}. The watcher still revalidates it, still needs the conversation open, and still refuses anything uncertain.",
                    capitalised(&note(&done)?)
                );
                Ok(reply(said, &done, None))
            }
            Call::Extension { name, arguments } => self.plugged_call(name, arguments),
        }
    }
}
