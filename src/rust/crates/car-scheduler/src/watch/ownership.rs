//! An edit can leave both the marker and the queue id intact (A17). The claim's digest of its words is there to see that,
//! and for nothing else: an item is a person's only where the digest is known and the item's words are known to be others.
//! A claim with none (v0.6.28 queued it) and an item that cannot be compared are ours by marker and queue id, as they were.
use super::*;

fn original(row: &Row) -> Option<String> {
    let gates = columns(row).gate_eval().as_str()?;
    let fields = car_machine::json::from_str(gates)
        .ok()?
        .into_object()
        .ok()?;
    columns(&fields).words_hash().as_str().map(str::to_owned)
}

fn others(item: ColumnsRef<'_>, sent: &str) -> bool {
    item.words_hash().as_str().is_some_and(|now| now != sent)
}

/// Where our own digest should stand is something that cannot be read. A claim that never had one is not that.
fn illegible(row: &Row) -> bool {
    let gates = columns(row).gate_eval();
    if original(row).is_some() || !gates.is_set() {
        return false;
    }
    gates
        .as_str()
        .and_then(|gates| car_machine::json::from_str(gates).ok()?.into_object().ok())
        .is_none_or(|fields| !columns(&fields).words_hash().absent())
}

/// What one look says of one item of Codex's queue: whether it is a row to delete.
#[derive(Clone, Copy)]
pub(super) enum Target<'a> {
    Row(&'a str),
    /// A reduced receipt may identify an item, but never supplies a deletion target. Its id stays for correlation even
    /// after a failed or repaired open. Codex's queue ids are text: any other value could not name a row to delete.
    Unnamed,
    /// Seen with other words than ours. No later look makes it ours again.
    Theirs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Deleted {
    Yes,
    No,
    Theirs,
}

fn deletion_id(item: ColumnsRef<'_>) -> Option<&str> {
    if item.read_only().coerced() {
        None
    } else {
        item.item_id().as_str()
    }
}

pub(super) fn targets<'a, H: Host>(
    host: &H,
    row: &Row,
    items: impl Iterator<Item = ColumnsRef<'a>>,
) -> Vec<Target<'a>> {
    let sent = original(row).filter(|_| host.watch_source().queue_fingerprints());
    let target = |item: ColumnsRef<'a>| {
        if sent.as_ref().is_some_and(|sent| others(item, sent)) {
            return Target::Theirs;
        }
        deletion_id(item).map_or(Target::Unnamed, Target::Row)
    };
    items.map(target).collect()
}

/// `_delete(thread, queue_id)`: whether the backend said the delete happened (`is True`); a failure is no.
pub(super) fn delete<H: Host>(
    host: &mut H,
    row: &Row,
    thread: &str,
    target: Target<'_>,
    strict: bool,
) -> Deleted {
    let queue_id = match target {
        Target::Row(id) => id,
        Target::Unnamed => return Deleted::No,
        Target::Theirs => return Deleted::Theirs,
    };
    if strict || host.watch_source().queue_fingerprints() {
        match unchanged(host, row, thread, queue_id, strict) {
            Deleted::Yes => {}
            other => return other,
        }
    }
    match host.delete_queue(thread, queue_id) {
        Ok(Value::Bool(true)) => Deleted::Yes,
        _ => Deleted::No,
    }
}

/// Whether the item may go. Asked again at the delete, including duplicate receipts and items that returned after a
/// withdrawal: a person can have written over the words since the look that decided it. What cannot be compared goes only
/// by a person's own stop. What this program decided by itself can wait, and so can an installation.
fn unchanged<H: Host>(host: &H, row: &Row, thread: &str, id: &str, strict: bool) -> Deleted {
    let unread = || {
        if !strict && by_person(host, row) {
            Deleted::Yes
        } else {
            Deleted::No
        }
    };
    let Some(sent) = original(row) else {
        return if illegible(row) {
            unread()
        } else {
            Deleted::Yes
        };
    };
    let proof = host.proof(row);
    let Ok(items) = host.watch_source().queued_rows(thread, &proof) else {
        return unread();
    };
    let mut items = items.iter().map(columns);
    let Some(item) = items.find(|item| deletion_id(*item) == Some(id)) else {
        return Deleted::No;
    };
    match item.words_hash().as_str() {
        Some(now) if now == sent => Deleted::Yes,
        Some(_) => Deleted::Theirs,
        None => unread(),
    }
}

/// Whether a person stopped this one: by cancelling it, or by a switch that is off now or was when it was taken back.
fn by_person<H: Host>(host: &H, row: &Row) -> bool {
    const STOPS: &[&str] = &[
        "cancel",
        "thread_disabled",
        "paused",
        "paused_unknown",
        "observe_only",
        "observe_only_unknown",
    ];
    if columns(row).cancel_requested().coerced() || withdrawn_for(row, STOPS) {
        return true;
    }
    let store = host.watch_store();
    store
        .try_thread_enabled(&thread_of(row))
        .is_ok_and(|enabled| !enabled)
        || store.session_settings().is_ok_and(|settings| {
            !settings.enabled().coerced() || host.observing(settings.as_row())
        })
}

pub(super) fn edited<H: Host>(host: &mut H, row: &Row, items: &[Map]) -> Result<bool, Fault> {
    let Some(sent) = original(row) else {
        return Ok(false);
    };
    if items.is_empty() || !items.iter().all(|item| others(columns(item), &sent)) {
        return Ok(false);
    }
    hand_over(host, row)?;
    Ok(true)
}

/// The item is its author's now: nothing is deleted and nothing more is sent.
pub(super) fn hand_over<H: Host>(host: &mut H, row: &Row) -> Result<(), Fault> {
    let mut current = None;
    if state_of(row) == Some(RecordState::WithdrawnUnconfirmed) {
        // It came back after a withdrawal, which is then no longer one that can be settled.
        host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some("withdraw_unconfirmed"),
            None,
            None,
            Row::new(),
        )?;
        let key = InterruptionId::new(key_of(row).into());
        current = host.watch_store().record(&key)?;
        if current.is_none() {
            return Ok(());
        }
    }
    host.transition(
        current.as_ref().map_or(row, |record| record.to_row()),
        RecordState::HandedOver.as_str(),
        Some("queued_item_edited"),
        None,
        None,
        Row::new(),
    )?;
    Ok(())
}

/// A reader which knows only the marker cannot safely take over this claim.
pub fn fingerprinted(row: &Row) -> bool {
    original(row).is_some()
}

/// One look, never a send. Give an edit to its author. For an unchanged item use the ordinary
/// withdrawal window, including its protection against a late delivery, without changing Pause.
pub fn handover<H: Host>(host: &mut H, row: &Row) -> Py<bool> {
    let Some(sent) = original(row) else {
        return Ok(true);
    };
    let (thread, proof) = (thread_of(row), host.proof(row));
    let items = host.watch_source().queued_rows(&thread, &proof)?;
    if items.is_empty() {
        if taken_back(row) {
            return Ok(true);
        }
        if let Some(id) = columns(row).queue_id().as_str() {
            let known = host.watch_source().queue_row(&thread, id, &proof)?;
            if columns(&known).exists().coerced() {
                if columns(&known).has_marker().coerced() {
                    return Ok(false);
                }
                hand_over(host, row).map_err(|fault| fault.class())?;
                return Ok(true);
            }
        }
        let history = host.watch_source().marker_rows(&thread, &proof)?;
        if let [one] = &history[..] {
            correlate(host, row, one)?;
            return Ok(true);
        }
        // A launch with no receipt may still turn up. Let this watcher follow it first.
        return Ok(state_of(row) == Some(RecordState::SubmissionUnknown)
            && !stops::following(host, row, host.clock()).map_err(|e| e.class())?);
    }
    if edited(host, row, &items).map_err(|fault| fault.class())? {
        return Ok(true);
    }
    let [item] = &items[..] else { return Ok(false) };
    if columns(item).words_hash().as_str() != Some(&sent) {
        return Ok(false);
    }
    // A second deletion must never start a fresh release window.
    if stops::settling(row) {
        return Ok(stops::returned_checked(host, row, &items, true, None)
            .map_err(|e| e.class())?
            && host.watch_source().queued_rows(&thread, &proof)?.is_empty());
    }
    let reason = stops::requested(host, row)
        .map_err(|e| e.class())?
        .unwrap_or_else(|| {
            if state_of(row) == Some(RecordState::Queued) && !was_resent(row) {
                "paused"
            } else {
                "paused_unknown"
            }
            .to_owned()
        });
    stops::withdraw_checked(
        host,
        row,
        &targets(host, row, [columns(item)].into_iter()),
        &reason,
        true,
        None,
    )
    .map_err(|fault| fault.class())?;
    let after = host.watch_store().get(&key_of(row))?;
    Ok(after.is_some_and(|after| taken_back(&after))
        && host.watch_source().queued_rows(&thread, &proof)?.is_empty())
}

/// Withdrawn, and Codex said the item was deleted.
fn taken_back(row: &Row) -> bool {
    state_of(row) == Some(RecordState::WithdrawnUnconfirmed)
        && columns(row).withdraw_deleted().coerced()
}
