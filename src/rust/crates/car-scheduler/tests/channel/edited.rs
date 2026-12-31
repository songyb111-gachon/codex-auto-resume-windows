//! What a person wrote over our words in Codex's queue is never deleted, and what cannot be compared only by their stop.
use super::*;

pub(super) type Read = Option<Vec<Option<&'static str>>>;

const OURS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const THEIRS: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const SECOND: &str = "00000000-0000-4000-8000-000000000002";

impl World {
    pub(super) fn tell_words(&self, items: &mut [Map]) -> Py<()> {
        let mut digests = self.digests.borrow_mut();
        let read = match &mut digests[..] {
            [] => return Ok(()),
            [last] => last.clone(),
            _ => digests.remove(0),
        };
        for (item, words) in items.iter_mut().zip(read.ok_or("SourceError")?) {
            item.insert("words_hash".into(), words.map_or(Value::Null, Value::from));
        }
        Ok(())
    }
}

fn sent() -> (&'static str, Value) {
    let gates = format!(r#"{{"words_hash":"{OURS}"}}"#);
    ("gate_eval", gates.into())
}

fn again(core: &Core, reads: Vec<Read>) {
    core.world.digests.replace(reads);
    core.world
        .queue
        .borrow_mut()
        .push((QUEUE_ID.into(), THREAD.into(), MARKER.into()));
}

#[test]
fn an_item_that_came_back_with_a_persons_words_is_theirs_whatever_a_second_read_says() {
    for reason in ["expired", "superseded", "projection_stale", "paused"] {
        for second in [None, Some(vec![None]), Some(vec![Some(OURS)])] {
            let mut core = withdrawn(reason, reason, false);
            core.world
                .rows
                .borrow_mut()
                .get_mut(KEY)
                .unwrap()
                .insert(sent().0.into(), sent().1);
            again(&core, vec![Some(vec![Some(THEIRS)]), second]);
            core.at(110.).at(125.).at(900.);
            assert_eq!(core.world.deleted.get(), 0, "{reason}");
            assert_eq!(core.world.queue.borrow().len(), 1);
            assert_eq!(core.state(), "handed_over", "{reason}");
            let told = Some("queued_item_edited");
            assert_eq!(text_of(&core.row(), "last_error"), told);
            assert_eq!(core.world.released.get(), 0);
        }
    }
}

#[test]
fn only_a_persons_stop_deletes_what_cannot_be_compared() {
    let ours = || Some(vec![Some(OURS)]);
    for stopped in [false, true] {
        for (second, own) in [
            (None, false),
            (Some(vec![None]), false),
            (Some(vec![Some(THEIRS)]), false),
            (ours(), true),
        ] {
            let edited = second == Some(vec![Some(THEIRS)]);
            let mut core = Core::new(Guarded::null());
            core.queued(&[sent()]);
            core.world.digests.replace(vec![ours(), second, ours()]);
            core.world.enabled.set(!stopped);
            core.at(300.);
            let deleted = own || (stopped && !edited);
            assert_eq!(core.world.deleted.get(), usize::from(deleted));
            // What was only unreadable for a moment is taken back at the next try. What was seen to be theirs never is.
            core.at(311.);
            assert_eq!(core.world.deleted.get(), usize::from(!edited));
            assert_eq!(core.state() == "handed_over", edited);
        }
    }
}

#[test]
fn an_item_that_came_back_and_cannot_be_compared_waits_for_a_person() {
    for (reason, deleted) in [
        ("expired", 0),
        ("projection_stale", 0),
        ("paused", 1),
        ("cancel", 1),
    ] {
        let mut core = withdrawn(reason, reason, false);
        core.world
            .rows
            .borrow_mut()
            .get_mut(KEY)
            .unwrap()
            .insert(sent().0.into(), sent().1);
        again(&core, vec![Some(vec![None])]);
        core.at(110.);
        assert_eq!(core.world.deleted.get(), deleted, "{reason}");
        assert_eq!(core.state(), "submission_unknown");
        core.world.enabled.set(false);
        core.at(121.);
        assert_eq!(core.world.deleted.get(), 1, "{reason}");
        assert_eq!(core.world.released.get(), 0);
    }
}

#[test]
fn of_two_items_only_the_unchanged_one_is_deleted() {
    for pause in [false, true] {
        let mut core = Core::new(Guarded::null());
        core.queued(&[sent()]);
        core.world
            .queue
            .borrow_mut()
            .push((SECOND.into(), THREAD.into(), MARKER.into()));
        core.world.enabled.set(!pause);
        let first = Some(vec![Some(THEIRS), Some(OURS)]);
        core.world
            .digests
            .replace(vec![first, Some(vec![None, Some(OURS)])]);
        core.at(1.);
        let left: Vec<String> = core
            .world
            .queue
            .borrow()
            .iter()
            .map(|item| item.0.clone())
            .collect();
        assert_eq!(left, [QUEUE_ID]);
        assert_eq!(core.world.deleted.get(), 1);
        assert_eq!(core.state(), "handed_over");
    }
}

#[test]
fn our_own_digest_that_cannot_be_read_is_no_permission_either() {
    for (gates, compared) in [
        (Value::Null, true),
        ("{}".into(), true),
        ("{".into(), false),
        (r#"{"words_hash":7}"#.into(), false),
    ] {
        for stopped in [false, true] {
            let mut core = Core::new(Guarded::null());
            core.queued(&[("gate_eval", gates.clone())]);
            core.world.digests.replace(vec![Some(vec![Some(OURS)])]);
            core.world.enabled.set(!stopped);
            core.at(300.);
            // One that never had a digest is ours by its marker and its place in the queue, as ever.
            let deleted = usize::from(compared || stopped);
            assert_eq!(core.world.deleted.get(), deleted, "{gates:?}");
        }
    }
}
