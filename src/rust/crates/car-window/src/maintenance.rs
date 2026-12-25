//! DashboardMaintenance. Questions and replies consume their tickets. The
//! installer gets one separate consent after the verified download's notes.
use crate::{
    bridge::{Answer, Call, Mode},
    compat::{Compatibility, Supplements},
    display::{Words, object, text},
    page::{Ask, Effect, Key, Message, ResultOf, Work},
    prompts,
};
use car_machine::json::{self, Map, Options, Value};
use car_platform::ui::desktop::{Native, Picked};
use car_surface::wire::Reply;
use car_ui::dialog::{Outcome, Session};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

mod answer;
mod dialogs;
mod notes;
mod progress;
mod start;
#[cfg(test)]
mod tests;
mod worker;
use answer::{Repair, Update};
pub(crate) use dialogs::refused;
use dialogs::{question, tell};
use worker::{Event, Job};

fn suggested(w: &Words<'_>) -> String {
    let now = w.data.now;
    let stamp = w.when(now).replace(['-', ':'], "").replace(' ', "-");
    let second = ((now + w.data.still_shift.unwrap_or_default()).floor() as i64).rem_euclid(60);
    format!("codex-auto-resume-diagnostics-{stamp}{second:02}.json")
}
fn export(path: &std::path::Path, w: &Words<'_>, out: &mut Vec<Effect>) {
    if path.is_file() {
        tell(w, w.s("diag.export_exists"), out);
        return;
    }
    let Some(target) = path
        .to_str()
        .and_then(|p| json::to_string(&Value::from(p), &Options::wire()).ok())
    else {
        tell(w, w.s("action.failed"), out);
        return;
    };
    out.push(Effect::Call(
        "export",
        Call {
            argument: format!(r#"{{"path":{target}}}"#),
            ..Call::read("diagnostics")
        },
        Work::Action,
    ))
}
fn stop(w: &Words<'_>, a: Answer, out: &mut Vec<Effect>) {
    if let Ok(Reply::Ok(m)) = a {
        let key = match object(&m, "result").and_then(|m| text(m, "state")) {
            Some("stopped") => "diag.stop_stopped",
            Some("still-finishing") => "diag.stop_finishing",
            Some("not-running") => "diag.stop_not_running",
            _ => "diag.stop_unknown",
        };
        tell(w, w.s(key), out)
    } else {
        prompts::report(w.locale, &a, out)
    }
    out.push(Effect::AfterChange)
}
type Identity = (Value, Value);
fn identity(m: &Map) -> Option<Identity> {
    let watcher = object(m, "watcher")?;
    let value = |k: &str| {
        watcher
            .get(k)
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
    };
    Some((value("pid")?, value("started_at")?))
}
struct Installing {
    before: Option<Identity>,
    version: String,
}
impl Installing {
    fn handover(&self, answer: &Answer) -> Key {
        let now = match answer {
            Ok(Reply::Ok(m)) => object(m, "result")
                .or_else(|| object(m, "status"))
                .and_then(identity),
            _ => None,
        };
        if now.is_none() {
            "diag.update_watcher_unknown"
        } else if now == self.before {
            "diag.update_watcher_same"
        } else {
            "diag.update_watcher_restarted"
        }
    }
}
#[derive(Default)]
pub(crate) struct Maintenance {
    pub fact: Option<String>,
    pub checking: bool,
    pub changed: bool,
    asking: Option<Key>,
    worker: Option<Receiver<Event>>,
    launch: Option<worker::Launch>,
    repairing: bool,
    live: Option<Update>,
    offer: Option<Update>,
    installing: Option<Installing>,
    notes: Option<Sender<bool>>,
    waiting: bool,
    progress: f64,
}
impl Maintenance {
    pub fn installing(&self) -> bool {
        self.installing.is_some()
    }
    pub fn working(&self) -> bool {
        self.worker.is_some() || self.live.is_some()
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some() || self.live.is_some() || self.installing.is_some() || self.waiting
    }
    pub fn blocks(&self) -> bool {
        self.busy() || self.asking.is_some()
    }
    fn ask(&mut self, key: Key, body: String, w: &Words<'_>, out: &mut Vec<Effect>) {
        self.asking = Some(key);
        out.push(question(w, key, body))
    }
    fn fact(&mut self, value: String) {
        self.fact = Some(value);
        self.changed = true;
    }
    fn begin(&mut self, job: Job, w: &Words<'_>) {
        self.repairing = job == Job::Repair;
        self.checking = job == Job::Check;
        self.progress = 0.;
        if !self.repairing {
            self.fact(w.s(if self.checking {
                "diag.update_asking"
            } else {
                "diag.update_installing"
            }))
        }
        self.worker = Some(match self.launch {
            Some(fake) => fake(job),
            None => worker::launch(job, w.data.completed.clone()),
        })
    }
    pub fn receive(
        &mut self,
        m: Message,
        w: &Words<'_>,
        compat: &mut Compatibility,
        reads: &mut Supplements,
        out: &mut Vec<Effect>,
    ) {
        match m {
            Message::Press(_) if self.blocks() || w.data.busy.waiting() => {}
            Message::Press("action.export") => {
                self.asking = Some("export");
                out.push(Effect::Ask(
                    "export",
                    Ask::Windows(Native::File {
                        title: String::new(),
                        save_as: Some(suggested(w)),
                        folder: false,
                    }),
                ))
            }
            Message::Press("action.stop_watcher") if !w.data.busy.starting => {
                self.ask("stop", w.s("confirm.stop_watcher"), w, out)
            }
            Message::Press("action.open_logs") => {
                if let Err(e) = worker::logs() {
                    tell(w, format!("{}\r\n\r\n{e}", w.s("action.failed")), out)
                }
            }
            Message::Press("action.repair") if !refused(w, out) => {
                self.ask("repair", w.s("confirm.repair"), w, out)
            }
            Message::Press("action.check_updates") if w.data.busy.update() => {
                self.begin(Job::Check, w)
            }
            Message::Answered("install-wait", _) => self.waiting = false,
            Message::Answered(tag, result) if self.asking == Some(tag) => {
                self.asking = None;
                self.answered(tag, result, w, out)
            }
            Message::Reply("stop", a) => stop(w, a, out),
            Message::Reply("export", a) => {
                if matches!(a, Ok(Reply::Ok(_))) {
                    tell(w, w.s("diag.export_done"), out)
                } else {
                    prompts::report(w.locale, &a, out)
                }
            }
            Message::Reply("live", a) => {
                let view = match &a {
                    Ok(Reply::Ok(m)) => object(m, "compatibility"),
                    _ => None,
                };
                if let Some(result) = self.live.take() {
                    self.finish(result, view, w, compat, reads, out)
                }
            }
            Message::Reply("installed", a) => {
                if let Some(job) = self.installing.take() {
                    tell(
                        w,
                        [
                            w.field("diag.update_done", "version", job.version.as_str()),
                            w.s(job.handover(&a)),
                            w.s("diag.update_reopen"),
                        ]
                        .join("\r\n\r\n"),
                        out,
                    );
                    out.push(Effect::AfterChange)
                }
            }
            Message::Tick | Message::Shown if !self.waiting => self.poll(w, compat, reads, out),
            _ => {}
        }
    }
    fn answered(&mut self, key: Key, result: ResultOf, w: &Words<'_>, out: &mut Vec<Effect>) {
        let yes = matches!(result, ResultOf::Dialog(Outcome::Accept, _));
        match key {
            "export" => {
                if let ResultOf::Windows(Picked::File(path)) = result {
                    export(&path, w, out)
                }
            }
            "stop" if yes => out.push(Effect::Call(
                "stop",
                Call::read("stop-watcher"),
                Work::Action,
            )),
            "repair" if yes && !refused(w, out) => self.begin(Job::Repair, w),
            "update" | "preview" => {
                let Some(offer) = self.offer.take() else {
                    return;
                };
                let preview = key == "preview";
                if !yes {
                    if !preview {
                        tell(w, offer.words(w), out)
                    }
                    return;
                }
                if !w.data.busy.update() || refused(w, out) {
                    return;
                }
                let version = if preview {
                    let Some(v) = offer.preview else { return };
                    v
                } else {
                    offer.latest
                };
                self.installing = Some(Installing {
                    before: w.data.dashboard_status().and_then(|s| identity(s.as_map())),
                    version: version.clone(),
                });
                self.begin(
                    Job::Install {
                        version,
                        preview,
                        locale: w.locale.to_string(),
                    },
                    w,
                );
                self.wait(w, out)
            }
            "notes" => {
                if let Some(sender) = self.notes.take()
                    && sender.send(yes).is_ok()
                    && yes
                {
                    self.wait(w, out)
                }
            }
            _ => {}
        }
    }
    fn wait(&mut self, w: &Words<'_>, out: &mut Vec<Effect>) {
        self.waiting = true;
        out.push(question(w, "install-wait", w.s("diag.update_installing")))
    }
    pub fn dialog(
        &mut self,
        session: &Session,
        w: &Words<'_>,
        compat: &mut Compatibility,
        reads: &mut Supplements,
        out: &mut Vec<Effect>,
    ) {
        self.poll(w, compat, reads, out);
        if self.worker.is_none() || self.notes.is_some() {
            // The completed download's modal gives way to Notes. Accepting
            // starts the next modal on the same run and progress counter.
            session.advance(session.ticket, 1.);
        } else if self.progress > 0. {
            session.advance(session.ticket, self.progress)
        }
    }
    fn poll(
        &mut self,
        w: &Words<'_>,
        compat: &mut Compatibility,
        reads: &mut Supplements,
        out: &mut Vec<Effect>,
    ) {
        while let Some(rx) = &self.worker {
            let event = match rx.try_recv() {
                Ok(e) => e,
                Err(TryRecvError::Empty) => break,
                Err(_) if self.repairing => Event::Repaired(Repair::new("diag.repair_failed")),
                Err(_) => Event::Checked(Update::other("failed", String::new())),
            };
            match event {
                Event::Progress(at) => self.progress = at,
                Event::Notes(body, sender) => {
                    self.notes = Some(sender);
                    self.ask(
                        "notes",
                        format!(
                            "{}\r\n\r\n{}",
                            w.s("installer.update.whats_new"),
                            body.unwrap_or_else(|| w.s("installer.update.no_notes"))
                        ),
                        w,
                        out,
                    );
                    break;
                }
                Event::Repaired(result) => {
                    self.worker = None;
                    self.repairing = false;
                    tell(w, result.words(w), out);
                    out.push(Effect::AfterChange)
                }
                Event::Checked(result) => {
                    self.worker = None;
                    if self.installing.is_some()
                        && matches!(result.outcome, "later" | "handover-unfinished" | "handover")
                    {
                        self.installing = None;
                        if result.outcome == "handover-unfinished" {
                            tell(w, result.installer_words(w), out)
                        }
                        if result.outcome == "handover" {
                            self.fact(w.field("diag.update_installed", "version", &result.latest));
                            out.push(Effect::Finish(crate::page::Finish::HandedOver))
                        } else {
                            self.fact(result.fact(w))
                        }
                    } else if result
                        .compat
                        .as_deref()
                        .is_some_and(|s| s.starts_with("refreshed "))
                    {
                        self.live = Some(result);
                        out.push(Effect::Call(
                            "live",
                            Call {
                                argument: r#"{"live":true}"#.into(),
                                mode: Mode::Once,
                                ..Call::read("compatibility")
                            },
                            Work::Read,
                        ))
                    } else {
                        self.finish(result, None, w, compat, reads, out)
                    }
                }
            }
        }
    }
    fn finish(
        &mut self,
        result: Update,
        live: Option<&Map>,
        w: &Words<'_>,
        compat: &mut Compatibility,
        reads: &mut Supplements,
        out: &mut Vec<Effect>,
    ) {
        self.checking = false;
        if let Some(line) = &result.compat {
            compat.after_check(w, line, live);
            reads.reread(w.data, out)
        }
        self.fact(result.fact(w));
        if let Some(job) = &self.installing {
            if result.outcome == "installed" {
                self.fact(w.field("diag.update_installed", "version", &job.version));
                out.push(Effect::Call("installed", Call::read("status"), Work::Read))
            } else {
                self.installing = None;
                tell(w, result.installer_words(w), out)
            }
        } else if result.outcome == "available" {
            let body = w
                .field("confirm.update", "latest", &result.latest)
                .replace("{current}", &w.embed(&result.current));
            self.offer = Some(result);
            self.ask("update", body, w, out);
        } else if matches!(result.outcome, "current" | "newer-local")
            && let Some(v) = &result.preview
        {
            let body = w.field("confirm.prerelease", "version", v);
            self.offer = Some(result);
            self.ask("preview", body, w, out)
        } else {
            tell(w, result.words(w), out)
        }
    }
}
