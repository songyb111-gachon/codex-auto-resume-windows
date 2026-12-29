//! Heap requests on the calling thread. Run the ignored test alone in release mode.
use car_codex::{payload, rollout};
use car_machine::json::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fs::File;
use std::io::Write;
use std::time::Instant;

#[derive(Clone, Copy, Default, Debug)]
struct Counts {
    calls: usize,
    bytes: usize,
    live: isize,
    peak: isize,
}

thread_local! {
    static COUNTS: Cell<Option<Counts>> = const { Cell::new(None) };
}

fn record(old: usize, new: usize) {
    COUNTS.with(|slot| {
        if let Some(mut c) = slot.get() {
            c.calls += usize::from(new != 0);
            c.bytes += new;
            c.live += new as isize - old as isize;
            c.peak = c.peak.max(c.live);
            slot.set(Some(c));
        }
    });
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;
struct Counting;

// SAFETY: forward unchanged requests to the system allocator. The counters use
// constant-initialized thread-local storage without allocation or destructors.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(0, layout.size());
        // SAFETY: caller's layout.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(0, layout.size());
        // SAFETY: caller's layout.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(layout.size(), size);
        // SAFETY: caller's block, layout and size.
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record(layout.size(), 0);
        // SAFETY: caller's block and layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn measure<T>(read: impl FnOnce() -> T, expected: T) -> (Counts, u128)
where
    T: std::fmt::Debug + PartialEq,
{
    let now = Instant::now();
    COUNTS.set(Some(Counts::default()));
    let answer = read();
    let counts = COUNTS.take().unwrap();
    let us = now.elapsed().as_micros();
    assert_eq!(answer, expected);
    (counts, us)
}

struct Fixture(String);
impl Fixture {
    fn new(size: usize, line: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!(
            "car-scan-cost-{}",
            car_platform::random::token_hex(8).unwrap()
        ));
        let mut file = File::create_new(&path).unwrap();
        let fixture = Self(path.to_str().unwrap().to_owned());
        let block = line.repeat(65536 / line.len());
        for _ in 0..size / block.len() {
            file.write_all(&block).unwrap();
        }
        file.write_all(&block[..size % block.len()]).unwrap();
        fixture
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

#[test]
fn reset_has_no_table_of_line_slices() {
    let size = 64 * 1024;
    let file = Fixture::new(size, b"\n");
    let end = Value::from(size as i64);
    let (counts, _) = measure(
        || rollout::reset_scan(&file.0, &end, "t", &Value::Null).unwrap(),
        payload::unknown_reset(),
    );
    assert!(counts.peak < (size * 4) as isize, "{counts:?}");
}

#[test]
fn storage_does_not_grow_with_the_number_of_short_lines() {
    let file = Fixture::new(65536, b"{}\n");
    let path = &file.0;
    let (rescan, _) = measure(
        || rollout::superseded_in(path, "t", None),
        rollout::NO_ANCHOR,
    );
    let (end, _) = measure(|| rollout::turn_end(path, "t"), None);
    let (trigger, _) = measure(|| rollout::turn_trigger(path, None).unwrap(), None);
    assert!(
        [rescan, end, trigger].iter().all(|c| c.calls < 100),
        "{rescan:?} {end:?} {trigger:?}"
    );
}

#[test]
#[ignore = "three passes over synthetic conversation files"]
fn rollout_scan_cost() {
    const MIB: usize = 1024 * 1024;
    let mut line = [b' '; 256];
    let event = br#"{"type":"response_item","payload":{"type":"message"}}"#;
    line[..event.len()].copy_from_slice(event);
    line[255] = b'\n';
    for size in [10240, 5 * MIB, 8 * MIB, 32 * MIB, 200 * MIB] {
        let file = Fixture::new(size, &line);
        let path = &file.0;
        let offset = Value::from(size as i64);
        for pass in 1..=3 {
            let report = |name: &str, (c, us): (Counts, u128)| {
                println!(
                    "{size} {pass} {name} {} {} {} {us}",
                    c.calls, c.bytes, c.peak
                );
            };
            report(
                "reset",
                measure(
                    || rollout::reset_scan(path, &offset, "t", &Value::Null).unwrap(),
                    payload::unknown_reset(),
                ),
            );
            report(
                "rescan",
                measure(
                    || rollout::superseded_in(path, "t", None),
                    if size as u64 > rollout::RESCAN_BYTES {
                        rollout::TOO_LARGE
                    } else {
                        rollout::NO_ANCHOR
                    },
                ),
            );
            report("end", measure(|| rollout::turn_end(path, "t"), None));
            rollout::forget();
            report(
                "trigger",
                measure(|| rollout::turn_trigger(path, None).unwrap(), None),
            );
        }
    }
}
