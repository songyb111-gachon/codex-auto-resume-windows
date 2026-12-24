//! Which pages the blocks still held stand on, at each rest of the days (CAR_REPEAT_PAGES=1): a heap cannot give back a
//! page while one block on it lives, so a few small blocks a day, made while a tick holds a lot, can keep many pages.
//! The table is outside every heap, so what it takes moves nothing it measures. A diagnostic, off in every check.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::meter::WATCHED;

const PLACES: usize = 1 << 20;

#[derive(Clone, Copy)]
struct Place {
    at: usize,
    size: u32,
    hour: u32,
}

struct Table(&'static mut [Place]);

static TABLE: Mutex<Option<Table>> = Mutex::new(None);
static HOUR: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" {
    fn VirtualAlloc(at: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
    fn GetProcessHeap() -> *mut u8;
    fn HeapCompact(heap: *mut u8, how: u32) -> usize;
    fn HeapSetInformation(heap: *mut u8, class: u32, what: *const u32, size: usize) -> i32;
    fn VirtualQuery(at: *const u8, region: *mut Region, size: usize) -> usize;
}

/// MEMORY_BASIC_INFORMATION.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Region {
    base: usize,
    allocation: usize,
    allowed: u32,
    partition: u16,
    size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

const COMMITTED: u32 = 0x1000;

fn region(at: usize) -> Region {
    let mut found = Region::default();
    // SAFETY: a question about this process's own addresses; the structure is ours, sized as told.
    unsafe { VirtualQuery(at as *const u8, &mut found, std::mem::size_of::<Region>()) };
    found
}

/// The committed pages of the heap segments that hold a block of ours, in runs of pages with none of our blocks on
/// them: (runs, pages) by how long the run is, to a power of two.
fn empty(pages: &BTreeMap<usize, u32>) -> (usize, BTreeMap<usize, [usize; 2]>) {
    let segments: std::collections::BTreeSet<usize> = pages
        .keys()
        .map(|page| region(page << 12).allocation)
        .collect();
    let (mut whole, mut runs) = (0, BTreeMap::<usize, [usize; 2]>::new());
    for segment in segments {
        let (mut at, mut run) = (segment, 0);
        let mut close = |run: &mut usize| {
            if *run > 0 {
                let sum = runs.entry(run.next_power_of_two()).or_default();
                *sum = [sum[0] + 1, sum[1] + *run];
                *run = 0;
            }
        };
        loop {
            let found = region(at);
            if found.allocation != segment || found.size == 0 {
                break;
            }
            for page in found.base >> 12..(found.base + found.size) >> 12 {
                if found.state != COMMITTED {
                    close(&mut run);
                    break;
                }
                whole += 1;
                if pages.contains_key(&page) {
                    close(&mut run);
                } else {
                    run += 1;
                }
            }
            at = found.base + found.size;
        }
        close(&mut run);
    }
    (whole, runs)
}

fn home(at: usize) -> usize {
    ((at >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) & (PLACES - 1)
}

impl Table {
    fn put(&mut self, new: Place) {
        let mut slot = home(new.at);
        while self.0[slot].at != 0 && self.0[slot].at != new.at {
            slot = (slot + 1) & (PLACES - 1);
        }
        self.0[slot] = new;
    }

    fn take(&mut self, at: usize) {
        let mut slot = home(at);
        while self.0[slot].at != at {
            if self.0[slot].at == 0 {
                return;
            }
            slot = (slot + 1) & (PLACES - 1);
        }
        // What stood behind it moves up, so that no search ends early.
        let mut next = slot;
        loop {
            self.0[slot].at = 0;
            loop {
                next = (next + 1) & (PLACES - 1);
                if self.0[next].at == 0 {
                    return;
                }
                let own = home(self.0[next].at);
                let stays = if slot <= next {
                    slot < own && own <= next
                } else {
                    slot < own || own <= next
                };
                if !stays {
                    break;
                }
            }
            self.0[slot] = self.0[next];
            slot = next;
        }
    }
}

fn table() -> std::sync::MutexGuard<'static, Option<Table>> {
    TABLE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start() {
    // SAFETY: fresh pages of the system's, zeroed and as long as told; an empty place is all zeros.
    let places = unsafe {
        let at = VirtualAlloc(
            std::ptr::null_mut(),
            PLACES * std::mem::size_of::<Place>(),
            0x3000,
            4,
        );
        assert!(!at.is_null());
        std::slice::from_raw_parts_mut(at.cast::<Place>(), PLACES)
    };
    *table() = Some(Table(places));
    super::peak::sqlite_told(made, gone);
    assert!(WATCHED.set((made, gone)).is_ok());
}

fn made(at: usize, size: usize) {
    if let Some(table) = table().as_mut() {
        table.put(Place {
            at,
            size: size as u32,
            hour: HOUR.load(Ordering::Relaxed),
        });
    }
}

fn gone(at: usize) {
    if let Some(table) = table().as_mut() {
        table.take(at);
    }
}

pub fn hour(hour: usize) {
    HOUR.store(hour as u32, Ordering::Relaxed);
}

/// What the heap itself would still give back when asked (CAR_REPEAT_PAGES=asked), which the product never does: what
/// stays after it is kept by blocks, the rest by the heap's own habits.
pub fn asked() {
    let before = car_platform::ownnumbers::heap().map_or(0, |heap| heap.1);
    // HEAP_OPTIMIZE_RESOURCES_INFORMATION: version 1, no flags; class 3 is HeapOptimizeResources.
    let how = [1_u32, 0];
    // SAFETY: this process's own heap, and a structure of two numbers as long as told.
    let (done, _) = unsafe {
        (
            HeapSetInformation(GetProcessHeap(), 3, how.as_ptr(), 8),
            HeapCompact(GetProcessHeap(), 0),
        )
    };
    let after = car_platform::ownnumbers::heap().map_or(0, |heap| heap.1);
    println!("      ASKED ({done}): {before} committed, {after} after");
}

/// What is held, by the day it was made: its blocks, bytes and pages, and the pages nothing older stands on.
pub fn told(committed: i64) {
    let held: Vec<Place> = crate::meter::unseen(|| {
        table()
            .as_ref()
            .map(|table| {
                table
                    .0
                    .iter()
                    .filter(|each| each.at != 0)
                    .copied()
                    .collect()
            })
            .unwrap_or_default()
    });
    crate::meter::unseen(|| {
        let mut pages: BTreeMap<usize, u32> = BTreeMap::new();
        let mut days: BTreeMap<u32, [usize; 3]> = BTreeMap::new();
        let mut sizes: BTreeMap<(u32, usize), [usize; 2]> = BTreeMap::new();
        for each in &held {
            let day = each.hour / 24;
            for page in each.at >> 12..=(each.at + each.size as usize - 1) >> 12 {
                let oldest = pages.entry(page).or_insert(day);
                *oldest = (*oldest).min(day);
            }
            let sum = days.entry(day).or_default();
            sum[0] += 1;
            sum[1] += each.size as usize;
            let kind = if each.size > 512 {
                (each.size as usize).next_power_of_two()
            } else {
                (each.size as usize).next_multiple_of(16)
            };
            let sum = sizes.entry((day.min(1), kind)).or_default();
            sum[0] += 1;
            sum[1] += each.size as usize;
        }
        for day in pages.values() {
            days.entry(*day).or_default()[2] += 1;
        }
        println!(
            "      PAGES: {committed} committed; {} blocks on {} pages ({} bytes); by day made (blocks, bytes, pages of nothing older): {days:?}",
            held.len(),
            pages.len(),
            pages.len() * 4096
        );
        let (whole, runs) = empty(&pages);
        println!(
            "      in those segments {whole} pages committed; runs of none of ours, by length (runs, pages): {runs:?}"
        );
        let mut thin: BTreeMap<usize, usize> = BTreeMap::new();
        let mut on: BTreeMap<usize, usize> = BTreeMap::new();
        for each in &held {
            *on.entry(each.at >> 12).or_default() += each.size.min(4096) as usize;
        }
        for bytes in on.values() {
            *thin.entry(bytes.min(&4096) / 512).or_default() += 1;
        }
        // What stands on a page that is nearly empty: the page is held for it.
        let mut alone: Vec<_> = held
            .iter()
            .filter(|each| on[&(each.at >> 12)] < 512)
            .collect();
        alone.sort_by_key(|each| (each.hour, each.size));
        let mut said = String::new();
        for each in alone {
            // SAFETY: a block still held, read no further than it is long.
            let bytes = unsafe {
                std::slice::from_raw_parts(each.at as *const u8, each.size.min(56) as usize)
            };
            let shown: String = bytes
                .iter()
                .map(|byte| match byte {
                    b' '..=b'~' => char::from(*byte),
                    _ => '.',
                })
                .collect();
            said.push_str(&format!(
                "\n        hour {} {}: {shown}",
                each.hour, each.size
            ));
        }
        if std::env::var_os("CAR_REPEAT_ALONE").is_some() {
            println!("      ALONE on nearly empty pages:{said}");
        }
        println!("      pages by eighths of them in use: {thin:?}");
        let late: Vec<_> = sizes.iter().filter(|((day, _), _)| *day > 0).collect();
        println!("      made after day 1, by size: {late:?}");
    });
    drop(held);
}
