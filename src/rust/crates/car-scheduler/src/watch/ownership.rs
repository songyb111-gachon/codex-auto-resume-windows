//! An edit can leave both the marker and the queue id intact (A17).
use super::*;

fn original(row: &Row) -> Option<String> {
    let gates = text_of(row, "gate_eval")?;
    let fields = car_machine::json::from_str(gates)
        .ok()?
        .into_object()
        .ok()?;
    text_of(&fields, "words_hash").map(str::to_owned)
}

/// Check again at the delete, including duplicate receipts and items that
/// returned after a withdrawal. Never delete on an unreadable comparison.
pub(super) fn unchanged<H: Host>(host: &H, row: &Row, thread: &str, id: &str) -> bool {
    let Some(hash) = original(row) else {
        return false;
    };
    let proof = host.proof(row);
    host.watch_source()
        .queued_rows(thread, &proof)
        .is_ok_and(|items| {
            items.iter().any(|item| {
                text_of(item, "id") == Some(id)
                    && text_of(item, "words_hash") == Some(hash.as_str())
            })
        })
}

pub(super) fn edited<H: Host>(host: &mut H, row: &Row, items: &[Map]) -> Py<bool> {
    let Some(first) = items.first() else {
        return Ok(false);
    };
    let Some(hash) = original(row) else {
        // An older claim has no digest. Keep watching for delivery, without
        // claiming a person edited it or authorising a delete.
        if state_of(row) != Some(RecordState::SubmissionUnknown) {
            host.transition(
                row,
                "submission_unknown",
                Some("queue_cleanup_unconfirmed"),
                Some(60.0),
                None,
                row_of(vec![("queue_id", get(first, "id").clone())]),
            )?;
        }
        return Ok(true);
    };
    if items
        .iter()
        .any(|item| text_of(item, "words_hash") == Some(hash.as_str()))
    {
        return Ok(false);
    }
    host.transition(
        row,
        "handed_over",
        Some("queued_item_edited"),
        None,
        None,
        Row::new(),
    )?;
    Ok(true)
}
