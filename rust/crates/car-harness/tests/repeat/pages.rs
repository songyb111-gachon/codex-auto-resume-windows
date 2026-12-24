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
        let late: Vec<_> = sizes.iter().filter(|((day, _), _)| *day > 0).collect();
        println!("      made after day 1, by size: {late:?}");
    });
    drop(held);
}
