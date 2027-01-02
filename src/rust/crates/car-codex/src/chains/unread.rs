//! A memory whose file could not be read is not a file that is not there.

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

use super::ChainMemory;
use crate::system::PolicyOs;

const HOME: &str = "C:\\ExampleUser\\codex";
const X: &str = "0a1b2c3d-0001-7000-8000-000000000001";
const Y: &str = "0a1b2c3d-0001-7000-8000-000000000002";
const B: &str = "0a1b2c3d-0001-7000-8000-00000000000b";
const C: &str = "0a1b2c3d-0001-7000-8000-00000000000c";
const D: &str = "0a1b2c3d-0001-7000-8000-00000000000d";

fn scratch(tag: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("car-chains-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn ids(of: &[&str]) -> Vec<String> {
    of.iter().map(|each| (*each).to_owned()).collect()
}

/// Another program has the file open and shares nothing.
fn held(file: &PathBuf) -> File {
    File::options().read(true).share_mode(0).open(file).unwrap()
}

/// Past the first wait before the file is asked again.
fn later() {
    std::thread::sleep(Duration::from_millis(1100));
}

#[test]
fn a_file_that_could_not_be_read_is_not_written_over() {
    let folder = scratch("held");
    let file = folder.join("split-chains.json");
    ChainMemory::new(Some(&file), true)
        .arrange(&PolicyOs, HOME, X, &ids(&[B, C]))
        .unwrap();
    let before = std::fs::read(&file).unwrap();

    let lock = held(&file);
    let mut memory = ChainMemory::new(Some(&file), true);
    // The same conversation, its later part seen first, and one the file does not have.
    memory.arrange(&PolicyOs, HOME, X, &ids(&[C, D])).unwrap();
    memory.arrange(&PolicyOs, HOME, Y, &ids(&[B])).unwrap();
    assert_eq!(memory.get(&PolicyOs, HOME, Y).unwrap(), ids(&[B]));
    drop(lock);
    memory.arrange(&PolicyOs, HOME, Y, &ids(&[B, C])).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), before);

    later();
    assert_eq!(memory.get(&PolicyOs, HOME, X).unwrap(), ids(&[B, C, D]));
    let mut again = ChainMemory::new(Some(&file), false);
    assert_eq!(again.get(&PolicyOs, HOME, X).unwrap(), ids(&[B, C, D]));
    assert_eq!(again.get(&PolicyOs, HOME, Y).unwrap(), ids(&[B, C]));
    // A slot already given stays: a turn in the store has its place from it.
    let parts = again.parts(&PolicyOs, HOME, X).unwrap();
    assert_eq!(parts.slots, ids(&[B, C, D]));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_reader_keeps_what_it_has_until_the_file_can_be_read() {
    let folder = scratch("reader");
    let file = folder.join("split-chains.json");
    let mut writer = ChainMemory::new(Some(&file), true);
    writer.arrange(&PolicyOs, HOME, X, &ids(&[B])).unwrap();
    let mut reader = ChainMemory::new(Some(&file), false);
    assert_eq!(reader.get(&PolicyOs, HOME, X).unwrap(), ids(&[B]));

    std::thread::sleep(Duration::from_millis(20));
    writer.arrange(&PolicyOs, HOME, X, &ids(&[B, C])).unwrap();
    let lock = held(&file);
    assert_eq!(reader.get(&PolicyOs, HOME, X).unwrap(), ids(&[B]));
    drop(lock);
    later();
    assert_eq!(reader.get(&PolicyOs, HOME, X).unwrap(), ids(&[B, C]));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn no_file_and_a_damaged_one_hold_nothing_back() {
    let folder = scratch("damaged");
    let file = folder.join("split-chains.json");
    for damaged in [None, Some("{not json"), Some("{\"format\":1,\"homes\":7}")] {
        if let Some(text) = damaged {
            std::fs::write(&file, text).unwrap();
        }
        let mut memory = ChainMemory::new(Some(&file), true);
        // A form that has no homes is told of once.
        let _ = memory.get(&PolicyOs, HOME, X);
        memory.arrange(&PolicyOs, HOME, X, &ids(&[B])).unwrap();
        let mut again = ChainMemory::new(Some(&file), false);
        assert_eq!(again.get(&PolicyOs, HOME, X).unwrap(), ids(&[B]));
    }
    std::fs::remove_dir_all(folder).unwrap();
}
