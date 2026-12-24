//! What the busiest moment of a stretch of the days holds, by the place that took it (CAR_REPEAT_PEAK=1). The rested
//! readings say what stays committed; this says what was asked for: every block of Rust's and of SQLite's with the hash
//! of its stack, and a copy of what each place holds whenever more is held than ever before in the stretch.
//! A diagnostic, off in every check: it takes memory of its own, so no committed page is judged with it on.
#![allow(dead_code)]

use std::backtrace::Backtrace;
use std::collections::{BTreeMap, HashMap};
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use rusqlite::ffi;

use crate::meter::{WATCHED, Watch, unseen};

/// Whether blocks are written down now: a stretch at a time, as each one costs a walk of the stack.
static ON: AtomicBool = AtomicBool::new(false);
/// Of blocks under SMALL bytes one in SAMPLED is written down, and counts for as many.
const SMALL: usize = 1024;
const SAMPLED: usize = 16;
static MADE: AtomicUsize = AtomicUsize::new(0);
static HELD: Mutex<Option<Held>> = Mutex::new(None);
static SQLITE: OnceLock<Methods> = OnceLock::new();
/// A new copy is made once this much more is held.
const STEP: i64 = 8 * 1024;
const DEEP: usize = 48;

unsafe extern "system" {
    fn RtlCaptureStackBackTrace(
        skip: u32,
        count: u32,
        frames: *mut *mut c_void,
        hash: *mut u32,
    ) -> u16;
}

struct Methods(ffi::sqlite3_mem_methods);
// SAFETY: SQLite's own functions, called from any thread by SQLite itself; its one pointer is never read here.
unsafe impl Send for Methods {}
// SAFETY: as above, and nothing is ever written to it.
unsafe impl Sync for Methods {}

struct Site {
    stack: Backtrace,
    sqlite: bool,
    bytes: i64,
    blocks: i64,
    /// Asked for in this stretch, given back or not.
    asked: i64,
    times: i64,
    largest: usize,
}

#[derive(Default)]
struct Held {
    blocks: HashMap<usize, (u32, usize)>,
    places: HashMap<u64, u32>,
    sites: Vec<Site>,
    now: i64,
    peak: i64,
    at_peak: Vec<(i64, i64)>,
}

/// Who is told of SQLite's blocks.
static TOLD: OnceLock<Watch> = OnceLock::new();

/// From here on every block is written down.
pub fn start() {
    sqlite_told(|at, size| made(at, size, true), gone);
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held::default());
    assert!(
        WATCHED
            .set((|at, size| made(at, size, false), gone))
            .is_ok()
    );
}

/// `made` and `gone` are told of each block of SQLite's from here on. Before the first connection of the process:
/// SQLite takes no other memory methods later.
pub fn sqlite_told(made: fn(usize, usize), gone: fn(usize)) {
    assert!(TOLD.set((made, gone)).is_ok(), "one diagnostic at a time");
    let mut own = std::mem::MaybeUninit::<ffi::sqlite3_mem_methods>::uninit();
    // SAFETY: SQLite fills the structure in, and takes ours before it has been initialized; both live for ever.
    unsafe {
        assert_eq!(ffi::sqlite3_shutdown(), ffi::SQLITE_OK);
        assert_eq!(
            ffi::sqlite3_config(ffi::SQLITE_CONFIG_GETMALLOC, own.as_mut_ptr()),
            ffi::SQLITE_OK
        );
        let own = own.assume_init();
        assert!(SQLITE.set(Methods(own)).is_ok(), "started once");
        let ours = ffi::sqlite3_mem_methods {
            xMalloc: Some(taken),
            xFree: Some(given),
            xRealloc: Some(changed),
            ..own
        };
        assert_eq!(
            ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &ours),
            ffi::SQLITE_OK
        );
    }
}

fn told_of() -> Watch {
    *TOLD.get().expect("told before SQLite began")
}

fn sqlite() -> &'static ffi::sqlite3_mem_methods {
    &SQLITE.get().expect("SQLite's own").0
}

unsafe extern "C" fn taken(size: c_int) -> *mut c_void {
    // SAFETY: SQLite's own function and argument.
    unsafe {
        let at = sqlite().xMalloc.expect("malloc")(size);
        if !at.is_null() {
            unseen(|| told_of().0(at as usize, size as usize));
        }
        at
    }
}

unsafe extern "C" fn given(at: *mut c_void) {
    unseen(|| told_of().1(at as usize));
    // SAFETY: SQLite's own function and block.
    unsafe { sqlite().xFree.expect("free")(at) }
}

unsafe extern "C" fn changed(at: *mut c_void, size: c_int) -> *mut c_void {
    unseen(|| told_of().1(at as usize));
    // SAFETY: SQLite's own function, block and size; a block that could not be moved is forgotten here, which only a
    // process out of memory meets.
    unsafe {
        let moved = sqlite().xRealloc.expect("realloc")(at, size);
        if !moved.is_null() {
            unseen(|| told_of().0(moved as usize, size as usize));
        }
        moved
    }
}

pub fn turn(on: bool) {
    ON.store(on, Ordering::SeqCst);
}

/// Called inside the recorder: what this allocates is not itself written down.
fn made(at: usize, size: usize, sqlite: bool) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let weight = if size >= SMALL { 1 } else { SAMPLED };
    if weight > 1 && !MADE.fetch_add(1, Ordering::Relaxed).is_multiple_of(SAMPLED) {
        return;
    }
    let mut frames = [std::ptr::null_mut(); DEEP];
    // SAFETY: the array is as long as told.
    let count = unsafe {
        RtlCaptureStackBackTrace(1, DEEP as u32, frames.as_mut_ptr(), std::ptr::null_mut())
    };
    let key = frames[..usize::from(count)]
        .iter()
        .fold(0xCBF2_9CE4_8422_2325_u64, |all, frame| {
            (all ^ *frame as u64)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .rotate_left(29)
        });
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(held) = held.as_mut() else { return };
    let site = *held.places.entry(key).or_insert_with(|| {
        held.sites.push(Site {
            stack: Backtrace::force_capture(),
            sqlite,
            bytes: 0,
            blocks: 0,
            asked: 0,
            times: 0,
            largest: 0,
        });
        held.sites.len() as u32 - 1
    });
    held.blocks.insert(at, (site, size));
    let site = &mut held.sites[site as usize];
    let bytes = (size * weight) as i64;
    site.bytes += bytes;
    site.blocks += weight as i64;
    site.asked += bytes;
    site.times += weight as i64;
    site.largest = site.largest.max(size);
    held.now += bytes;
    if held.now >= held.peak + STEP {
        held.peak = held.now;
        held.at_peak.clear();
        held.at_peak
            .extend(held.sites.iter().map(|site| (site.bytes, site.blocks)));
    }
}

fn gone(at: usize) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(held) = held.as_mut() else { return };
    if let Some((site, size)) = held.blocks.remove(&at) {
        let weight = if size >= SMALL { 1 } else { SAMPLED };
        held.sites[site as usize].bytes -= (size * weight) as i64;
        held.sites[site as usize].blocks -= weight as i64;
        held.now -= (size * weight) as i64;
    }
}

/// The frames of ours, innermost first, without what every value passes through.
fn frames(stack: &Backtrace) -> Vec<String> {
    let text = stack.to_string();
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((number, name)) = line.trim_start().split_once(": ") else {
            continue;
        };
        if number.parse::<u32>().is_err()
            || name.contains("meter::")
            || name.contains("peak::")
            || name.contains("__rust_")
        {
            continue;
        }
        let ours = ["car_", "repeat_"]
            .iter()
            .any(|word| name.trim_start_matches(['<', '&']).starts_with(word));
        if ours && found.last().is_none_or(|last| last != name) {
            found.push(name.to_owned());
        }
    }
    found
}

/// The stretch's peak, told: the places with the most of it, then the places that asked for the most in all, then the
/// largest single blocks. The next stretch begins.
pub fn told(what: &str, most: usize) {
    unseen(|| tell(what, most));
}

fn tell(what: &str, most: usize) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(held) = held.as_mut() else { return };
    println!(
        "    PEAK {what}: {} held at the most, {} now, {} places",
        held.peak,
        held.now,
        held.sites.len()
    );
    if most > 0 {
        let mut by: BTreeMap<String, [i64; 5]> = BTreeMap::new();
        for (at, site) in held.sites.iter().enumerate() {
            let (bytes, blocks) = held.at_peak.get(at).copied().unwrap_or_default();
            if bytes == 0 && site.asked == 0 {
                continue;
            }
            let place = frames(&site.stack);
            let name = format!(
                "{}{}",
                if site.sqlite { "[sqlite] " } else { "" },
                place
                    .iter()
                    .filter(|name| !name.contains("car_machine::"))
                    .take(9)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" < ")
            );
            let sum = by.entry(name).or_default();
            sum[0] += bytes;
            sum[1] += blocks;
            sum[2] += site.asked;
            sum[3] += site.times;
            sum[4] = sum[4].max(site.largest as i64);
        }
        for (title, key) in [("at the peak", 0), ("asked for", 2), ("largest", 4)] {
            let mut all: Vec<_> = by.iter().collect();
            all.sort_by_key(|(_, sum)| std::cmp::Reverse(sum[key]));
            for (name, sum) in all.into_iter().take(most) {
                println!(
                    "      {title}: {} bytes in {} blocks; asked {} in {}; largest {}: {name}",
                    sum[0], sum[1], sum[2], sum[3], sum[4]
                );
            }
        }
    }
    for site in &mut held.sites {
        (site.asked, site.times, site.largest) = (0, 0, 0);
    }
    held.peak = held.now;
    held.at_peak.clear();
}
