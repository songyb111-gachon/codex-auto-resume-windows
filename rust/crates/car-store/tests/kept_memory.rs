//! What a read of the kept recoveries takes at its most: a state is opened and validated a record at a time, and a list
//! of records that names its columns holds those alone. A watcher opens its state several times a tick, so what that
//! takes is what the heap ends up keeping: with every record in memory at once it climbed with a person's history
//! (seat memclimb, 2026-12-24: 200-300 KB a simulated day of sixteen recoveries).

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Str, Value};
use car_store::Store;
use car_store::records::Register;
use car_store::session::Links;

static HELD: AtomicI64 = AtomicI64::new(0);
static MOST: AtomicI64 = AtomicI64::new(0);

struct Counting;

fn taken(size: usize) {
    let held = HELD.fetch_add(size as i64, Ordering::SeqCst) + size as i64;
    MOST.fetch_max(held, Ordering::SeqCst);
}

// SAFETY: every call is System's; the counts beside it touch no block.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        taken(layout.size());
        // SAFETY: the caller's layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size() as i64, Ordering::SeqCst);
        // SAFETY: the caller's block and layout.
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The most `act` held at once over what was held before it, in Rust's blocks.
fn most<T>(act: impl FnOnce() -> T) -> (T, i64) {
    let before = HELD.load(Ordering::SeqCst);
    MOST.store(before, Ordering::SeqCst);
    let done = act();
    (done, MOST.load(Ordering::SeqCst) - before)
}

struct NoLinks;
impl Links for NoLinks {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A state that keeps `count` records.
fn keeping(count: i64) -> Scratch {
    let home = Scratch(
        std::env::temp_dir().join(format!("car-v0629-memclimb-{count}-{}", std::process::id())),
    );
    std::fs::create_dir(&home.0).unwrap();
    let store = Store::open(&home.0, Arc::new(NoLinks)).unwrap();
    store.set_enabled(true, 100.0).unwrap();
    for number in 0..count {
        let mut row = Map::new();
        for (name, value) in [
            (
                "thread_id",
                Value::from(format!("0a1b2c3d-0001-7000-8000-{number:012}")),
            ),
            (
                "turn_id",
                Value::from(format!("0a1b2c3d-0002-7000-8000-{number:012}")),
            ),
            ("completed_at", Value::Float(110.0)),
            ("started_at", Value::Float(105.0)),
            ("ordinal", Value::from(number)),
            ("interruption_id", Value::from(format!("{number:064x}"))),
            ("reset_at", Value::Null),
            ("limit_type", Value::lit("x")),
            ("uncertain", Value::Bool(false)),
            ("category", Value::lit("server_5xx")),
        ] {
            row.insert(Str::lit(name), value);
        }
        let how = Register::new(RecordState::WaitingReset);
        assert!(store.register(&row, 120.0 + number as f64, &how).unwrap());
    }
    home
}

/// One test, as the counts are the whole process's.
#[test]
fn a_longer_history_takes_no_more_memory_to_open() {
    let (few, many) = (keeping(20), keeping(320));
    let open = |home: &Scratch| most(|| Store::open(&home.0, Arc::new(NoLinks)).unwrap());

    let ((_, small), (store, large)) = (open(&few), open(&many));
    println!("opened at the most: {small} bytes with 20 records, {large} with 320");
    assert!(
        large < small + 32 * 1024,
        "opening a state of 320 records held {large} bytes at once, {small} with 20"
    );

    // The columns asked for, of the same records in the same order as the whole ones.
    let names = ["interruption_id", "state", "home_key"];
    let (whole, all) = most(|| store.history(false, 200).unwrap());
    let (part, some) = most(|| store.history_of(false, 200, &names).unwrap());
    println!("200 records listed at the most: {all} bytes whole, {some} of three columns");
    assert_eq!(whole.len(), 200);
    let cut = |rows: &[Map]| -> Vec<Map> {
        rows.iter()
            .map(|row| {
                names
                    .iter()
                    .map(|name| (Str::lit(name), row[*name].clone()))
                    .collect()
            })
            .collect()
    };
    assert_eq!(cut(&whole), part);
    assert_eq!(
        cut(&store.pending().unwrap()),
        store.pending_of(&names).unwrap()
    );
    assert!(
        some * 4 < all,
        "{some} bytes for three columns, {all} whole"
    );
}
