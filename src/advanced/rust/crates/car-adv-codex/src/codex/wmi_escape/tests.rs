//! What the clean-up of a measurement ends: the heartbeat it saw, never another program under that number.

use super::*;

const HELPER: i64 = 10;
const BEAT: i64 = 20;

/// Windows with two processes; `reused`: the heartbeat goes while the probe waits, and its number is another program's.
#[derive(Default)]
struct Table {
    reused: bool,
    waited: bool,
    /// handle -> (pid, whether it is the other program), in the order opened.
    open: Vec<(i64, bool)>,
    ended: Vec<(i64, bool)>,
    closed: usize,
}

impl Table {
    fn of(&self, handle: Handle) -> Option<(i64, bool)> {
        self.open.get(usize::try_from(handle - 2).ok()?).copied()
    }

    /// Whether what `(pid, other)` names still runs.
    fn runs(&self, (pid, other): (i64, bool)) -> bool {
        let gone = self.waited && (pid == HELPER || (self.reused && !other));
        !gone && !self.ended.contains(&(pid, other))
    }
}

impl Chain for Table {
    fn windows(&self) -> bool {
        true
    }
    fn launcher(&mut self) -> Option<String> {
        Some("measure.exe".into())
    }
    fn make_workdir(&mut self, _: &str) -> Result<String, Raised> {
        Ok(r"C:\scratch".into())
    }
    fn write_text(&mut self, _: &str, _: &str) -> Result<(), Raised> {
        Ok(())
    }
    fn create_job_object(&mut self) -> Handle {
        1
    }
    fn set_information_job_object(&mut self, _: Handle, _: i32, _: u32) -> bool {
        true
    }
    fn assign_process_to_job_object(&mut self, _: Handle, _: Handle) -> bool {
        true
    }
    fn open_process(&mut self, _: u32, _: bool, pid: i64) -> Handle {
        self.open
            .push((pid, pid == BEAT && self.reused && self.waited));
        self.open.len() as Handle + 1
    }
    fn terminate_process(&mut self, process: Handle, _: u32) -> bool {
        let found = self.of(process).unwrap();
        self.ended.push(found);
        true
    }
    fn wait_for_single_object(&mut self, handle: Handle, _: u32) -> u32 {
        let runs = self.of(handle).is_some_and(|found| self.runs(found));
        if runs { WAIT_TIMEOUT } else { 0 }
    }
    fn close_handle(&mut self, _: Handle) -> bool {
        self.closed += 1;
        true
    }
    fn spawn(&mut self, _: &[String], _: u32) -> Result<i64, Raised> {
        Ok(HELPER)
    }
    fn wait_child(&mut self, _: i64, _: f64) -> Result<(), Raised> {
        Ok(())
    }
    fn resume_process(&mut self, _: Handle) {}
    fn await_json(&mut self, _: &str, _: f64) -> Option<Value> {
        car_machine::json::from_str(r#"{"pid":20,"in_job":false,"kill_on_close":false}"#).ok()
    }
    fn sleep(&mut self, _: f64) {
        self.waited = true;
    }
    fn remove(&mut self, _: &str) {}
}

#[test]
fn a_program_that_took_the_heartbeats_number_is_neither_ended_nor_counted() {
    let mut table = Table {
        reused: true,
        ..Table::default()
    };
    let facts = probe(&mut table, "").unwrap();
    assert_eq!(table.ended, []);
    assert!(facts.started && !facts.survived);
    assert_eq!(table.closed, table.open.len() + 1, "every handle let go");
}

#[test]
fn the_heartbeat_that_was_seen_is_ended() {
    let mut table = Table::default();
    let facts = probe(&mut table, "").unwrap();
    assert_eq!(table.ended, [(BEAT, false)]);
    assert!(facts.survived && facts.kill_on_close);
    assert_eq!(table.closed, table.open.len() + 1, "every handle let go");
}
