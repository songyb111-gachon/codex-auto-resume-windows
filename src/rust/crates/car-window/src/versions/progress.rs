//! InstallerProgress. Only a milestone, a count for that milestone, or
//! the end of the process advances the bar. No time enters this model.
use super::*;
use car_ui::{
    callout::Callout,
    chrome::Spoken,
    controls::{
        link::Link,
        progress::Progress,
        step::{Stage, Step},
    },
    edit::{Editor, Field, Kind},
    theme::Role,
    tree::Label,
};
const UPDATING: &[(&str, f64, &str)] = &[
    ("Asking github.com which release is newest", 0.05, "ask"),
    (
        "Asking api.github.com for this repository's list of releases",
        0.05,
        "ask",
    ),
    (
        "Asking api.github.com for this repository's whole list of releases",
        0.05,
        "ask",
    ),
    ("Downloading v", 0.10, "download"),
    ("SHA-256 ", 0.25, "verify"),
    ("[ok] SHA-256", 0.25, "verify"),
    ("[ok] Archive contents verified", 0.30, "verify"),
    ("Installing", 0.35, "prepare"),
    ("[ok] Found Codex", 0.40, "prepare"),
    ("Updating program files", 0.45, "prepare"),
    ("Installing program files", 0.45, "prepare"),
    ("Stopping the running watcher", 0.50, "watcher"),
    ("Closing the Dashboard", 0.53, "dashboard"),
    ("Copying the program files into place", 0.57, "files"),
    ("[ok] Bundled Python", 0.65, "plugin"),
    ("[ok] The program files are in place", 0.65, "plugin"),
    ("Registering the Codex plugin", 0.68, "plugin"),
    ("Setting up the watcher", 0.80, "setup"),
    ("Checking the installation", 0.92, "check"),
];

pub(super) fn counted(line: &str) -> Option<(&str, i32, i32)> {
    let (step, pair) = line.trim().strip_prefix("progress: ")?.split_once(' ')?;
    if step.is_empty() || !step.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        return None;
    }
    let (done, total) = pair.split_once('/')?;
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<i32>().ok())
            .flatten()
    };
    let (done, total) = (number(done)?, number(total)?);
    (done <= total && total > 0).then_some((step, done, total))
}
struct Mark {
    row: Id,
    dot: Id,
    name: Id,
    key: &'static str,
}
struct Panel {
    frame: Frame,
    current: Id,
    marks: Vec<Mark>,
    toggle: Id,
    well: Id,
    busy: Id,
    shown: usize,
    last: Option<&'static str>,
}
#[derive(Default)]
pub(super) struct Run {
    pub log: String,
    pub at: f64,
    reached: f64,
    under: Vec<&'static str>,
    hidden: bool,
    panel: Option<Panel>,
}
fn blocked(line: &str) -> Option<&str> {
    let rest = line
        .trim()
        .strip_prefix("[x]  A security program on this PC")?
        .split_once("stopped or removed ")?
        .1;
    let lower = rest.to_ascii_lowercase();
    let n = [".exe", ".dll"]
        .into_iter()
        .filter_map(|s| lower.find(s))
        .min()?;
    (n > 0).then_some(&rest[..n + 4])
}
impl Run {
    pub fn line(&mut self, line: &str) {
        if let Some((step, done, total)) = counted(line) {
            if self.under.last() == Some(&step) {
                let next = UPDATING
                    .iter()
                    .map(|x| x.1)
                    .find(|p| *p > self.reached)
                    .unwrap_or(1.);
                let share = f64::from(done) / f64::from(total);
                self.at = self
                    .at
                    .max((self.reached + (next - self.reached) * share).min(0.99));
            }
            return;
        }
        self.log.push_str(line);
        self.log.push_str("\r\n");
        if let Some(&(_, place, key)) = UPDATING.iter().find(|v| line.trim().starts_with(v.0))
            && place > self.reached
        {
            self.reached = place;
            self.at = self.at.max(place);
            if self.under.last() != Some(&key) {
                self.under.push(key)
            }
        }
    }
    fn finish(&mut self, d: &mut Dialog, w: &Words<'_>, code: i32, version: &str) {
        let title = words::headline(w, code, version);
        add(
            &mut d.tree,
            d.body,
            Style::default(),
            Label::new(title, Role::Title, Token::Ink),
        );
        let heard = |prefix: &str| self.log.lines().any(|s| s.trim().starts_with(prefix));
        let mut notes = vec![];
        if code == 0 {
            label(
                &mut d.tree,
                d.body,
                &w.field("installer.done.exit_code", "code", 0),
                Token::Secondary,
            );
            if heard("The watcher could not be confirmed running") {
                notes.push(w.s("installer.done.unconfirmed"));
            }
            if heard("The watcher was not running before this ") {
                notes.push(w.s("installer.done.left_stopped"));
            } else if heard("The watcher had ended unexpectedly before this ") {
                notes.push(w.s("installer.done.started_again"));
            }
            if heard("The previous version of the watcher was asked to stop") {
                notes.push(w.s("installer.done.previous_running"));
            }
        } else {
            self.hidden = false;
            if code == 14 {
                label(
                    &mut d.tree,
                    d.body,
                    &w.s("installer.done.edition_kept"),
                    Token::Ink,
                );
            }
            if (40..=46).contains(&code) {
                label(
                    &mut d.tree,
                    d.body,
                    &w.s("installer.done.setup_stopped"),
                    Token::Ink,
                );
            }
            if let Some(file) = self.log.lines().find_map(blocked) {
                notes.push(w.field("installer.done.blocked", "file", file));
            }
        }
        if heard("[!]  The desktop shortcut could not be changed") {
            notes.push(w.s("installer.done.desktop_failed"));
        }
        if heard("[!]  Another shortcut with the same name is on the Desktop") {
            notes.push(w.s("installer.done.desktop_taken"));
        }
        for note in notes {
            add(&mut d.tree, d.body, Style::default(), Callout::new(note));
        }
        if code != 0 && code != -2 {
            label(
                &mut d.tree,
                d.body,
                &w.s("installer.done.read_log"),
                Token::Secondary,
            );
        }
    }
    pub fn build(
        &mut self,
        w: &Words<'_>,
        setter: &Typesetter,
        m: Measuring<'_>,
        room: Room,
        skin: &Skin,
        done: Option<(i32, &str)>,
    ) -> Drawn<Dialog> {
        let (mut d, frame) = Frame::new(
            setter,
            m,
            room,
            skin,
            "Codex Auto Resume",
            w.locale,
            (600., 600.),
        )?;
        let mut marks = vec![];
        let mut current = d.title;
        if let Some((code, version)) = done {
            self.finish(&mut d, w, code, version);
            let key = if code == 0 {
                "installer.done.open"
            } else {
                "installer.finish"
            };
            d.accept = Some(button(
                &mut d.tree,
                frame.footer,
                &w.s(key),
                Weight::Primary,
            ));
            d.default = d.accept;
        } else {
            let title = w.s("installer.progress.another");
            add(
                &mut d.tree,
                d.body,
                Style::default(),
                Label::new(&title, Role::Title, Token::Ink),
            );
            d.tree.add(d.body, Style::default().least(0., 8.), None);
            current = add(
                &mut d.tree,
                d.body,
                Style::default(),
                Label::new(w.s("installer.step.starting"), Role::Body, Token::Ink),
            );
            d.tree.add(d.body, Style::default().least(0., 10.), None);
            d.progress = Some(add(
                &mut d.tree,
                d.body,
                Style::default().least(0., 10.),
                Spoken(Progress::new(title)),
            ));
            for &(_, _, key) in UPDATING {
                if marks.iter().any(|r: &Mark| r.key == key) {
                    continue;
                }
                let row = d
                    .tree
                    .add(
                        d.body,
                        row().pad(Edges {
                            top: if marks.is_empty() { 12. } else { 4. },
                            ..Edges::default()
                        }),
                        None,
                    )
                    .unwrap();
                let dot = add(
                    &mut d.tree,
                    row,
                    Style::default(),
                    Spoken(Step::new(w.s("installer.progress.todo"), "", Stage::Todo)),
                );
                let name = add(
                    &mut d.tree,
                    row,
                    Style::default().grow(1),
                    Label::new(
                        w.s(&format!("installer.steps.{key}")),
                        Role::Body,
                        Token::Secondary,
                    ),
                );
                marks.push(Mark {
                    row,
                    dot,
                    name,
                    key,
                });
            }
        }
        let line = d
            .tree
            .add(
                d.body,
                row().pad(Edges {
                    top: 12.,
                    bottom: 6.,
                    ..Edges::default()
                }),
                None,
            )
            .unwrap();
        let toggle = add(
            &mut d.tree,
            line,
            Style::default(),
            Spoken(Link::new(w.s(self.toggle()))),
        );
        let mut editor = Editor::new(Field::new(Kind::Log, w.s("installer.log.name")));
        editor.append(&self.log);
        let well = add(&mut d.tree, d.body, Style::default().grow(1), editor);
        d.tree.show(well, !self.hidden);
        let busy = add(
            &mut d.tree,
            d.body,
            Style::default(),
            Label::new(w.s("installer.progress.busy"), Role::Body, Token::Secondary),
        );
        d.tree.show(busy, false);
        let start = d.accept.unwrap_or(toggle);
        frame.ready(&mut d, start);
        self.panel = Some(Panel {
            frame,
            current,
            marks,
            toggle,
            well,
            busy,
            shown: self.log.len(),
            last: None,
        });
        Ok(d)
    }
    fn toggle(&self) -> &'static str {
        if self.hidden {
            "installer.log.show"
        } else {
            "installer.log.hide"
        }
    }
    pub fn turn(&mut self, t: &mut Turn<'_>, locale: &str) {
        let d = &mut t.dialog;
        let s = |key: &str| word(locale, key);
        let pressed = t.click == Some(self.panel.as_ref().unwrap().toggle);
        self.hidden ^= pressed;
        let key = self.toggle();
        let p = self.panel.as_mut().unwrap();
        if pressed {
            d.tree
                .change::<Spoken<Link>>(p.toggle, |x| x.0.set_text(&s(key)));
            d.tree.show(p.well, !self.hidden);
        }
        if d.progress.is_some() {
            if matches!(t.event, Some(car_platform::ui::window::Event::Close))
                || t.click == Some(d.close)
            {
                d.tree.show(p.busy, true);
            }
            t.progress = Some(self.at);
            if p.shown != self.log.len() {
                d.tree.change::<Editor>(p.well, |e| {
                    e.append(&self.log[p.shown..]);
                    Some(Change::Look)
                });
                p.shown = self.log.len();
            }
            if p.last != self.under.last().copied() {
                p.last = self.under.last().copied();
                set(
                    &mut d.tree,
                    p.current,
                    &s(&format!("installer.step.{}", p.last.unwrap())),
                );
                let mut passed = true;
                for mark in &p.marks {
                    let now = p.last == Some(mark.key);
                    if now {
                        passed = false
                    }
                    let done = passed && self.under.contains(&mark.key);
                    d.tree.show(mark.row, !passed || done);
                    let (status, stage) = if done {
                        ("done", Stage::Done)
                    } else if now {
                        ("now", Stage::Now)
                    } else {
                        ("todo", Stage::Todo)
                    };
                    d.tree.change::<Spoken<Step>>(mark.dot, |x| {
                        x.0.set(&s(&format!("installer.progress.{status}")), stage)
                    });
                    d.tree.change::<Label>(mark.name, |l| {
                        *l = Label::new(
                            s(&format!("installer.steps.{}", mark.key)),
                            if now { Role::Name } else { Role::Body },
                            if now { Token::Ink } else { Token::Secondary },
                        );
                        Some(Change::Look)
                    });
                }
            }
        }
        p.frame.layout(d);
    }
}
