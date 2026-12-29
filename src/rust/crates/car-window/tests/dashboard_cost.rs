//! Count a stationary Dashboard through the live bridge and the page receiver.
#[path = "../../car-harness/src/bench/alloc.rs"]
mod alloc;
use car_window::{
    bridge::{Answer, Call, Client, Error, Lines, Transport},
    data::{Data, Read},
};
use std::{
    sync::{Arc, atomic::AtomicBool, mpsc},
    time::Duration,
};
#[global_allocator]
static COUNTING: alloc::Counting = alloc::Counting;

struct Pipe {
    lines: Option<Lines>,
    answers: std::vec::IntoIter<String>,
}
impl Transport for Pipe {
    fn open(&mut self, lines: Lines) -> Result<(), Error> {
        self.lines = Some(lines);
        Ok(())
    }
    fn write(&mut self, _: String) -> Result<(), Error> {
        assert!(
            self.lines
                .as_ref()
                .unwrap()
                .post(Ok(self.answers.next().unwrap()))
        );
        Ok(())
    }
    fn close(&mut self, _: bool) {}
    fn once(
        &mut self,
        _: Call,
        _: Duration,
        _: Arc<AtomicBool>,
        _: Box<dyn FnOnce(Answer) + Send>,
    ) {
        panic!()
    }
}

#[test]
fn ten_minutes_of_ticks_keep_the_original_rows() {
    let mut failures = 0;
    for kib in [1, 64, 256] {
        let n = kib * 14;
        let rows =
            vec![r#"{"code":"scheduled","name":"a fairly long string for a row"}"#; n].join(",");
        let answers = (1..=121)
            .map(|id| {
                let tick = id + 100;
                let mut line = format!(
                    r#"{{"id":{id},"reply":{{"ok":true,"status":{{"tick":{tick}}},"pending":[{rows}],"history":[],"week":{{}}}}}}"#
                );
                // Pad before status so the tail stays identical as the id grows.
                let pad = " ".repeat(kib * 1024 - line.len());
                line.insert_str(line.find("{\"tick").unwrap(), &pad);
                assert_eq!(line.len(), kib * 1024);
                line
            })
            .collect::<Vec<_>>()
            .into_iter();
        let client = Client::start(Pipe {
            lines: None,
            answers,
        })
        .unwrap();
        let mut d = Data::new();
        d.drain();
        d.show("overview", 0);
        let mut last = 0;
        let mut copies = 0;
        let mut calls = 0;
        for sec in 0..=600 {
            if sec != 0 {
                d.tick(sec * 1000, 0, false);
            }
            let batch = d.drain();
            assert_eq!(batch.len(), usize::from(sec % 5 == 0));
            for (read, call) in batch {
                assert_eq!(read, Read::Dashboard);
                let (tx, rx) = mpsc::channel();
                d.request(&client, read, call, move |a| tx.send(a).unwrap())
                    .unwrap();
                d.receive(
                    read,
                    rx.recv_timeout(Duration::from_secs(10)).unwrap(),
                    sec * 1000,
                );
                let car_surface::wire::Part::Got(rows) = &d.snapshot.as_ref().unwrap().pending
                else {
                    panic!()
                };
                assert_eq!(rows.len(), n);
                let addr = rows.as_ptr() as usize;
                if last != 0 && last != addr {
                    // Three containers and, per row, an object and two strings.
                    copies += 3 * n + 3;
                }
                last = addr;
                calls += 1;
                if sec == 0 {
                    alloc::start();
                }
            }
        }
        let counts = alloc::stop();
        eprintln!("{kib} KiB, {calls} calls, {copies} copied tail values, {counts:?}");
        assert!(counts.allocations < 4000, "{counts:?}");
        assert!(counts.bytes < 1_000_000, "{counts:?}");
        failures += copies;
    }
    assert_eq!(failures, 0);
}
