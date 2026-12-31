//! The close signal belongs to one home. Only a silent window gets a
//! normal close request. A window with unsaved changes is never forced.
use super::grammar;
use super::protocol::{PAGES, file, name};
use super::*;
use crate::event::{Event, Output};
use crate::output::{Line, Message as M};
use car_platform::deployment::{Folder, Kind};
use car_platform::spawn::{Spawn, SystemStarter};
use car_platform::sync::UpdateSignal;
use std::time::Duration;

/// A snapshot by itself does not authorize a close. The adapter checks the
/// path and creation time again on the live process.
pub struct Window {
    pub who: Identity,
    image: String,
}
pub trait Desktop {
    type Signal;
    fn signal(&self, event: &str) -> Option<Self::Signal>;
    fn close(&self, window: &Window, read_page: bool) -> Option<Option<usize>>;
    fn open(&self, start: &Spawn) -> bool;
}
impl Desktop for System {
    type Signal = UpdateSignal;
    fn signal(&self, event: &str) -> Option<UpdateSignal> {
        UpdateSignal::raise(event)
    }
    fn close(&self, w: &Window, read: bool) -> Option<Option<usize>> {
        car_platform::deployment::close_dashboard(w.who.pid, w.who.created, &w.image, read)
    }
    fn open(&self, start: &Spawn) -> bool {
        SystemStarter
            .start_inheriting_nothing(start, cfg!(test))
            .is_ok()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Update,
    Removal,
}

/// A note that was there before the windows were asked and could not be cleared: its name and its time. What Windows says
/// of when a note was written is told from nothing else, since the clock may be set back while a window closes.
type Older = (String, u64);
type Unresolved<'a> = (&'a Installation<'a>, Vec<(Identity, Option<usize>)>);
#[derive(Default)]
pub struct Closed<'a> {
    pub unsaved: usize,
    pub stuck: usize,
    pub messages: Vec<Line>,
    again: Option<(&'a Folder, Vec<Older>)>,
    fallback: Vec<Option<usize>>,
    unresolved: Option<Unresolved<'a>>,
}

fn leaf(folder: &Folder, pid: u32, unsaved: bool) -> bool {
    matches!(
        folder.inspect(&Path::new("config").join(file(unsaved, pid))),
        Ok(Some(Kind::File(_)))
    )
}
fn answered(folder: &Folder, pid: u32) -> bool {
    leaf(folder, pid, false) || leaf(folder, pid, true)
}

/// Best effort, as in the script. Never follow a linked config or note.
type Reader<'a> = dyn FnMut(&str, Vec<u8>, u64, bool) + 'a;
fn notes(folder: &Folder, unsaved: bool, mut read: Option<&mut Reader<'_>>) {
    let dir = Path::new("config");
    let stem = if unsaved {
        "update-unsaved-"
    } else {
        "reopen-after-update-"
    };
    let mut left = MAX_PROGRAMS;
    let _ = folder.visit(Some(dir), |entry| {
        let path = dir.join(entry);
        let generated = entry
            .strip_prefix(stem)
            .and_then(|s| s.strip_suffix(".txt"))
            .and_then(|s| s.parse::<u32>().ok())
            .is_some_and(|pid| pid > 0 && file(unsaved, pid) == entry);
        if generated
            && matches!(folder.visible_file(&path), Ok(true))
            && let Ok(Some((bytes, stamp))) = folder.record(&path, 32768)
            && (unsaved || grammar::fresh(entry, &bytes).is_some())
        {
            let gone = folder.retire(&path).is_ok();
            if let Some(f) = read.as_mut() {
                f(entry, bytes, stamp, gone);
            }
        }
        left -= 1;
        Ok(left > 0)
    });
}

impl Installation<'_> {
    fn dashboards(&self) -> Answer<Vec<Row>> {
        let scan = self.scan()?;
        Ok(scan
            .rows
            .into_iter()
            .filter(|r| {
                r.dashboard() && r.owned && Some(r.pid) != scan.starter && r.pid != scan.installer
            })
            .collect())
    }

    fn wait_windows(&self, folder: &Folder, reply: bool) -> Answer<()> {
        let ticks = if reply { 40 } else { 80 };
        let deadline = self
            .clock
            .now()
            .saturating_add(Duration::from_millis(250 * ticks));
        for _ in 0..ticks {
            if self.clock.now() >= deadline {
                break;
            }
            let windows = self.dashboards()?;
            if windows.iter().all(|r| {
                if reply {
                    answered(folder, r.pid)
                } else {
                    leaf(folder, r.pid, true)
                }
            }) {
                break;
            }
            self.clock.pause(Duration::from_millis(250));
        }
        Ok(())
    }

    pub fn close_dashboards<'a>(
        &'a self,
        folder: &'a Folder,
        desk: &impl Desktop,
        why: Purpose,
        out: &mut dyn Output,
    ) -> Answer<Closed<'a>> {
        self.proof.check(folder)?;
        let update = why == Purpose::Update;
        let mut report = Closed::default();
        if update {
            notes(folder, false, None);
        }
        if self.dashboards()?.is_empty() {
            return Ok(report);
        }
        let _ = out.emit(Event::Line(
            if update {
                M::CloseForUpdate
            } else {
                M::CloseForRemoval
            }
            .line(),
        ));
        if !self.dashboards()?.is_empty() {
            notes(folder, true, None);
            if update {
                let mut older = Vec::new();
                notes(
                    folder,
                    false,
                    Some(&mut |name, _, stamp, gone| {
                        if !gone {
                            older.push((name.to_owned(), stamp));
                        }
                    }),
                );
                report.again = Some((folder, older));
            }
            let root = folder.path().to_str().ok_or(Unreadable::Invalid)?;
            let first = name(root);
            let second = name(&self.proof.root);
            let a = desk.signal(&first);
            let b = if first != second {
                desk.signal(&second)
            } else {
                None
            };
            let mut fallback = Vec::new();
            let waited = (|| -> Answer<()> {
                self.wait_windows(folder, true)?;
                for row in self.dashboards()? {
                    if answered(folder, row.pid) {
                        continue;
                    }
                    let Ok(who) = row.identity() else { continue };
                    let read = update
                        && row.image.as_deref().is_some_and(|path| {
                            path == car_platform::paths::normcase(&format!(
                                r"{}\{DASHBOARD}",
                                self.proof.root
                            ))
                        });
                    let window = Window {
                        who,
                        image: row.displayed,
                    };
                    if let Some(page) = desk.close(&window, read) {
                        fallback.push((who, page));
                    }
                }
                self.wait_windows(folder, false)
            })();
            drop((a, b));
            // Keep the reopen obligation even if a later enumeration fails.
            let still = waited
                .and_then(|_| self.dashboards())
                .or_else(|_| self.dashboards());
            match still {
                Ok(still) => {
                    report.unsaved = still.iter().filter(|r| leaf(folder, r.pid, true)).count();
                    report.stuck = still.len() - report.unsaved;
                    report.fallback = fallback
                        .into_iter()
                        .filter(|(who, _)| {
                            !still.iter().any(|r| {
                                r.pid == who.pid
                                    && r.created.is_none_or(|birth| birth == who.created)
                            })
                        })
                        .map(|(_, page)| page)
                        .collect();
                }
                Err(_) => {
                    report.stuck = 1;
                    report.unresolved = Some((self, fallback));
                }
            }
            notes(folder, true, None);
        }
        if !update {
            notes(folder, false, None);
        } else {
            if !report.fallback.is_empty() {
                report.messages.push(M::LegacyClosed.line());
            }
            if report.unsaved != 0 {
                report.messages.push(M::Unsaved.line());
            }
            if report.stuck != 0 {
                report.messages.push(M::CloseFailed.line());
            }
        }
        if report.unsaved + report.stuck == 0 {
            report.messages.push(M::Closed.line());
        }
        Ok(report)
    }
}

/// The windows closed for an update, each with the words it opens again on.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reopen(Vec<Vec<String>>);
impl Reopen {
    pub(crate) fn open(self, folder: &Folder, desk: &impl Desktop, updated: bool) -> Vec<Line> {
        let mut lines = Vec::new();
        for args in self.0 {
            if !matches!(
                folder.inspect(Path::new(DASHBOARD)),
                Ok(Some(Kind::File(_)))
            ) {
                break;
            }
            let path = folder.path().join(DASHBOARD);
            let Some(exe) = path.to_str() else { break };
            let start =
                Spawn::new(std::iter::once(exe.to_owned()).chain(args)).with_cwd(folder.path());
            let msg = if !desk.open(&start) {
                M::OpenFailed
            } else if updated {
                M::ReopenedNew
            } else {
                M::Reopened
            };
            lines.push(msg.line());
        }
        lines
    }
}

impl Closed<'_> {
    /// Take the obligation over in memory. The notes go as they are read, so that
    /// neither a later start nor a later update can use one again.
    pub fn owe(&mut self) -> Option<Reopen> {
        let (folder, older) = self.again.take()?;
        let mut starts = Vec::new();
        notes(
            folder,
            false,
            Some(&mut |name, bytes, stamp, _| {
                if !older.iter().any(|(n, s)| n == name && *s == stamp)
                    && let Some(args) = grammar::fresh(name, &bytes)
                {
                    starts.push(args);
                }
            }),
        );
        if let Some((site, waiting)) = self.unresolved.take()
            && let Ok(still) = site.dashboards()
        {
            for (who, page) in waiting {
                if !still
                    .iter()
                    .any(|r| r.pid == who.pid && r.created.is_none_or(|birth| birth == who.created))
                {
                    self.fallback.push(page);
                }
            }
        }
        starts.extend(self.fallback.drain(..).map(|page| {
            page.filter(|&i| i < PAGES.len())
                .map(|i| format!("--page={}", PAGES[i]))
                .into_iter()
                .collect()
        }));
        (!starts.is_empty()).then_some(Reopen(starts))
    }

    /// On rollback as well as on success, once.
    pub fn reopen(&mut self, desk: &impl Desktop, updated: bool) -> Vec<Line> {
        let folder = self.again.as_ref().map(|(folder, _)| *folder);
        match (folder, self.owe()) {
            (Some(folder), Some(owed)) => owed.open(folder, desk, updated),
            _ => Vec::new(),
        }
    }
}
