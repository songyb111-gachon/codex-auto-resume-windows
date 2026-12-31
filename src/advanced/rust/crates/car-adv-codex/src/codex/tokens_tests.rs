//! What one pass leaves to the next is read then, once.

use std::path::PathBuf;

use super::*;

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

fn first() -> String {
    format!(
        "{{\"timestamp\":\"2026-11-20T00:00:00Z\",\"type\":\"session_meta\",\"payload\":{{\"id\":\"{THREAD}\",\"cwd\":\"C:\\\\Work\"}}}}\n"
    )
}

/// One answer's `tokens`, `total` in all by then.
fn count(tokens: i64, total: i64) -> String {
    let four = |n: i64| {
        format!(
            r#"{{"input_tokens":{n},"cached_input_tokens":0,"output_tokens":0,"reasoning_output_tokens":0}}"#
        )
    };
    format!(
        "{{\"timestamp\":\"2026-11-20T01:00:00Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"last_token_usage\":{},\"total_token_usage\":{}}}}}}}\n",
        four(tokens),
        four(total)
    )
}

/// A rollout in a folder of its own, and what the passes kept of it.
struct File {
    path: PathBuf,
    known: Option<Map>,
    input: i64,
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
    }
}

impl File {
    fn new(name: &str, text: &str) -> File {
        let folder = std::env::temp_dir().join(format!("car-tokens-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("rollout.jsonl");
        std::fs::write(&path, text).unwrap();
        File {
            path,
            known: None,
            input: 0,
        }
    }

    fn rollout(&self) -> Rollout {
        Rollout {
            home: String::new(),
            path: self.path.to_string_lossy().into_owned(),
            key: "k".into(),
            size: std::fs::metadata(&self.path).unwrap().len() as i64,
            changed_ns: 1,
        }
    }

    /// One pass with `budget` bytes left, kept as the state keeps it; how far it came.
    fn pass(&mut self, budget: i64) -> (i64, &'static str) {
        let found = read(
            &self.rollout(),
            self.known.as_ref(),
            budget,
            &car_platform::localclock::Crt,
        )
        .unwrap();
        self.input += found
            .days
            .iter()
            .map(|(_, numbers)| numbers[0])
            .sum::<i64>();
        let row = format!(
            r#"{{"thread_id":"{THREAD}","size":{},"offset":{},"mtime_ns":1}}"#,
            found.size, found.offset
        );
        self.known = car_machine::compat::loads(&row).unwrap().into_object().ok();
        (found.offset, found.outcome)
    }
}

#[test]
fn an_event_at_the_end_of_a_pass_is_left_to_the_next_one() {
    let meta = first().len() as i64;
    let mut file = File::new("spent", &(first() + &count(7, 7)));
    assert_eq!(file.pass(meta), (meta, CAPPED));
    assert_eq!(file.pass(16), (meta, CAPPED), "sixteen bytes were left");
    assert_eq!(file.input, 0);
    file.pass(PASS_BYTES);
    assert_eq!(file.input, 7);
    file.pass(PASS_BYTES);
    assert_eq!(file.input, 7);
}

#[test]
fn a_line_longer_than_a_whole_read_is_passed_over() {
    let long = "x".repeat(FILE_BYTES as usize + 9) + "\n";
    let mut file = File::new("long", &(first() + &long + &count(7, 7)));
    let size = file.rollout().size;
    let passes = (0..9)
        .take_while(|_| file.pass(PASS_BYTES).0 < size)
        .count();
    assert!(passes < 5, "{passes}");
    assert_eq!(file.input, 7);
}

#[test]
fn a_file_that_got_shorter_is_read_on_from_its_new_end() {
    let kept = first() + &count(7, 7);
    let mut file = File::new("shorter", &(kept.clone() + &count(5, 12)));
    file.pass(PASS_BYTES);
    assert_eq!(file.input, 12);
    std::fs::write(&file.path, &kept).unwrap();
    assert_eq!(file.pass(PASS_BYTES).0, kept.len() as i64);
    assert_eq!(file.input, 12, "what stayed was counted before");
    std::fs::write(&file.path, kept + &count(3, 10)).unwrap();
    file.pass(PASS_BYTES);
    assert_eq!(file.input, 15);
}

#[test]
fn a_file_of_another_conversation_is_read_from_its_start() {
    let mut file = File::new("another", &(first() + &count(7, 7)));
    let row = format!(
        r#"{{"thread_id":"{}","size":9,"offset":9,"mtime_ns":1}}"#,
        THREAD.replace("0001-7", "0002-7")
    );
    file.known = car_machine::compat::loads(&row).unwrap().into_object().ok();
    file.pass(PASS_BYTES);
    assert_eq!(file.input, 7);
}
