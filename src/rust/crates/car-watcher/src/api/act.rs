//! Dispatch of the host's closed action table. The harness may still supply a name.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act<'a> {
    TrayStarted(&'a Map),
    Closed,
    CardsAttached,
    CardsDetached,
    Toggle(&'a Map),
    Stop,
    OpenDashboard(&'a Map),
    OpenChat(&'a Map),
    NoticeAction(&'a Map),
    NoticeComplete(&'a Map),
    Popup(&'a Map),
    DisarmPower,
    MarkSeen,
    FailureSeen(&'a Map),
    Log(&'a Map),
    Numbers(&'a Map),
}

impl<'a> Act<'a> {
    pub fn named(name: &str, fields: &'a Map) -> Option<Self> {
        Some(match name {
            "tray_started" => Self::TrayStarted(fields),
            "closed" => Self::Closed,
            "cards_attached" => Self::CardsAttached,
            "cards_detached" => Self::CardsDetached,
            "toggle" => Self::Toggle(fields),
            "stop" => Self::Stop,
            "open_dashboard" => Self::OpenDashboard(fields),
            "open_chat" => Self::OpenChat(fields),
            "notice_action" => Self::NoticeAction(fields),
            "notice_complete" => Self::NoticeComplete(fields),
            "popup" => Self::Popup(fields),
            "disarm_power" => Self::DisarmPower,
            "mark_seen" => Self::MarkSeen,
            "failure_seen" => Self::FailureSeen(fields),
            "log" => Self::Log(fields),
            "numbers" => Self::Numbers(fields),
            _ => return None,
        })
    }
}

impl Watcher {
    /// R9 can drop the text adapter after the scripted callers move.
    pub fn post_action(&self, action: &str, fields: &Map) -> Value {
        if let Some(known) = Act::named(action, fields) {
            return self.act(known);
        }
        crate::numbers::COUNTS.ran(crate::numbers::Work::Action);
        let mut map = Map::new();
        map.insert("ok".into(), Value::Bool(false));
        map.insert("error".into(), Value::from("not_ported"));
        Value::Object(map)
    }

    /// The host's answers to the two waits and the card stack's attachment (`tray_started`, `closed`,
    /// `cards_attached`, `cards_detached`); `toggle`, `stop` and `disarm_power` through the control layer with the
    /// reference's actors; `popup {call, args}` done as `perform` does it (`surface::Shared::act`) and
    /// `failure_seen`/`mark_seen` as the icon's `_failure_seen` (`acknowledge_failure()`), each followed at once by a
    /// snapshot drawn from the outcome; `open_dashboard` and `open_chat` as `ui/tray/dashboard.py` opens the window,
    /// `notice_action` as `App._notice_action` (`notifier.activate`, actor "toast"); `cards_attached`/`cards_detached`
    /// attach and detach the card stack's inbox, and `notice_complete {id, shown}` ends a card's notice
    /// (`notifier.complete`); `numbers` is the host's part of the number line (`numbers`).
    pub fn act(&self, action: Act<'_>) -> Value {
        let answer = |ok: bool| Value::Object(Map::from_iter([("ok".into(), Value::Bool(ok))]));
        crate::numbers::COUNTS.acted(action);
        match action {
            Act::Numbers(fields) => {
                crate::numbers::COUNTS.host(fields, crate::clock::monotonic());
                answer(true)
            }
            Act::TrayStarted(_) => {
                self.events.tray_started(true);
                answer(true)
            }
            Act::Closed => {
                self.events.closed();
                answer(true)
            }
            Act::CardsAttached => {
                self.events.attach_cards();
                answer(true)
            }
            Act::CardsDetached => {
                // The stack's `stop`: what it never took ends as the toast, off this thread (`_complete(notice, False)`).
                let waiting = self.events.detach_cards();
                if !waiting.is_empty() {
                    let paths = self.paths();
                    car_machine::stack::spawn_deep(move || {
                        complete_untaken(
                            waiting,
                            |notice| crate::notices::complete(notice, &Value::Bool(false)),
                            |line| {
                                if let Some(paths) = &paths {
                                    log_line(paths, line);
                                }
                            },
                        );
                    });
                }
                answer(true)
            }
            Act::NoticeComplete(fields) => {
                // `notifier.complete(notice, shown is True)`; the host posts it on a worker thread (PowerShell runs).
                let id = fields.get("id").cloned().unwrap_or(Value::Null);
                match self.events.take_posted(&id) {
                    Some(notice) => {
                        let shown =
                            Value::Bool(matches!(fields.get("shown"), Some(Value::Bool(true))));
                        answer(crate::notices::complete(&notice, &shown))
                    }
                    None => answer(false),
                }
            }
            Act::Stop => answer(
                self.stop() != 0
                    || self
                        .state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .is_some(),
            ),
            Act::Toggle(_) | Act::DisarmPower => match self.control() {
                Some(control) => {
                    let done = if let Act::Toggle(fields) = action {
                        let paused = fields.get("paused").is_some_and(car_machine::pyval::truthy);
                        control.set_enabled(paused).is_ok()
                    } else {
                        control.disarm_power_action("tray").is_ok()
                    };
                    if done {
                        self.acted.finished();
                        let mut shared = crate::surface::held(&self.popup);
                        if matches!(action, Act::Toggle(_)) {
                            let popup = crate::surface::ControlPopup {
                                control: &control,
                                source: self.names(),
                            };
                            shared.read(&popup, crate::clock::wall());
                        }
                        self.snapshot_now(&control, &mut shared);
                    }
                    answer(done)
                }
                None => answer(false),
            },
            Act::Popup(fields) => match self.control() {
                Some(control) => {
                    let call = match fields.get("call") {
                        Some(Value::Str(call)) => call.as_str().unwrap_or_default().to_owned(),
                        _ => String::new(),
                    };
                    let args = fields.get("args").cloned().unwrap_or(Value::Null);
                    let source = self.names();
                    let popup = crate::surface::ControlPopup {
                        control: &control,
                        source,
                    };
                    let mut shared = crate::surface::held(&self.popup);
                    let mut said = shared.act(&popup, &call, &args, crate::clock::wall());
                    self.snapshot_now(&control, &mut shared);
                    if let Value::Object(map) = &mut said {
                        map.insert("revision".into(), shared.acted.count().into());
                    }
                    said
                }
                None => answer(false),
            },
            Act::FailureSeen(_) | Act::MarkSeen => match self.control() {
                Some(control) => match if let Act::FailureSeen(fields) = action
                    && let Some(at) = fields.get("through").filter(|v| !matches!(v, Value::Null))
                {
                    let Some(at) =
                        car_store::value::number(at).filter(|v| v.is_finite() && *v >= 0.)
                    else {
                        return answer(false);
                    };
                    control.acknowledge_through(at)
                } else {
                    control.acknowledge_failure(None, false)
                } {
                    Ok(_) => {
                        self.snapshot_now(&control, &mut crate::surface::held(&self.popup));
                        answer(true)
                    }
                    Err(failure) => {
                        let failed = crate::fail::Fault::from(failure);
                        self.log(&format!(
                            "tray failure acknowledgement failed ({})",
                            failed.class()
                        ));
                        answer(false)
                    }
                },
                None => answer(false),
            },
            Act::OpenDashboard(fields) | Act::OpenChat(fields) => {
                let Some(paths) = self.paths() else {
                    return answer(false);
                };
                let home = Path::new(&paths.home);
                let opened = if matches!(action, Act::OpenDashboard(_)) {
                    let page = match fields.get("page") {
                        Some(Value::Str(page)) => page.as_str(),
                        _ => None,
                    };
                    let row = fields.get("row").filter(|row| !matches!(row, Value::Null));
                    crate::dashboard::open_dashboard(home, page, row)
                } else {
                    crate::dashboard::open_chat(home, fields.get("thread").unwrap_or(&Value::Null))
                };
                match opened {
                    Ok(done) => answer(done),
                    Err(refused) => {
                        let mut map = Map::new();
                        map.insert("ok".into(), Value::Bool(false));
                        // The exception's class, whatever raised it: a value refused (ValueError) or a start Windows
                        // refused (the OSError's class) - the reference's perform answers ("failed",
                        // type(exc).__name__), never the message.
                        map.insert("error".into(), Value::from(refused.class()));
                        Value::Object(map)
                    }
                }
            }
            Act::Log(fields) => {
                // The surfaces' `log=self.logger.info` (runtime/app.py:644): one line of the watcher's log. A line
                // the log cannot encode (a lone surrogate) is dropped, as the reference's handler drops a record it
                // cannot write; with no home yet the host notes the line in launcher.log instead.
                if self.paths().is_none() {
                    return answer(false);
                }
                if let Some(Value::Str(line)) = fields.get("line")
                    && let Some(line) = line.as_str()
                {
                    self.info(line);
                }
                answer(true)
            }
            Act::NoticeAction(fields) => match (self.control(), self.paths()) {
                (Some(control), Some(paths)) => {
                    let uri = fields.get("uri").cloned().unwrap_or(Value::Null);
                    let word = crate::surface::activate(self, &control, &paths, &uri);
                    let mut map = Map::new();
                    map.insert("ok".into(), Value::Bool(true));
                    map.insert("result".into(), Value::from(word));
                    Value::Object(map)
                }
                _ => answer(false),
            },
        }
    }
}
