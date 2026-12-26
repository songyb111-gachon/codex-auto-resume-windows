//! The repeat check's measure for a process that has windows, the Rust side of tests/repeatcheck/RepeatCheck.cs and
//! repeatcheck.py `judge`: an action done N, 2N and 4N times, what the process HOLDS read after each, and what rose from
//! 2N to 4N past what a reading moves by itself measured twice more. What goes on rising is kept, and is named: blocks
//! of Rust's by the call that made them, windows by their class, the rest by what it is.
//!
//! Shared by path; `crate::meter` is recorded.rs, whose allocator the test program has.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use car_platform::ui::elsewhere;
use car_platform::{ownnumbers, win};

use crate::meter::{self, Bounded};

/// What is read. `native` is every heap's bytes but Rust's: Windows' own for us - COM objects, fonts, strings. `committed`
/// is what the heaps took for their blocks, `outside` what this process alone is charged for that no heap has (pictures,
/// stacks, what a drawing library takes page by page), and `private` the two together, printed and not judged.
pub const NAMES: [&str; 10] = [
    "blocks",
    "bytes",
    "gdi",
    "user",
    "handles",
    "threads",
    "native",
    "committed",
    "outside",
    "private",
];
/// Where `native` stands in them.
pub const NATIVE: usize = 6;
pub type Reading = [i64; NAMES.len()];

fn read() -> Reading {
    let (blocks, bytes) = meter::held();
    // Never a silent 0: what cannot be read would be a number that never grows.
    let count = |found: Option<u64>| found.expect("Windows counts it") as i64;
    let (held, committed) = ownnumbers::heap().expect("a heap answers");
    let private = elsewhere::private_bytes().0 as i64;
    [
        blocks,
        bytes,
        count(ownnumbers::gdi_objects()),
        count(ownnumbers::user_objects()),
        count(win::handle_count().map(u64::from)),
        count(ownnumbers::threads()),
        held as i64 - bytes,
        committed as i64,
        private - committed as i64,
        private,
    ]
}

/// The process once it holds still: three readings alike in what is counted by ones, or the last of eight seconds. A
/// worker still ending, an icon's next frame and a thread of Windows' pool all move one of them.
fn settled() -> Reading {
    let began = Instant::now();
    let (mut last, mut alike) = (read(), 0);
    while alike < 3 && began.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(60));
        let next = read();
        alike = if next[..6] == last[..6] { alike + 1 } else { 0 };
        last = next;
    }
    last
}

/// What one measure may rise from 2N to 4N with nothing kept: `floor` in all and `each` for a repetition. Each action's
/// own are beside it, with the readings they are taken from.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub floor: i64,
    pub each: i64,
}
impl Room {
    fn most(self, times: usize) -> i64 {
        self.floor + self.each * 2 * times as i64
    }
}

const fn room(floor: i64) -> Room {
    Room { floor, each: 0 }
}
/// By [`NAMES`]. Rust's own are what the check writes down of itself; no action ever moved a GDI object. The others are
/// Windows' own coming and going over 12 to 60 repetitions with nothing kept.
pub const ROOMS: [Room; NAMES.len()] = [
    room(4),
    room(2048),
    room(0),
    room(2),
    room(5),
    room(3),
    room(48 << 10),
    room(8 << 20),
    room(2 << 20),
    room(i64::MAX),
];

pub struct Found {
    pub name: String,
    pub times: usize,
    pub seconds: f64,
    /// After N, 2N and 4N, and after 6N and 8N where something rose.
    pub readings: Vec<Reading>,
    pub kept: Vec<String>,
    /// What rose once and stood.
    pub once: Vec<String>,
    /// (blocks, bytes, the frames that made them).
    pub by: Vec<(usize, usize, String)>,
}
impl Found {
    pub fn told(&self) -> String {
        let mut text = format!(
            "{:<8} N={:<3} {:5.1} s ",
            self.name, self.times, self.seconds
        );
        for (at, name) in NAMES.iter().enumerate() {
            let of = |n: usize| self.readings[n][at];
            text += &format!(" {name} {}{:+}{:+}", of(0), of(1) - of(0), of(2) - of(1));
            for n in 3..self.readings.len() {
                text += &format!("{:+}", of(n) - of(n - 1));
            }
        }
        for line in &self.once {
            text += &format!("\n    measured again: {line}");
        }
        for line in &self.kept {
            text += &format!("\n    KEPT {line}");
        }
        for (count, bytes, frames) in &self.by {
            text += &format!("\n    {count} blocks, {bytes} bytes by {frames}");
        }
        text
    }
}

/// This process's windows by class, without the number each class of ours ends with.
fn classes() -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for each in elsewhere::windows() {
        let class = each.class.split('-').next().unwrap_or_default().to_owned();
        *found.entry(class).or_default() += 1;
    }
    found
}

/// repeatcheck.py `lasting`: a leak rises in both stretches after the one it was seen in, and by as much again; a table
/// that doubles at least once, by more. One late step does neither.
fn lasting(grew: i64, more: [i64; 2], most: i64) -> bool {
    more[0].min(more[1]) > most || more[0] + more[1] >= grew
}

/// `act(i)` is the i-th repetition; `rest` brings the surfaces to the state every reading is taken in.
pub fn check(
    name: &str,
    times: usize,
    rooms: &[Room; NAMES.len()],
    bounded: &Bounded,
    act: &mut dyn FnMut(usize),
    rest: &mut dyn FnMut(),
) -> Found {
    let began = Instant::now();
    let mut done = 0;
    let mut readings = Vec::with_capacity(5);
    let mut stretch = |upto: usize, readings: &mut Vec<Reading>| {
        while done < upto {
            act(done);
            done += 1;
        }
        rest();
        readings.push(settled());
    };
    stretch(times, &mut readings);
    let before = classes();
    stretch(2 * times, &mut readings);
    stretch(4 * times, &mut readings);
    // What the measure itself writes down is nobody's.
    let past: Vec<usize> = meter::unseen(|| {
        (0..NAMES.len())
            .filter(|&at| readings_rose(&readings, 1, at) > rooms[at].most(times))
            .collect()
    });
    let (mut kept, mut once) = (Vec::new(), Vec::new());
    if !past.is_empty() {
        stretch(6 * times, &mut readings);
        stretch(8 * times, &mut readings);
        for at in past {
            let grew = readings_rose(&readings, 1, at);
            let more = [2, 3].map(|from| readings_rose(&readings, from, at));
            let line = format!(
                "{} grew by {grew} over {} repetitions and then by {} and {} (room {})",
                NAMES[at],
                2 * times,
                more[0],
                more[1],
                rooms[at].most(times)
            );
            if lasting(grew, more, rooms[at].most(times)) {
                kept.push(line)
            } else {
                once.push(line)
            }
        }
    }
    let mut by = Vec::new();
    if !kept.is_empty() {
        for (class, count) in classes() {
            let was = before.get(&class).copied().unwrap_or_default();
            if count >= was + times {
                kept.push(format!("windows of class {class}: {was}, now {count}"));
            }
        }
    }
    if kept.iter().any(|line| line.starts_with('b')) {
        let mut at = done;
        // As many as make every variant twice, so that what only one of them keeps is still of several calls.
        (by, ..) = meter::name_keepers(times, bounded, &mut || {
            act(at);
            at += 1;
        });
        by.truncate(8);
    }
    Found {
        name: name.to_owned(),
        times,
        seconds: began.elapsed().as_secs_f64(),
        readings,
        kept,
        once,
        by,
    }
}
fn readings_rose(readings: &[Reading], from: usize, at: usize) -> i64 {
    readings[from + 1][at] - readings[from][at]
}
