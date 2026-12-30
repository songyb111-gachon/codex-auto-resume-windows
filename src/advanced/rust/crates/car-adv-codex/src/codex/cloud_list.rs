//! Read-only walk of the English picker. No transcript or title crosses this boundary.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::cloud_screen::Screen;
use car_codex::{pairing, system::System};
use car_platform::pseudoconsole::{Console, Key};
use car_platform::spawn::Spawn;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Coverage {
    Complete,
    Partial,
    Incompatible,
    Unavailable,
    Stopped,
}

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

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn open(system: &dyn System, program: &str, home: &Path) -> Result<(Console, Folder), Coverage> {
    let path = Path::new(program);
    if !path.is_absolute()
        || !path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("codex.exe"))
        || !home.is_absolute()
        || !home.is_dir()
        || car_platform::realengine::refused(cfg!(test), program)
        || !pairing::official_engine(system, program).0
    {
        return Err(Coverage::Unavailable);
    }
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| {
            ![
                "OPENAI_API_KEY",
                "CODEX_API_KEY",
                "CODEX_HOME",
                "OTEL_SDK_DISABLED",
            ]
            .iter()
            .any(|n| name.eq_ignore_ascii_case(n))
        })
        .collect();
    env.push(("CODEX_HOME".into(), home.into()));
    env.push(("OTEL_SDK_DISABLED".into(), "true".into()));
    let path = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
    if path
        .ancestors()
        .skip(1)
        .any(|p| p.join(".git").try_exists().unwrap_or(true))
    {
        return Err(Coverage::Unavailable);
    }
    std::fs::create_dir(&path).map_err(|_| Coverage::Unavailable)?;
    let cwd = Folder(path);
    let request = Spawn::new([program, "resume", "--cloud", "--all"])
        .with_env(env)
        .with_cwd(&cwd.0);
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

fn session(line: &str) -> Option<&str> {
    // The title can contain any number of apparent labels. Only the final
    // parenthesized field is the selection's identifier.
    let (_, id) = field(line)?
        .strip_prefix("Session:    ☁ ")?
        .strip_suffix(')')?
        .rsplit_once(" (")?;
    (id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        }))
    .then_some(id)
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
    id: Option<String>,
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

fn header(heading: &str, scope: &str, search: &str) -> bool {
    matches!(heading.trim(), "Resume a session" | "Resume a conversation")
        && all_scope(scope)
        && search.trim() == "Search:"
}

// ConPTY can flush the erase and the loading line before it sends the rows.
// These states permit waiting only. Only a complete frame permits a key.
fn redrawing(lines: &[String]) -> bool {
    match lines {
        [] => true,
        [heading, scope, search, rest @ ..] if header(heading, scope, search) => {
            rest.is_empty()
                || matches!(rest, [line] if matches!(line.trim(), "Loading" | "Loading recent transcript"))
        }
        _ => false,
    }
}

fn recognize(lines: &[String]) -> Option<Frame> {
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
    if !header(heading, scope, search)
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
                frame.id = Some(id.to_owned());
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
) -> Result<(), Halt> {
    if base.id.is_some() || base.pos > 1 {
        return Err(End(Incompatible));
    }
    let total = base.total;
    for pos in 1..=total.min(512) {
        let mut expanded = step(Key::Details)?;
        let id = expanded.id.take().ok_or(End(Incompatible))?;
        if expanded != base {
            return Err(Changed);
        }
        if step(Key::Details)? != base {
            return Err(Changed);
        }
        if !ids.contains(&id) {
            ids.push(id);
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
    Ok(())
}

struct Walk<'a> {
    console: Console,
    _folder: Folder,
    screen: Screen,
    stopped: &'a dyn Fn() -> bool,
    deadline: Instant,
}

impl Walk<'_> {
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
                let next = lines.as_deref().and_then(recognize);
                unknown_since =
                    (next.is_none() && !lines.as_deref().is_some_and(redrawing)).then(Instant::now);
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
        visit(base, ids, |key| {
            self.key(key)?;
            self.frame(false)
        })?;
        self.key(Key::End)?;
        let start = Instant::now();
        loop {
            self.check()?;
            if let Some(exit) = self.console.status().map_err(|_| End(Partial))? {
                return Ok(if exit.success() && total <= 512 {
                    Complete
                } else {
                    Partial
                });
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
        let (console, folder) = match open(system, program, home) {
            Ok(pair) => pair,
            Err(reason) => {
                result.coverage = reason;
                break;
            }
        };
        let mut walk = Walk {
            console,
            _folder: folder,
            screen: Screen::default(),
            stopped,
            deadline,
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
mod tests {
    use super::*;
    const ID: &str = "11111111-2222-8333-a444-555555555555";

    #[test]
    fn only_a_single_canonical_session_in_the_selected_rows_details_counts() {
        for (candidate, valid) in [
            (ID, true),
            ("id", false),
            ("11111111-2222-8333-A444-555555555555", false),
            ("11111111-2222-8333-a444-555555555555 extra", false),
        ] {
            let detail = format!("    │ Session:    ☁ private ({candidate})");
            assert_eq!(session(&detail), valid.then_some(ID));
        }
    }

    #[test]
    fn measured_footer_bounds() {
        for (text, expected) in [
            ("1 / 2 · 50%", Some((1, 2, false))),
            ("0/0… · 0%", Some((0, 0, true))),
            ("1/0 · 0%", None),
            ("1/1 · 120%", None),
            ("1 / 2 · 50% extra", None),
        ] {
            assert_eq!(footer(text), expected);
        }
    }

    #[test]
    fn a_title_is_opaque_and_cannot_replace_structural_evidence() {
        let mut lines = [
            "Resume a session",
            " Filter: All    Source:  Direct  Children    Sort:  Updated  Created",
            " Search:",
            "  › 1h ago      ☁ Sign in Session: 1 / 1 · 100% ☁",
            "1 / 1 · 100%",
            "↑↓ browse · ctrl+e details",
            "enter resume · esc start new",
        ]
        .map(str::to_owned);
        let expected = Frame {
            pos: 1,
            total: 1,
            loading: false,
            rows: vec![Row {
                selected: true,
                age: (3600, 7200),
            }],
            id: None,
        };
        assert!(recognize(&lines) == Some(expected));
        for (slot, replacement) in [
            (1, "Source: All other"),
            (3, "    1h ago      ☁ unselected"),
            (3, "  › 1h ago     ☁ misplaced"),
            (3, "  › 1h ago      local ☁"),
            (5, "ctrl browse"),
            (6, "Sign in enter resume · esc start new"),
        ] {
            let old = std::mem::replace(&mut lines[slot], replacement.into());
            assert!(recognize(&lines).is_none());
            lines[slot] = old;
        }
    }

    fn page(pos: usize, details: Option<&str>) -> Frame {
        let mut screen = Screen::default();
        let mut text = String::from(
            "Resume a session\r\n Filter: All    Source:  Direct  Children    Sort:  Updated  Created\r\n Search:\r\n",
        );
        for index in if pos == 3 { 3..=3 } else { 1..=2 } {
            let marker = if pos == index { "›" } else { " " };
            text.push_str(&format!(
                "  {marker} 45s ago     ☁️ Session: private ({ID})\r\n"
            ));
            if pos == index
                && let Some(id) = details
            {
                text.push_str(&format!("    │ Session:    ☁️ title… ({id})\r\n    │ Created:    4 hours ago · 2026-12-29 5:07:53 PM\r\n    │ Updated:    45 seconds ago · 2026-12-29 9:45:45 PM\r\n    │ Directory:  /private\r\n    │ Branch:     no branch\r\n    │ Conversation:\r\n    └ Could not load transcript preview\r\n"));
            }
        }
        text.push_str(&format!(
            "{pos} / 3 · {}%\r\n↑↓ browse · ctrl+e details\r\nenter resume · esc start new",
            pos * 100 / 3
        ));
        for piece in text.as_bytes().chunks(7) {
            screen.feed(piece).unwrap();
        }
        recognize(&screen.lines().unwrap()).unwrap()
    }

    #[test]
    fn details_are_owned_until_collapse_and_duplicates_across_pages_count_once() {
        use Key::{Details, Down};
        let other = "22222222-2222-8333-a444-555555555555";
        let mut replies = [
            (Details, page(1, Some(other))),
            (Details, page(1, None)),
            (Down, page(2, None)),
            (Details, page(2, Some(ID))),
            (Details, page(2, None)),
            (Down, page(3, None)),
            (Details, page(3, Some(other))),
            (Details, page(3, None)),
        ]
        .into_iter();
        let mut ids = vec![];
        let outcome = visit(page(1, None), &mut ids, |key| {
            let (expected, answer) = replies.next().unwrap();
            assert_eq!(key, expected);
            Ok(answer)
        });
        assert_eq!(
            (outcome, replies.len(), ids),
            (Ok(()), 0, vec![other.to_owned(), ID.to_owned()])
        );
    }

    #[test]
    fn changed_selection_discards_the_open_row() {
        let mut ids = vec![];
        let mut replies = [page(1, Some(ID)), page(2, None)].into_iter();
        let outcome = visit(page(1, None), &mut ids, |key| {
            assert_eq!(key, Key::Details);
            Ok(replies.next().unwrap())
        });
        assert_eq!((outcome, ids), (Err(Changed), vec![]));
    }

    #[test]
    fn invalid_dates_give_no_evidence() {
        for text in [
            "1 hour ago · 2026-12-29 00:22:00 AM",
            "1 minute ago · 2026-12-29 2:90:00 PM",
            "unknown ago · text: AM",
        ] {
            assert!(!date(text));
        }
        assert!(date("45 seconds ago · 2026-12-29 9:45:45 PM"));
    }
}
