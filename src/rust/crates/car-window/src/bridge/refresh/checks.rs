use super::*;
use crate::data::{Data, Read};
use car_surface::wire::PendingRow;

fn line(tick: u32) -> String {
    let title = "z".repeat(1100);
    format!(
        r#"{{"id":7,"reply":{{"ok":true,"status":{{"tick":{tick},"settings":{{}}}},"pending":[{{"name":"{title}"}}],"history":[],"week":{{"count":3}},"recent":[{{"name":"old"}}]}}}}"#
    )
}

fn load(reader: &mut Reader, data: &mut Data, text: &str) {
    let update = reader.page(text, 7, data.tail.as_ref());
    data.receive(Read::Dashboard, update, 50);
}

fn whole(mut data: Data) -> (Option<Value>, Option<Vec<Value>>, Option<Value>) {
    (
        data.snapshot.take().map(|s| s.into_value()),
        data.recent
            .take()
            .map(|rows| rows.into_iter().map(PendingRow::into_value).collect()),
        data.status.take().map(|s| s.into_value()),
    )
}

fn compare(text: &str) {
    let mut reader = Reader::default();
    let mut data = Data::new();
    let mut reference = Data::new();
    for input in [&line(1), text] {
        load(&mut reader, &mut data, input);
        reference.complete(Read::Dashboard, envelope(input, 7), 50);
    }
    assert_eq!(whole(data), whole(reference));
}

#[test]
fn changed_status_keeps_a_same_second_edit() {
    let mut reader = Reader::default();
    let mut data = Data::new();
    load(&mut reader, &mut data, &line(1));
    data.ask(Read::Dashboard);
    data.message_saved("local", Some("edited".into()));
    load(&mut reader, &mut data, &line(2));
    assert_eq!(data.saved_messages["local"].0.as_deref(), Some("edited"));
    let mut reference = Data::new();
    reference.complete(Read::Dashboard, envelope(&line(2), 7), 50);
    assert_eq!(whole(data), whole(reference));
}

#[test]
fn changed_tail_replaces_rows() {
    compare(&line(2).replace("old", "new"));
}

#[test]
fn duplicate_keys_follow_the_whole_reader() {
    compare(&line(2).replace(r#""history":"#, r#""status":{"tick":9},"history":"#));
    compare(&line(2).replace(r#""history":"#, r#""ok":false,"history":"#));
}

#[test]
fn replacement_forgets_the_previous_connection() {
    let mut data = Data::new();
    load(&mut Reader::default(), &mut data, &line(1));
    let old = data.tail.clone().unwrap();
    load(&mut Reader::default(), &mut data, &line(2));
    assert!(!Arc::ptr_eq(&old, data.tail.as_ref().unwrap()));
}

#[test]
fn oversized_answers_use_the_whole_reader() {
    let mut data = Data::new();
    let long = line(1).replace("old", &"x".repeat(256 * 1024));
    load(&mut Reader::default(), &mut data, &long);
    assert!(data.tail.is_none());
    compare(&long);
}

#[test]
fn wrong_id_never_reuses_the_tail() {
    compare(&line(2).replace(r#""id":7"#, r#""id":8"#));
}

#[test]
fn invalid_status_and_nested_members_take_the_full_path() {
    for other in [
        line(2).replace(r#"{"tick":2,"settings":{}}"#, "null"),
        line(2).replace(r#""tick":2"#, r#""pending":[],"tick":2"#),
        line(2).replace("[]", "[1,]"),
        line(2).replace("[]", &format!("{}0{}", "[".repeat(63), "]".repeat(63))),
        line(2).replace(":", ": "),
    ] {
        compare(&other);
    }
}

#[test]
fn discarded_reply_cannot_supply_rows() {
    let mut reader = Reader::default();
    let mut data = Data::new();
    load(&mut reader, &mut data, &line(1));
    data.ask(Read::Dashboard);
    data.after_change();
    let changed = line(3).replace("old", "new");
    load(&mut reader, &mut data, &changed);
    assert!(data.loading(Read::Dashboard));
    load(&mut reader, &mut data, &changed);
    let mut reference = Data::new();
    reference.complete(Read::Dashboard, envelope(&changed, 7), 50);
    assert_eq!(whole(data), whole(reference));
}

#[test]
fn supplements_repeat_when_compatibility_finishes_first() {
    use Read::*;
    let mut data = Data::new();
    data.drain();
    data.show("diagnostics", 0);
    let requests = |reads: &[Read]| {
        reads
            .iter()
            .map(|r| (*r, Call::read(r.command())))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        data.drain(),
        requests(&[Plugin, Access, Host, Compatibility, Dashboard])
    );
    data.complete(Compatibility, Err(Error::Lost), 5);
    data.complete(Dashboard, Err(Error::Lost), 5);
    data.f5();
    // The first three are still under way: these say which question they are.
    let again = [
        Dashboard,
        PluginAt(4),
        AccessAt(5),
        HostAt(6),
        Compatibility,
    ];
    assert_eq!(data.drain(), requests(&again));
    data.building_on_screen();
    data.editors_ready();
    assert_eq!(data.drain(), requests(&[Status, Status]));
}

#[test]
fn ten_minutes_keep_the_clock_and_every_refresh() {
    let mut data = Data::new();
    data.drain();
    data.settings = Some(Map::new());
    let mut reads = 0;
    let mut calls = 0;
    for sec in 1..=600 {
        data.live_tick(
            sec * 1000,
            || {
                reads += 1;
                0
            },
            false,
        );
        let batch = data.drain();
        if sec % 5 == 0 {
            assert_eq!(batch, [(Read::Dashboard, Call::read("dashboard"))]);
            data.complete(Read::Dashboard, Err(Error::Lost), sec * 1000);
            calls += 1;
        } else {
            assert!(batch.is_empty());
        }
    }
    assert_eq!((calls, reads), (120, 300));
}

#[test]
fn ten_minutes_of_blocked_helpers_only_wake_at_deadlines() {
    let mut wakes = 0;
    for _ in 0..10 {
        let mut left = Duration::from_secs(60);
        while !left.is_zero() {
            let span = super::super::process::wait_span(left, true);
            assert!(!span.is_zero());
            left -= span;
            wakes += 1;
        }
    }
    assert_eq!(wakes, 10);
}

#[test]
fn missing_recreated_and_busy_settings_keep_the_observation_order() {
    let mut data = Data::new();
    data.drain();
    data.settings = Some(Map::new());
    let mut reads = 0;
    // A missing path has stamp zero. A failed observation must be retried.
    for (second, stamp, busy, expected) in [
        (2, 0, false, vec![]),
        (4, 10, false, vec![Read::Observe]),
        (6, 10, false, vec![Read::Observe]),
        (8, 10, false, vec![]),
        (10, 0, true, vec![]),
        (12, 0, false, vec![Read::Observe]),
        (14, 11, false, vec![Read::Observe]),
        (16, 11, false, vec![]),
    ] {
        data.live_tick((second - 1) * 1000, || panic!("odd tick"), false);
        if busy {
            data.busy.change(false, true);
        }
        data.live_tick(
            second * 1000,
            || {
                reads += 1;
                stamp
            },
            false,
        );
        if busy {
            data.busy.change(false, false);
        }
        let mut batch = data.drain();
        let mut expected = expected;
        if matches!(second, 6 | 10 | 16) {
            expected.insert(0, Read::Dashboard);
        }
        assert_eq!(
            batch,
            expected
                .into_iter()
                .map(|r| (r, Call::read(r.command())))
                .collect::<Vec<_>>()
        );
        for (read, _) in batch.drain(..) {
            let answer = if read == Read::Observe && second != 4 {
                envelope(r#"{"id":7,"reply":{"ok":true,"settings":{}}}"#, 7)
            } else {
                Err(Error::Lost)
            };
            data.complete(read, answer, second * 1000);
        }
    }
    assert_eq!(reads, 7);
}
