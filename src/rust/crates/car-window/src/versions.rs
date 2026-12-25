//! Install another version. Each dialog owns one receiver. An answer can
//! advance only the particular phase that asked for it.
mod parse;
mod progress;
mod render;
pub(crate) use render::recorded;
mod runner;
mod setup;
#[cfg(test)]
mod tests;
mod words;

use crate::{
    data::Data,
    display::{Words, yes},
    hero::word,
    page::{Effect, ResultOf},
    prompts,
    tools::{Pane, form::*, table::Table},
};
use car_platform::ui::{Drawn, text::Typesetter, window::Cursor};
use car_ui::{
    controls::button::Weight,
    dialog::{self, Choice, Dialog, Prompt},
    layout::{Edges, Measuring, Style},
    list::List,
    paint::Skin,
    theme::Token,
    tree::{Change, Room},
};
use parse::{Catalog, Failure, Outcome, Pick, Release};
use runner::{End, Event, Installed, Output, Request, Runner};
use std::sync::mpsc::{Receiver, TryRecvError};
pub(crate) use words::After;

// The shell owns the Dashboard's lifetime. It consumes a successful
// handover once, after delivering the modal answer, on its own UI thread.
thread_local! {
    static CLOSE: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}
pub fn take_close() -> bool {
    CLOSE.take()
}

fn page(d: &Data) -> Option<String> {
    (d.page != "overview"
        && (crate::reopen::page(&d.page) || d.extra_pages.contains(&d.page.as_str())))
    .then(|| d.page.clone())
}
pub(crate) fn open(locale: &str, d: &Data, out: &mut Vec<Effect>) -> Option<Versions> {
    if !d.busy.update() {
        return None;
    }
    let w = Words { locale, data: d };
    let why = if let Some(family) = &d.stuck {
        w.field(
            "diag.inside_app",
            "app",
            car_platform::kernel::app_name(Some(family)),
        )
    } else if let Some(runner) = Installed::here() {
        return Some(Versions::new(locale, Box::new(runner)));
    } else {
        w.s("diag.update_incomplete")
    };
    out.push(prompts::say(locale, "report", why, None));
    None
}

struct Picker {
    frame: Frame,
    table: Table,
    said: Id,
    notes: Id,
    install: Id,
}
impl Picker {
    fn wait(&self, t: &mut Turn<'_>, on: bool) {
        let c = &t.input.clock;
        let tree = &mut t.dialog.tree;
        let rect = tree.rect(self.table.id);
        tree.change::<List>(self.table.id, |l| {
            if on {
                l.wait.owner(c, true);
                l.wait.window = Some(rect);
                l.wait.begin(c);
            } else {
                l.wait.end(c)
            }
            Some(Change::Look)
        });
        t.cursor = Some(if on { Cursor::Wait } else { Cursor::Arrow });
    }
    fn fill(&self, t: &mut Turn<'_>, w: &Words<'_>, answer: Output) -> Option<Catalog> {
        self.wait(t, false);
        let code = match answer.end {
            End::Done(n) => n,
            _ => -1,
        };
        let (catalog, said, notes) = match parse::listing(&answer.printed, code) {
            Ok(cat) => {
                let notes = format!(
                    "{}\r\n{}",
                    w.field("pick.floor", "version", &cat.floor),
                    w.field("pick.advanced_since", "version", &cat.since)
                );
                let rows = cat
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| r.row(w, i))
                    .collect();
                self.frame.setter.set_scale(t.dialog.room.scale);
                let m = crate::page::measure(&self.frame.setter, t.dialog.room);
                self.table
                    .replace(t.dialog, &t.input.clock, m, rows, false, false);
                (Some(cat), String::new(), notes)
            }
            Err(Failure::Unavailable) => (
                None,
                words::unavailable(w, &answer.printed, true),
                String::new(),
            ),
            Err(Failure::Unreadable) => (None, w.s("pick.list_failed"), String::new()),
        };
        set(&mut t.dialog.tree, self.said, &said);
        set(&mut t.dialog.tree, self.notes, &notes);
        self.frame.layout(t.dialog);
        catalog
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Listing,
    Confirm,
    Installing,
    Finished,
    Converted,
    Closed,
}
pub(crate) struct Versions {
    locale: String,
    runner: Box<dyn Runner>,
    phase: Phase,
    request: Option<Request>,
    rx: Option<Receiver<Event>>,
    picker: Option<Picker>,
    catalog: Option<Catalog>,
    chosen: Option<usize>,
    preselect: Option<usize>,
    accounts: bool,
    observe: bool,
    before: Option<(String, String)>,
    run: progress::Run,
    result: Option<(Pick, Output)>,
    after: Option<After>,
}
impl Versions {
    fn new(locale: &str, runner: Box<dyn Runner>) -> Self {
        Self {
            locale: locale.into(),
            runner,
            phase: Phase::Listing,
            request: Some(Request::listing()),
            rx: None,
            picker: None,
            catalog: None,
            chosen: None,
            preselect: None,
            accounts: false,
            observe: false,
            before: None,
            run: progress::Run::default(),
            result: None,
            after: None,
        }
    }
    fn listing(
        &mut self,
        setter: &Typesetter,
        m: Measuring<'_>,
        room: Room,
        skin: &Skin,
    ) -> Drawn<Dialog> {
        let s = |k| word(&self.locale, k);
        let (mut d, frame) = Frame::new(
            setter,
            m,
            room,
            skin,
            &s("pick.title"),
            &self.locale,
            (740., 460.),
        )?;
        let table = Table::add(
            &mut d,
            m,
            &self.locale,
            "pick.title",
            &[
                ("pick.col_version", 120),
                ("pick.col_kind", 130),
                ("pick.col_edition", 110),
                ("pick.col_note", 300),
            ],
            false,
        );
        d.tree.set_style(
            d.card,
            column()
                .pad(Edges {
                    bottom: 0.,
                    ..Edges::all(8.)
                })
                .grow(1),
        );
        d.tree.set_style(frame.footer, column());
        let said = label(
            &mut d.tree,
            frame.footer,
            &s("pick.asking"),
            Token::Secondary,
        );
        let notes = label(&mut d.tree, frame.footer, "", Token::Secondary);
        let buttons = d
            .tree
            .add(
                frame.footer,
                row().pad(Edges {
                    top: 8.,
                    bottom: 12.,
                    ..Edges::default()
                }),
                None,
            )
            .unwrap();
        d.tree.add(buttons, Style::default().grow(1), None);
        d.cancel = Some(button(
            &mut d.tree,
            buttons,
            &s("action.close"),
            Weight::Plain,
        ));
        let install = button(&mut d.tree, buttons, &s("pick.install"), Weight::Primary);
        d.accept = Some(install);
        enable(
            &mut d.tree,
            install,
            &car_ui::clock::Clock::new(car_ui::clock::Motion::Nothing),
            false,
        );
        frame.ready(&mut d, table.id);
        self.picker = Some(Picker {
            frame,
            table,
            said,
            notes,
            install,
        });
        Ok(d)
    }
    fn selected(&self) -> Option<&Release> {
        self.catalog
            .as_ref()?
            .rows
            .get(self.chosen?)
            .filter(|r| r.offered())
    }
    fn confirm(
        &self,
        setter: &Typesetter,
        m: Measuring<'_>,
        room: Room,
        skin: &Skin,
    ) -> Drawn<Dialog> {
        let data = Data::default();
        let w = Words {
            locale: &self.locale,
            data: &data,
        };
        let offer = self.selected().unwrap();
        let body = offer.confirm(
            &w,
            self.catalog.as_ref().unwrap(),
            self.accounts,
            self.observe,
        );
        let delete = w.s("installer.options.delete_saved_accounts");
        Dialog::with_choice(
            Prompt {
                title: "Codex Auto Resume",
                close: &w.s("action.close"),
                body: &body,
                answer: dialog::Answer::Question {
                    accept: &w.s("action.install"),
                    cancel: &w.s("action.not_now"),
                    weight: Weight::Plain,
                    start_on_cancel: true,
                },
            },
            offer.deletion(self.accounts).then_some(Choice {
                label: &delete,
                checked: false,
                when_checked: &body,
            }),
            setter,
            m,
            room.flow,
            skin,
        )
    }
    fn receive(&mut self) -> Option<Output> {
        let rx = self.rx.as_ref()?;
        // Yield to input even if the child is still printing.
        for _ in 0..128 {
            match rx.try_recv() {
                Ok(Event::Line(line)) => self.run.line(&line),
                Ok(Event::End(output)) => return Some(output),
                Err(TryRecvError::Disconnected) => return Some(Output::default()),
                Err(TryRecvError::Empty) => break,
            }
        }
        None
    }
    fn choose(&mut self, t: &mut Turn<'_>, output: Option<Output>) {
        let p = self.picker.as_mut().unwrap();
        let w = Words {
            locale: &self.locale,
            data: t.data,
        };
        if let Some(a) = output {
            self.catalog = p.fill(t, &w, a);
        }
        if let Some(i) = self.preselect.take()
            && self.catalog.as_ref().is_some_and(|cat| i < cat.rows.len())
        {
            let at = crate::tools::table::place(t.dialog, p.table.id, &t.input.clock);
            t.dialog.tree.change::<List>(p.table.id, |l| {
                l.perform(
                    at,
                    Some(&car_ui::list::providers::Part::Row(i.to_string())),
                    car_ui::access::Act::Choose,
                );
                Some(Change::Look)
            });
        }
        p.table.input(t);
        if let Some(catalog) = &self.catalog {
            let choice = p
                .table
                .get(t.dialog)
                .selected()
                .and_then(|r| r.key.parse::<usize>().ok());
            if self.chosen != choice {
                self.chosen = choice;
                let r = choice.and_then(|i| catalog.rows.get(i));
                enable(
                    &mut t.dialog.tree,
                    p.install,
                    &t.input.clock,
                    r.is_some_and(Release::offered),
                );
                set(
                    &mut t.dialog.tree,
                    p.said,
                    &r.map(|r| r.meaning(&w)).unwrap_or_default(),
                );
                p.frame.layout(t.dialog);
            }
        }
    }
    fn ended(&mut self, output: Output) {
        let expected = &self.selected().unwrap().package;
        let done = match output.end {
            End::Done(n) => parse::pick(&output.printed, n, expected),
            End::Running => Pick {
                outcome: Outcome::Running,
                code: -2,
                converted: None,
            },
            End::Incomplete | End::Failed => Pick {
                outcome: if output.end == End::Incomplete {
                    Outcome::Incomplete
                } else {
                    Outcome::Failed
                },
                code: -1,
                converted: None,
            },
        };
        self.result = Some((done, output))
    }
    fn report(&mut self, d: &Data, out: &mut Vec<Effect>) {
        let (pick, answer) = self.result.take().unwrap();
        match pick.outcome {
            Outcome::Installed => {
                if self.runner.has_dashboard() && self.runner.open_dashboard(page(d).as_deref()) {
                    CLOSE.set(true);
                    return;
                }
                self.after = Some(After {
                    before: self.before.take(),
                    version: self.selected().unwrap().package.version.clone(),
                    converted: pick.converted,
                });
            }
            Outcome::Unfinished(_) => out.push(Effect::AfterChange),
            Outcome::Handover => CLOSE.set(true),
            _ => {
                let w = Words {
                    locale: &self.locale,
                    data: d,
                };
                let why = words::failure(&w, &pick, &answer.printed, &answer.errors, &self.run.log);
                out.push(prompts::say(&self.locale, "report", why, None));
                out.push(Effect::AfterChange);
            }
        }
    }
}

impl Pane for Versions {
    fn installation(&self) -> crate::page::Installation {
        use crate::page::Installation::*;
        match self.phase {
            Phase::Installing => Running,
            Phase::Finished | Phase::Converted => Finished,
            _ => Idle,
        }
    }
    fn build(
        &mut self,
        setter: &Typesetter,
        m: Measuring<'_>,
        room: Room,
        skin: &Skin,
    ) -> Drawn<Dialog> {
        match self.phase {
            Phase::Listing => self.listing(setter, m, room, skin),
            Phase::Confirm => self.confirm(setter, m, room, skin),
            Phase::Installing | Phase::Finished => {
                let data = Data::default();
                let w = Words {
                    locale: &self.locale,
                    data: &data,
                };
                let done = self.result.as_ref().map(|(p, _)| {
                    (
                        p.code,
                        self.catalog.as_ref().unwrap().rows[self.chosen.unwrap()]
                            .package
                            .version
                            .as_str(),
                    )
                });
                self.run.build(&w, setter, m, room, skin, done)
            }
            Phase::Converted => {
                let data = Data::default();
                let w = Words {
                    locale: &self.locale,
                    data: &data,
                };
                let counts = self.result.as_ref().unwrap().0.converted.unwrap();
                Dialog::build(
                    Prompt {
                        title: "Codex Auto Resume",
                        close: &w.s("action.close"),
                        body: &words::conversion(&w, counts, true),
                        answer: dialog::Answer::Notice,
                    },
                    setter,
                    m,
                    room.flow,
                    skin,
                )
            }
            Phase::Closed => unreachable!(),
        }
    }
    fn turn(&mut self, t: &mut Turn<'_>) {
        if let Some(request) = self.request.take() {
            if let Some(p) = &self.picker {
                p.wait(t, true)
            }
            self.rx = Some(self.runner.begin(request));
        }
        let output = self.receive();
        if output.is_some() {
            self.rx = None
        }
        match self.phase {
            Phase::Listing => self.choose(t, output),
            Phase::Installing | Phase::Finished => {
                self.run.turn(t, &self.locale);
                if let Some(output) = output {
                    self.ended(output);
                    t.progress = Some(1.)
                }
            }
            _ => {}
        }
    }
    fn finish(&mut self, answer: ResultOf, d: &Data, out: &mut Vec<Effect>) {
        self.rx = None;
        self.picker = None;
        let phase = std::mem::replace(&mut self.phase, Phase::Closed);
        let ResultOf::Dialog(action, checked) = answer else {
            return;
        };
        let accepted = action == dialog::Outcome::Accept;
        match phase {
            Phase::Listing if accepted && self.selected().is_some() => {
                self.accounts = self
                    .selected()
                    .is_some_and(|r| r.has("edition") && r.package.edition == "standard")
                    && self.runner.accounts();
                self.observe = d
                    .dashboard_status()
                    .is_some_and(|s| yes(s.as_map(), "observe_only"));
                self.phase = Phase::Confirm;
            }
            Phase::Confirm if accepted && d.busy.update() && d.stuck.is_none() => {
                let Some(flags) = self
                    .selected()
                    .and_then(|r| r.flags(self.accounts && checked == Some(true)))
                else {
                    return;
                };
                self.before = d
                    .dashboard_status()
                    .and_then(|s| words::watcher(s.as_map()));
                let page = page(d);
                self.request = Some(Request { flags, page });
                self.phase = Phase::Installing;
            }
            Phase::Installing if action == dialog::Outcome::Done && self.result.is_some() => {
                if self.result.as_ref().unwrap().0.outcome == Outcome::Handover {
                    self.report(d, out)
                } else {
                    self.phase = Phase::Finished
                }
            }
            Phase::Finished
                if self.result.as_ref().is_some_and(|(p, _)| {
                    p.outcome == Outcome::Installed
                        && p.converted.is_some()
                        && self.runner.has_dashboard()
                }) =>
            {
                self.phase = Phase::Converted;
            }
            Phase::Finished | Phase::Converted => self.report(d, out),
            Phase::Installing => {
                out.push(prompts::say(
                    &self.locale,
                    "report",
                    word(&self.locale, "diag.update_running"),
                    None,
                ));
                out.push(Effect::AfterChange);
            }
            _ => {}
        }
    }
    fn after(&mut self) -> Option<After> {
        self.after.take()
    }
    fn reopen(&self) -> bool {
        self.phase != Phase::Closed
    }
}
