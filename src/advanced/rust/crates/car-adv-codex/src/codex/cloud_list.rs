//! Read-only walk of the English picker. No transcript or title crosses this boundary.
use std::path::Path;
use std::time::{Duration, Instant};

use super::cloud_screen::{Screen, reaches_edge};
use super::cloud_start::{Folder, prepare};
use car_codex::{pairing, system::System};
use car_platform::pseudoconsole::{Console, Key};
use car_platform::spawn::Spawn;

mod confirm;
pub use confirm::{Confirmed, confirm};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Coverage {
    Complete,
    Partial,
    Incompatible,
    Unavailable,
    Stopped,
}

/// Candidates. [`confirm`] is the second source an id needs before anything is sent to it.
#[derive(PartialEq, Eq)]
pub struct Census {
    pub ids: Vec<String>,
    pub coverage: Coverage,
}

impl std::fmt::Debug for Census {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Census")
            .field("count", &self.ids.len())
            .field("coverage", &self.coverage)
            .finish()
    }
}

fn open(system: &dyn System, program: &str, home: &Path) -> Result<(Console, Folder), Coverage> {
    let (env, cwd) = prepare(system, program, home).ok_or(Coverage::Unavailable)?;
    let request = Spawn::new([program, "resume", "--cloud", "--all"])
        .with_env(env)
        .with_cwd(cwd.path());
    let console = Console::start(request, |s| pairing::start_engine(system, s, cfg!(test)))
        .map_err(|_| Coverage::Unavailable)?;
    Ok((console, cwd))
}

fn number(text: &str) -> Option<usize> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn footer(text: &str) -> Option<(usize, usize, bool)> {
    let (count, percent) = text.trim().strip_suffix('%')?.split_once(" · ")?;
    let (pos, total) = count.split_once('/')?;
    let loading = total.ends_with('…');
    let pos = number(pos.trim_end())?;
    let total = number(total.strip_suffix('…').unwrap_or(total).trim_start())?;
    (pos <= total && (pos == 0) == (total == 0) && number(percent)? <= 100)
        .then_some((pos, total, loading))
}

fn field(line: &str) -> Option<&str> {
    line.strip_prefix("    ")?
        .strip_prefix(['│', '└'])?
        .strip_prefix(' ')
}

pub(super) fn canonical(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

/// What an open row says of its own conversation.
#[derive(Debug, PartialEq, Eq)]
enum Named {
    Id(String),
    /// The line fills the screen, so its end may be the title's and the id may be lost behind the edge.
    Cut,
}

fn session(line: &str) -> Option<Named> {
    // The title can contain any number of apparent labels. Only the final
    // parenthesized field is the selection's identifier.
    let text = field(line)?.strip_prefix("Session:    ☁ ")?;
    if reaches_edge(line) {
        return Some(Named::Cut);
    }
    let (_, id) = text.strip_suffix(')')?.rsplit_once(" (")?;
    canonical(id).then(|| Named::Id(id.to_owned()))
}

#[derive(PartialEq, Eq)]
struct Row {
    selected: bool,
    age: (usize, usize),
}

fn row(text: &str) -> Option<Row> {
    let (prefix, _) = text.strip_prefix("  ")?.split_once("☁ ")?;
    let selected = prefix.starts_with("› ");
    if !selected && !prefix.starts_with("  ") {
        return None;
    }
    let column = prefix.chars().count();
    if column != 14 {
        return None;
    }
    let age = prefix
        .strip_prefix("› ")
        .unwrap_or(prefix)
        .trim()
        .strip_suffix(" ago")?;
    let (digits, unit) = age.split_at_checked(age.len().checked_sub(1)?)?;
    let seconds = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        "w" => 604800,
        _ => return None,
    };
    let start = number(digits)?.checked_mul(seconds)?;
    Some(Row {
        selected,
        age: (start, start.checked_add(seconds)?),
    })
}

#[derive(PartialEq, Eq)]
struct Frame {
    pos: usize,
    total: usize,
    loading: bool,
    rows: Vec<Row>,
    id: Option<Named>,
}

fn date(text: &str) -> bool {
    let Some((relative, absolute)) = text.split_once(" ago · ") else {
        return false;
    };
    let Some((amount, unit)) = relative.split_once(' ') else {
        return false;
    };
    if number(amount).is_none()
        || !matches!(
            unit.strip_suffix('s').unwrap_or(unit),
            "second" | "minute" | "hour" | "day" | "week" | "month" | "year"
        )
    {
        return false;
    }
    let Some((day, clock)) = absolute
        .strip_suffix(" AM")
        .or_else(|| absolute.strip_suffix(" PM"))
        .and_then(|s| s.rsplit_once(' '))
    else {
        return false;
    };
    let (Some((year, rest)), Some((hour, rest_time))) =
        (day.split_once('-'), clock.split_once(':'))
    else {
        return false;
    };
    let (Some((month, day)), Some((minute, second))) =
        (rest.split_once('-'), rest_time.split_once(':'))
    else {
        return false;
    };
    year.len() == 4
        && matches!(number(year), Some(2000..=9999))
        && month.len() == 2
        && matches!(number(month), Some(1..=12))
        && day.len() == 2
        && matches!(number(day), Some(1..=31))
        && matches!(number(hour), Some(1..=12))
        && [minute, second]
            .iter()
            .all(|part| part.len() == 2 && matches!(number(part), Some(0..=59)))
}

// Only word lengths survived the measurement for the column labels
// around the scope. Match their positions without retaining the text.
fn all_scope(line: &str) -> bool {
    let mut parts = line.split_whitespace();
    for (slot, length) in [6, 6, 4].into_iter().enumerate() {
        let Some(label) = parts.next().and_then(|s| s.strip_suffix(':')) else {
            return false;
        };
        if label.len() != length || !label.bytes().all(|b| b.is_ascii_alphabetic()) {
            return false;
        }
        if slot == 0 {
            if parts.next() != Some("All") {
                return false;
            }
        } else {
            for width in if length == 4 { [7, 7] } else { [6, 8] } {
                if !parts
                    .next()
                    .is_some_and(|s| s.len() == width && s.bytes().all(|b| b.is_ascii_alphabetic()))
                {
                    return false;
                }
            }
        }
    }
    parts.next().is_none()
}

fn header(heading: &str, scope: &str) -> bool {
    matches!(heading.trim(), "Resume a session" | "Resume a conversation") && all_scope(scope)
}

/// What stands in the search field.
fn searched(line: &str) -> Option<&str> {
    line.trim().strip_prefix("Search:").map(str::trim_start)
}

// ConPTY can flush the erase and the loading line before it sends the rows.
// These states permit waiting only. Only a complete frame permits a key.
fn redrawing(lines: &[String], query: &str) -> bool {
    match lines {
        [] => true,
        [heading, scope, search, rest @ ..] if header(heading, scope) => {
            let Some(typed) = searched(search) else {
                return false;
            };
            // An id on its way into the search field.
            if typed != query {
                return query.starts_with(typed);
            }
            rest.is_empty()
                || matches!(rest, [line] if matches!(line.trim(), "Loading" | "Loading recent transcript"))
        }
        _ => false,
    }
}

fn recognize(lines: &[String], query: &str) -> Option<Frame> {
    let [
        heading,
        scope,
        search,
        body @ ..,
        count,
        navigation,
        actions,
    ] = lines
    else {
        return None;
    };
    if !header(heading, scope)
        || searched(search) != Some(query)
        || navigation.trim() != "↑↓ browse · ctrl+e details"
        || actions.trim() != "enter resume · esc start new"
    {
        return None;
    }
    let (pos, total, loading) = footer(count)?;
    let mut frame = Frame {
        pos,
        total,
        loading,
        rows: Vec::new(),
        id: None,
    };
    if total == 0 {
        return matches!(body, [line] if (loading && line.trim()=="Loading") || (!loading && line.trim()=="No sessions")).then_some(frame);
    }
    let mut selected = None;
    let mut lines = body.iter().peekable();
    while let Some(line) = lines.next() {
        let item = row(line)?;
        if item.selected {
            if selected.replace(frame.rows.len()).is_some() {
                return None;
            }
            if lines.peek().is_some_and(|s| field(s).is_some()) {
                let id = session(lines.next()?)?;
                for label in ["Created:", "Updated:"] {
                    if !date(field(lines.next()?)?.strip_prefix(label)?.trim()) {
                        return None;
                    }
                }
                field(lines.next()?)?.strip_prefix("Directory:")?;
                field(lines.next()?)?.strip_prefix("Branch:")?;
                if field(lines.next()?)? != "Conversation:" {
                    return None;
                }
                if lines.peek().is_some_and(|line| field(line).is_some())
                    && !matches!(
                        field(lines.next()?)?,
                        "Could not load transcript preview"
                            | "No transcript preview available"
                            | "Loading recent transcript"
                    )
                {
                    return None;
                }
                frame.id = Some(id);
            }
        }
        frame.rows.push(item);
    }
    let index = selected?;
    (index < pos && frame.rows.len() - index <= total - pos + 1).then_some(frame)
}

#[derive(Debug, PartialEq, Eq)]
enum Halt {
    Changed,
    End(Coverage),
}
use Coverage::{Complete, Incompatible, Partial, Stopped, Unavailable};
use Halt::{Changed, End};

fn visit(
    mut base: Frame,
    ids: &mut Vec<String>,
    mut step: impl FnMut(Key) -> Result<Frame, Halt>,
) -> Result<bool, Halt> {
    if base.id.is_some() || base.pos > 1 {
        return Err(End(Incompatible));
    }
    let total = base.total;
    let mut every = true;
    for pos in 1..=total.min(512) {
        let mut expanded = step(Key::Details)?;
        let id = expanded.id.take().ok_or(End(Incompatible))?;
        if expanded != base {
            return Err(Changed);
        }
        if step(Key::Details)? != base {
            return Err(Changed);
        }
        match id {
            Named::Id(id) if !ids.contains(&id) => ids.push(id),
            Named::Id(_) => {}
            Named::Cut => every = false,
        }
        if pos == total || pos == 512 {
            break;
        }
        let next = step(Key::Down)?;
        if next == base {
            return Err(End(Partial));
        }
        if next.pos != pos + 1 || next.total != total || next.id.is_some() {
            return Err(Changed);
        }
        base = next;
    }
    Ok(every)
}

struct Walk<'a> {
    console: Console,
    _folder: Folder,
    screen: Screen,
    query: &'a str,
    stopped: &'a dyn Fn() -> bool,
    deadline: Instant,
}

impl<'a> Walk<'a> {
    fn open(
        system: &dyn System,
        program: &str,
        home: &Path,
        stopped: &'a dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Self, Coverage> {
        let (console, folder) = open(system, program, home)?;
        Ok(Walk {
            console,
            _folder: folder,
            screen: Screen::default(),
            query: "",
            stopped,
            deadline,
        })
    }

    fn check(&self) -> Result<(), Halt> {
        if (self.stopped)() {
            Err(End(Stopped))
        } else if Instant::now() >= self.deadline {
            Err(End(Partial))
        } else {
            Ok(())
        }
    }

    fn key(&mut self, key: Key) -> Result<(), Halt> {
        self.check()?;
        self.console.press(key).map_err(|_| End(Partial))
    }

    fn frame(&mut self, initial: bool) -> Result<Frame, Halt> {
        let mut buffer = [0; 16384];
        let mut current = None;
        let mut since = Instant::now();
        let mut dirty = false;
        let mut unknown_since = None;
        let start = since;
        let quiet = if initial {
            Duration::from_secs(4)
        } else {
            Duration::from_millis(45)
        };
        loop {
            self.check()?;
            if self
                .console
                .status()
                .map_err(|_| End(Unavailable))?
                .is_some()
            {
                return Err(End(Unavailable));
            }
            let n = self.console.poll(&mut buffer).map_err(|_| End(Partial))?;
            if n != 0 {
                self.screen
                    .feed(&buffer[..n])
                    .map_err(|_| End(Incompatible))?;
                dirty = true;
                continue;
            }
            if dirty {
                let lines = self.screen.lines();
                let next = lines
                    .as_deref()
                    .and_then(|lines| recognize(lines, self.query));
                unknown_since = (next.is_none()
                    && !lines
                        .as_deref()
                        .is_some_and(|lines| redrawing(lines, self.query)))
                .then(Instant::now);
                if current != next {
                    since = Instant::now();
                    current = next;
                }
                dirty = false;
            }
            if current.as_ref().is_some_and(|f: &Frame| !f.loading) && since.elapsed() >= quiet {
                return current.ok_or(End(Incompatible));
            }
            if unknown_since.is_some_and(|t| t.elapsed() >= Duration::from_millis(700)) {
                return Err(End(Incompatible));
            }
            if !initial && start.elapsed() >= Duration::from_secs(8) {
                return Err(End(Partial));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn run(&mut self, ids: &mut Vec<String>) -> Result<Coverage, Halt> {
        let base = self.frame(true)?;
        let total = base.total;
        let every = visit(base, ids, |key| {
            self.key(key)?;
            self.frame(false)
        })?;
        Ok(if self.leave()? && every && total <= 512 {
            Complete
        } else {
            Partial
        })
    }

    /// Whether the picker ended by itself and well.
    fn leave(&mut self) -> Result<bool, Halt> {
        self.key(Key::End)?;
        let start = Instant::now();
        loop {
            self.check()?;
            if let Some(exit) = self.console.status().map_err(|_| End(Partial))? {
                return Ok(exit.success());
            }
            if start.elapsed() >= Duration::from_secs(8) {
                return Err(End(Partial));
            }
            self.console
                .poll(&mut [0; 16384])
                .map_err(|_| End(Partial))?;
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

/// Caller owns scheduling and authorization. No attempt survives a change of scope.
pub fn scan(system: &dyn System, program: &str, home: &Path, stopped: &dyn Fn() -> bool) -> Census {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut result = Census {
        ids: Vec::new(),
        coverage: Partial,
    };
    for _ in 0..2 {
        if stopped() {
            result.coverage = Stopped;
            break;
        }
        let mut walk = match Walk::open(system, program, home, stopped, deadline) {
            Ok(walk) => walk,
            Err(reason) => {
                result.coverage = reason;
                break;
            }
        };
        match walk.run(&mut result.ids) {
            Ok(reason) | Err(End(reason)) => {
                result.coverage = reason;
                break;
            }
            Err(Changed) => result.ids.clear(),
        }
    }
    if !matches!(result.coverage, Complete | Partial) {
        result.ids.clear();
    }
    result
}

#[cfg(test)]
mod tests;
