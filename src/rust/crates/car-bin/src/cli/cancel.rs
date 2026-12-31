//! A notification's cancel, and what it says where there was nothing left to change.
use super::*;

const FINISHED: &str = "had already finished";

/// One try of the activation's cancel: the thread, an exit code already decided, or a busy store (retried).
pub(super) fn once(app: &App, id: &str, io: &mut Io) -> Result<Result<(String, bool), i32>, ()> {
    let now = app.host().now();
    let opened = app.open_state().map_err(|_| ())?;
    let found =
        match &opened {
            Opened::Legacy(store) => store.cancel_for_notice(id, now).map_err(|_| ())?.map(
                |(thread, changed, requested)| (thread, (!changed).then_some(FINISHED), requested),
            ),
            Opened::Store(store) => match store.get(id).map_err(|_| ())? {
                Some(record) => {
                    let result = store
                        .cancel_interruption(id, now, "toast")
                        .map_err(|_| ())?;
                    let requested = car_surface::notifier::cancel_requested(
                        result.as_ref().and_then(|m| m.get("effects")),
                    );
                    let thread = text_of(Some(get(&record, "thread_id")));
                    let kept =
                        result.is_some_and(|map| map.get("changed") == Some(&Value::Bool(false)));
                    let kept = match kept {
                        true if store.being_withdrawn(id, now).map_err(|_| ())? => {
                            Some("is still being taken back")
                        }
                        kept => kept.then_some(FINISHED),
                    };
                    Some((thread, kept, requested))
                }
                None => None,
            },
        };
    drop(opened);
    let Some((thread, kept, requested)) = found else {
        app.info(io, "activation ignored: no record for that interruption");
        return Ok(Err(EXIT_ERROR));
    };
    if let Some(why) = kept {
        app.info(
            io,
            &format!("thread {thread}: the notification's cancel changed nothing; it {why}"),
        );
        io.say(&format!("thread {thread} {why}; nothing changed"));
        return Ok(Err(EXIT_OK));
    }
    Ok(Ok((thread, requested)))
}
