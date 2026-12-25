//! WindowReopen.WatchForUpdate. Observe the manual-reset event on the
//! existing pump. Only the installer owns its signal and its reset.
use super::*;
use crate::page::Installation;
use car_platform::{paths::sha256_hex, sync::UpdateNotice};

fn name(absolute: &str) -> String {
    let spelling = absolute
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    format!(
        r"Local\CodexAutoResume.CloseForUpdate.{}",
        &sha256_hex(spelling.as_bytes())[..16]
    )
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Wait,
    DismissFinish,
    Unsaved,
    Reopen,
    Close,
}

#[derive(Default)]
struct Signal {
    heard: bool,
    after_own: bool,
}

impl Signal {
    fn decide(
        &mut self,
        raised: bool,
        own: Installation,
        other_install: impl FnOnce() -> bool,
        reopening: bool,
        dirty: bool,
        close: bool,
    ) -> Decision {
        use Decision::*;
        let first = raised && !self.heard;
        self.heard = raised;
        if self.after_own && own != Installation::Idle {
            return Wait;
        }
        if first && own == Installation::Finished && other_install() {
            self.after_own = true;
            return DismissFinish;
        }
        if first || std::mem::take(&mut self.after_own) {
            self.after_own = false;
            if own != Installation::Idle || reopening {
                return Wait;
            }
            return if dirty { Unsaved } else { Reopen };
        }
        if close { Close } else { Wait }
    }
}

pub(super) struct Watch {
    event: Option<UpdateNotice>,
    signal: Signal,
}

impl Watch {
    pub fn new(root: &Path) -> Self {
        let event = std::path::absolute(root)
            .ok()
            .and_then(|p| UpdateNotice::listen(&name(p.to_str()?)));
        Self {
            event,
            signal: Signal::default(),
        }
    }
    pub fn poll(
        &mut self,
        root: &Path,
        book: &mut Book,
        reopening: bool,
        record: impl FnOnce() -> String,
    ) -> bool {
        let raised = self.event.as_ref().is_some_and(UpdateNotice::raised);
        let close = std::mem::take(&mut book.close);
        if !raised && !self.signal.heard && !self.signal.after_own && !close {
            return false;
        }
        match self.signal.decide(
            raised,
            book.installation(),
            UpdateNotice::install_running,
            reopening,
            book.dirty(),
            close,
        ) {
            Decision::Wait => false,
            Decision::DismissFinish => {
                book.dismiss_finish();
                false
            }
            Decision::Unsaved => {
                write(root, true, "unsaved");
                false
            }
            Decision::Reopen => {
                write(root, false, &record());
                true
            }
            Decision::Close => true,
        }
    }
}

fn file(unsaved: bool, pid: u32) -> String {
    let stem = if unsaved {
        "update-unsaved"
    } else {
        "reopen-after-update"
    };
    format!("{stem}-{pid}.txt")
}
fn write(root: &Path, unsaved: bool, text: &str) {
    let dir = root.join("config");
    if dir.is_dir() {
        // As in CloseForUpdate a failed write leaves no authority to
        // reopen. It does not veto an ordinary window close.
        let _ = std::fs::write(dir.join(file(unsaved, std::process::id())), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    use Installation::*;

    #[test]
    fn unsaved_and_unanswered_wait_for_reset() {
        let mut s = Signal::default();
        let mut ask = |raised, own, reopening, dirty| {
            s.decide(raised, own, || panic!(), reopening, dirty, false)
        };
        assert_eq!(ask(true, Running, false, true), Wait);
        assert_eq!(ask(true, Idle, false, false), Wait);
        assert_eq!(ask(false, Idle, false, false), Wait);
        assert_eq!(ask(true, Idle, true, true), Wait);
        assert_eq!(ask(false, Idle, false, false), Wait);
        assert_eq!(ask(true, Idle, false, true), Unsaved);
        assert_eq!(ask(true, Idle, false, false), Wait);
        assert_eq!(ask(false, Idle, false, false), Wait);
        assert_eq!(ask(true, Idle, false, false), Reopen);
    }

    #[test]
    fn an_actual_install_may_dismiss_a_finished_page_and_answer_only_after_close() {
        for dirty in [true, false] {
            let mut s = Signal::default();
            assert_eq!(
                s.decide(true, Finished, || false, false, dirty, false),
                Wait
            );
            assert_eq!(
                s.decide(false, Finished, || panic!(), false, dirty, false),
                Wait
            );
            assert_eq!(
                s.decide(true, Finished, || true, false, dirty, false),
                DismissFinish
            );
            assert_eq!(
                s.decide(true, Finished, || panic!(), false, dirty, false),
                Wait
            );
            assert_eq!(
                s.decide(false, Idle, || panic!(), false, dirty, true),
                if dirty { Unsaved } else { Reopen }
            );
            assert_eq!(
                s.decide(false, Idle, || panic!(), false, false, false),
                Wait
            );
        }
        let mut s = Signal::default();
        assert_eq!(
            s.decide(false, Idle, || panic!(), false, false, true),
            Close
        );
    }
    #[test]
    fn update_event_and_records_are_per_installation_and_per_process() {
        assert_eq!(
            name(r"C:\Example\Home\"),
            r"Local\CodexAutoResume.CloseForUpdate.51abc64520856793"
        );
        assert_eq!(file(false, 123), "reopen-after-update-123.txt");
        assert_eq!(file(true, 456), "update-unsaved-456.txt");
    }
}
