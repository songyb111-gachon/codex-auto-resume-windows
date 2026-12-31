//! Scoped calls by name for advserve and advstore.
use super::{Call, Error, Result, Value, boolean, call, int, keyed, maybe, rows};
use crate::state::scoped::{Handle, Scoped};

/// `state.scoped(capability, on, verdict, armed).<name>(...)`, or one of its handles' (`resets.save_windows`, ...).
pub fn scoped_call(scoped: &Scoped<'_>, name: &str, c: Call<'_>) -> Result<Value> {
    let state = scoped.state;
    let handle: Handle<'_> = scoped.handle();
    let mine = &scoped.capability;
    let n = Value::Null;
    let t = Value::Bool(true);
    Ok(match name {
        "now" | "resets.now" | "prompts.now" | "meter.now" => Value::Float(scoped.now()),
        "options" => Value::Object(scoped.options()?),
        "wordings" => Value::Object(scoped.wordings()?),
        "options_of" => Value::Object(scoped.options_of(&c.need(Some(0), "other")?)?),
        "rules" => rows(scoped.rules()?),
        "admission" => maybe(scoped.admission(&c.need(Some(0), "interruption_id")?)?),
        "count" => boolean(scoped.count(&c.need(Some(0), "code")?)?),
        "sample" => boolean(scoped.sample(&c.need(Some(0), "code")?)?),
        "resent" => boolean(scoped.resent(&c.need(Some(0), "interruption_id")?)?),
        "channel_paid" => boolean(scoped.channel_paid(
            &c.need(Some(0), "interruption_id")?,
            &c.need(Some(1), "claimed_at")?,
        )?),
        "request" => maybe(scoped.request(&c.need(Some(0), "interruption_id")?)?),
        "since" => scoped.since()?,
        "stamped" => scoped.stamped(&c.need(Some(0), "key")?)?,
        "stamp" => boolean(scoped.stamp(&c.need(Some(0), "key")?, &c.need(Some(1), "value")?)?),
        "unstamp" => boolean(scoped.unstamp(&c.need(Some(0), "key")?)?),
        "stamped_of" => scoped.stamped_of(&c.need(Some(0), "other")?, &c.need(Some(1), "key")?)?,
        "continuations_of" => rows(scoped.continuations_of(
            &c.need(Some(0), "other")?,
            &c.need(Some(1), "thread_id")?,
            &c.or(Some(2), "pending", t.clone()),
        )?),
        "counted_since" => {
            int(scoped.counted_since(&c.need(Some(0), "code")?, &c.need(Some(1), "since")?)?)
        }
        "stored_on" => boolean(scoped.stored_on()?),
        "journal_times" => Value::Array(scoped.journal_times(
            &c.need(Some(0), "other")?,
            &c.need(Some(1), "word")?,
            &c.need(Some(2), "since")?,
        )?),
        "passed" => boolean(scoped.passed(&c.need(Some(0), "measurement")?)),
        "failed" => boolean(scoped.failed(&c.need(Some(0), "measurement")?)),
        "armed" => boolean(scoped.armed(&c.need(Some(0), "other")?)),
        "resets.on" | "continuations.on" | "prompts.on" | "meter.on" | "runs.on"
        | "analytics.on" | "opens.on" | "steers.on" => boolean(handle.is_on()),
        // resets
        "resets.windows" => keyed(state.windows()?),
        "resets.reading" => Value::Object(state.reading()?),
        "resets.reset_rules" => {
            rows(state.reset_rules(&c.opt(None, "capability"), &c.or(None, "pending", t))?)
        }
        "resets.reset_rule" => maybe(state.reset_rule(&c.need(Some(0), "rule_id")?)?),
        "resets.credit_spends" => rows(state.credit_spends(&c.opt(Some(0), "since"))?),
        "resets.end_rule" => {
            handle.resets_own(&c.need(Some(0), "rule_id")?)?;
            call(state, "end_rule", c)?
        }
        "resets.save_windows"
        | "resets.set_reading"
        | "resets.change_rule"
        | "resets.add_credit_spend"
        | "resets.finish_credit_spend"
        | "resets.retry_credit_spend"
        | "resets.drop_credit_spend"
        | "resets.carry_message" => {
            handle.resets_writing()?;
            call(state, &name["resets.".len()..], c)?
        }
        "resets.carried_message" => boolean(
            handle.resets_carried(&c.need(Some(0), "rule_id")?, &c.need(Some(1), "started")?)?,
        ),
        "resets.message_expired" => boolean(handle.resets_expired(&c.need(Some(0), "rule_id")?)?),
        // continuations
        "continuations.get" => maybe(handle.continuation(&c.need(Some(0), "key")?)?),
        "continuations.mine" => rows(state.continuations(
            mine,
            &c.opt(Some(0), "thread_id"),
            &c.or(Some(1), "pending", t),
        )?),
        "continuations.last" => {
            maybe(state.last_continuation(&c.need(Some(0), "thread_id")?, mine)?)
        }
        "continuations.add" => {
            handle.continuations_writing()?;
            boolean(state.add_continuation(
                &c.need(Some(0), "key")?,
                mine,
                &c.need(Some(1), "kind")?,
                &c.need(Some(2), "thread_id")?,
                &c.need(Some(3), "words")?,
                &c.need(None, "ordinal")?,
                &c.or(None, "chain", int(1)),
                &n,
            )?)
        }
        "continuations.hold" => {
            handle.continuations_writing()?;
            boolean(state.add_held_continuation(
                &c.need(Some(0), "key")?,
                mine,
                &c.need(Some(1), "kind")?,
                &c.need(Some(2), "thread_id")?,
                &c.need(None, "ordinal")?,
                &c.or(None, "chain", int(1)),
                &n,
            )?)
        }
        "continuations.note" => {
            handle.continuations_writing()?;
            boolean(state.note_continuation(
                &c.need(Some(0), "key")?,
                mine,
                &c.need(Some(1), "kind")?,
                &c.need(Some(2), "thread_id")?,
                &c.need(Some(3), "reason")?,
                &c.opt(None, "ordinal"),
                &c.or(None, "chain", int(0)),
                &n,
            )?)
        }
        "continuations.end" => {
            handle.continuations_writing()?;
            int(state.end_continuations(
                &c.need(Some(0), "reason")?,
                mine,
                &c.opt(None, "thread_id"),
                &n,
            )?)
        }
        "continuations.unword" => {
            handle.continuations_writing()?;
            boolean(state.hold_continuation(&c.need(Some(0), "answer_id")?, mine)?)
        }
        "continuations.doubt" => {
            handle.continuations_writing()?;
            boolean(state.doubt_continuation(&c.need(Some(0), "answer_id")?, mine, &n)?)
        }
        "continuations.kept" => state.keep_going(&c.opt(Some(0), "thread_id"))?,
        "continuations.kept_used" => {
            handle.continuations_writing()?;
            call(state, "keep_going_used", c)?
        }
        "continuations.stop_kept" => {
            handle.continuations_writing()?;
            int(state.stop_keep_going(
                &c.need(Some(0), "reason")?,
                &c.opt(None, "thread_id"),
                &n,
            )?)
        }
        // prompts
        "prompts.prompts" => call(state, "prompts", c)?,
        "prompts.prompt" => call(state, "prompt", c)?,
        "prompts.occur" => boolean(handle.prompts_occur(
            &c.need(Some(0), "prompt_id")?,
            &c.need(Some(1), "key")?,
            &c.need(Some(2), "thread_id")?,
            &c.need(Some(3), "due_at")?,
        )?),
        "prompts.change" => {
            handle.prompts_writing()?;
            call(state, "change_prompt", c)?
        }
        "prompts.drop" => boolean(handle.prompts_drop(&c.need(Some(0), "key")?)?),
        "prompts.end" => {
            handle.prompts_writing()?;
            int(state.end_prompts(&c.need(Some(0), "reason")?, &c.opt(None, "thread_id"), &n)?)
        }
        // meter
        "meter.rows" => keyed(state.meter()?),
        "meter.save" => int(handle.meter_save(&c.need(Some(0), "windows")?)?),
        "meter.mark" => {
            handle.meter_writer()?;
            call(state, "mark_meter", c)?
        }
        // runs: written whatever the capability stands at
        "runs.live" => rows(handle.runs_live()?),
        "runs.started" => {
            state.run_started(
                &c.need(Some(0), "key")?,
                mine,
                &c.need(Some(1), "thread_id")?,
                &c.need(None, "started_at")?,
                &c.need(None, "ends_by")?,
            )?;
            n
        }
        "runs.ended" => {
            boolean(state.run_ended(&c.need(Some(0), "key")?, &c.need(Some(1), "end")?, &n)?)
        }
        "runs.owe" => {
            state.run_owed(
                &c.need(Some(0), "key")?,
                mine,
                &c.need(Some(1), "thread_id")?,
                &c.need(Some(2), "model")?,
                &c.need(None, "started_at")?,
                &c.need(None, "ends_by")?,
            )?;
            n
        }
        "runs.restored" => boolean(state.run_restored(&c.need(Some(0), "key")?)?),
        "runs.owed" => rows(state.runs_owed(mine)?),
        "runs.prune" => int(state.prune_runs(&c.need(Some(0), "before")?, mine)?),
        // analytics
        "analytics.files" => Value::Object(handle.analytics_files()?),
        "analytics.ingest" => {
            handle.analytics_ingest()?;
            call(state, "ingest_file", c)?
        }
        "analytics.sample" => {
            int(handle.analytics_sample(&c.need(Some(0), "windows")?, &c.opt(None, "at"))?)
        }
        // restarts
        "restarts.since" => rows(state.restarts_since(&c.need(Some(0), "since")?)?),
        "restarts.noted" => boolean(handle.restarts_noted(
            &c.need(Some(0), "exit_code")?,
            &c.need(Some(1), "restarted")?,
        )?),
        // chat
        "chat.pending" => rows(handle.chat_pending()?),
        "chat.conversation_off" => {
            int(handle.chat_conversation_off(&c.need(Some(0), "record_id")?)?)
        }
        // opens
        "opens.opens" => call(state, "opens", c)?,
        "opens.add_open" => {
            handle.table_writing()?;
            call(state, "add_open", c)?
        }
        "opens.settle_open" => {
            handle.table_writing()?;
            call(state, "settle_open", c)?
        }
        // steers
        "steers.steers" => call(state, "steers", c)?,
        "steers.waiting" => rows(state.waiting_steers()?),
        "steers.claim" => {
            handle.table_writing()?;
            call(state, "claim_steer", c)?
        }
        "steers.settle" => boolean(handle.steers_settle(
            &c.need(Some(0), "steer_id")?,
            &c.need(Some(1), "state_word")?,
            &c.opt(Some(2), "reason"),
            &c.opt(Some(3), "at"),
        )?),
        "steers.cut_short" => int(state.settle_cut_short(&c.opt(Some(0), "at"))?),
        // account
        "account.seen" => {
            handle.account_guard(false)?;
            maybe(state.account_seen()?)
        }
        "account.save" => {
            handle.account_guard(true)?;
            call(state, "save_account_seen", c)?
        }
        _ => return Err(Error::python("AttributeError", name.to_string())),
    })
}
