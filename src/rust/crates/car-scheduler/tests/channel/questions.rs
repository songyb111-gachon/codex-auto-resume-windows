use super::*;

/// The stub plug: wants P23 (or not), and answers NOT_CONFIRMED once `now - submitted_at >= WINDOW` - the design's E3
/// window in its simplest form; what it was handed is kept.
struct Stub {
    wants: bool,
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Plug for Stub {
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(self.wants && point == Point::Verify)
    }
    fn verify(&self, record: &Value) -> Hook<Alternative> {
        self.asked.lock().unwrap().push(record.clone());
        let Value::Object(row) = record else {
            return Err(HookFailed);
        };
        let now = number(get(row, "now")).ok_or(HookFailed)?;
        let at = number(get(row, "submitted_at")).ok_or(HookFailed)?;
        Ok(if now - at >= WINDOW || now < at {
            Answer::Is(Alternative::NotConfirmed)
        } else {
            Answer::Defer
        })
    }
}

pub(super) fn stub(wants: bool) -> (Guarded, Arc<Mutex<Vec<Value>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let plug = Stub {
        wants,
        asked: Arc::clone(&asked),
    };
    (Guarded::new(Box::new(plug)), asked)
}

#[derive(Default)]
pub(super) struct Script {
    reads: RefCell<Vec<&'static str>>,
    routes: RefCell<std::collections::VecDeque<Result<bool, &'static str>>>,
}

impl Script {
    pub(super) fn note(&self, name: &'static str) {
        self.reads.borrow_mut().push(name);
    }

    pub(super) fn route(&self, row: &Row) -> Result<bool, &'static str> {
        self.routes
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Ok(get(row, "for_open") == &Value::Bool(true)))
    }
}

#[test]
fn withdraw_reason_preserves_repeated_for_open_and_ordered_switch_reads() {
    let mut core = Core::new(Guarded::null());
    core.queued(&[]);
    let row = core.row();
    for second in [Ok(true), Ok(false), Err("SecondRead")] {
        core.world
            .questions
            .routes
            .replace([Ok(true), second].into());
        let mut trace = vec![
            "thread_enabled",
            "settings",
            "observing",
            "later_turns",
            "foreign_queued",
            "valid_interruption",
            "loaded",
            "for_open",
            "for_open",
        ];
        if let Ok(open) = second {
            trace.push(if open {
                "open_reason"
            } else {
                "session_reason"
            });
        }
        assert_eq!(
            watch::withdraw_reason(&mut core, &row),
            second.map(|_| Ok(None))
        );
        assert_eq!(core.world.questions.reads.take(), trace);
    }
    core.world.enabled.set(false);
    assert_eq!(
        watch::withdraw_reason(&mut core, &row),
        Ok(Ok(Some("paused".into())))
    );
    assert_eq!(
        core.world.questions.reads.take(),
        ["thread_enabled", "settings"]
    );
}
