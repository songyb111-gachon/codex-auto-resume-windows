//! The pipes of one gh: what it writes and what it is given.

/// Two bytes, then a panic, as a reader's own bug would.
struct Panicking(bool);

impl std::io::Read for Panicking {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if std::mem::replace(&mut self.0, true) {
            panic!("a reader's bug")
        }
        buffer[..2].copy_from_slice(b"ok");
        Ok(2)
    }
}

#[test]
fn a_reader_that_panics_answers_what_it_had_read() {
    assert_eq!(
        super::drained(Panicking(false)).join().ok(),
        Some(b"ok".to_vec())
    );
}

/// A pipe nobody reads: a write waits until it is let go.
struct Full(
    std::sync::mpsc::Receiver<()>,
    std::sync::mpsc::Sender<usize>,
);

impl std::io::Write for Full {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        let _ = self.1.send(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The time limit is looked at while the input is still being written, not after: a gh that reads none of a large
/// report was waited for with no limit at all.
#[test]
fn an_input_nobody_reads_holds_no_one() {
    let (let_go, held) = std::sync::mpsc::channel();
    let (wrote, written) = std::sync::mpsc::channel();
    super::fed(Full(held, wrote), vec![b'x'; 100_000]);
    assert!(written.try_recv().is_err());
    let_go.send(()).unwrap();
    assert_eq!(written.recv(), Ok(100_000));
}
