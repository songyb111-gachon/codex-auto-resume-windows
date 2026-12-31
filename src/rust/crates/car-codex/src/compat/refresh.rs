//! The one fetch of the data there is: the script that runs for the Diagnostics button, and what it said.

use std::ffi::OsString;
use std::path::Path;

use car_config::winpath;
use car_machine::json::{Int, Map, Str, Value};
use car_machine::pytext::{decimal_value, is_space, strip};
use car_machine::vocab_gen::compat_model as words;
use car_platform::pwsh;

use super::facts::text;
use super::files::{REFRESH_EXIT, REFRESH_TIMEOUT_SECONDS};
use crate::errors::{Error, Result};

/// What the refresh's process gave: its exit code and its output, or why there is none.
pub enum Ran {
    Done {
        code: i64,
        stdout: Option<String>,
    },
    /// `subprocess.TimeoutExpired`.
    Timeout,
    /// `OSError`, `ValueError` or another `SubprocessError`.
    Failed,
}

/// Something that runs the refresh's PowerShell: the system, or a test's stand-in (`runner=`).
pub trait Runner {
    fn run(&self, argv: &[String], env: &[(OsString, OsString)], timeout: f64) -> Ran;
}

/// Windows itself: PowerShell with no window, its output read as UTF-8 with replacement.
pub struct SystemRunner;

impl Runner for SystemRunner {
    /// `subprocess.run(..., timeout=timeout)`: one bound for the output's end and the exit, as `communicate`
    /// gives it (transport's `run_to_end`), so a process PowerShell started that holds the pipe is a timeout.
    fn run(&self, argv: &[String], env: &[(OsString, OsString)], timeout: f64) -> Ran {
        let spawn = car_platform::spawn::Spawn::new(argv.to_vec())
            .with_env(env.to_vec())
            .with_streams(
                car_platform::spawn::Stream::Null,
                car_platform::spawn::Stream::Piped,
                car_platform::spawn::Stream::Null,
            );
        match crate::transport::run_to_end(&spawn, timeout) {
            Ok((code, bytes)) => Ran::Done {
                code,
                stdout: Some(crate::transport::decode(&bytes)),
            },
            Err(crate::transport::RunError::Timeout) => Ran::Timeout,
            Err(crate::transport::RunError::Os) => Ran::Failed,
        }
    }
}

/// `str.splitlines()`'s line ends.
fn line_end(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{0b}'
            | '\u{0c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

fn splitlines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if line_end(c) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// `str.isdigit()`: a decimal digit, or one of the 128 other digits Python counts (superscripts, circled ...).
fn is_python_digit(c: char) -> bool {
    const OTHER: [(u32, u32); 20] = [
        (0xB2, 0xB3),
        (0xB9, 0xB9),
        (0x1369, 0x1371),
        (0x19DA, 0x19DA),
        (0x2070, 0x2070),
        (0x2074, 0x2079),
        (0x2080, 0x2089),
        (0x2460, 0x2468),
        (0x2474, 0x247C),
        (0x2488, 0x2490),
        (0x24EA, 0x24EA),
        (0x24F5, 0x24FD),
        (0x24FF, 0x24FF),
        (0x2776, 0x277E),
        (0x2780, 0x2788),
        (0x278A, 0x2792),
        (0x10A40, 0x10A43),
        (0x10E60, 0x10E68),
        (0x11052, 0x1105A),
        (0x1F100, 0x1F10A),
    ];
    decimal_value(c).is_some()
        || OTHER
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&(c as u32)))
}

/// What a refresh came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refreshed {
    /// The data is of this number now, where the script said one.
    Refreshed(Option<Int>),
    Refused(Option<&'static str>),
    /// Any other end, by its word.
    Ended(&'static str),
}

impl Refreshed {
    pub fn to_value(&self) -> Value {
        let (word, sequence, reason) = match self {
            Refreshed::Refreshed(sequence) => ("refreshed", sequence.clone(), None),
            Refreshed::Refused(reason) => ("refused", None, *reason),
            Refreshed::Ended(word) => (*word, None, None),
        };
        let mut map = Map::new();
        map.insert(Str::lit("answer"), Value::lit(word));
        map.insert(
            Str::lit("sequence"),
            sequence.map_or(Value::Null, Value::Int),
        );
        map.insert(Str::lit("reason"), text(reason));
        Value::Object(map)
    }
}

/// `run_refresh(home, script=, timeout=, runner=)`: the one fetch there is, for the Diagnostics button. `Err` is the
/// ValueError `int()` raises for a sequence of digits that are not decimal (`²`), which the reference lets through.
pub fn run_refresh(
    home: &str,
    script: Option<&str>,
    project_root: &str,
    env: &[(OsString, OsString)],
    timeout: Option<f64>,
    runner: &dyn Runner,
) -> Result<Value> {
    Ok(run_refresh_typed(home, script, project_root, env, timeout, runner)?.to_value())
}

pub fn run_refresh_typed(
    home: &str,
    script: Option<&str>,
    project_root: &str,
    env: &[(OsString, OsString)],
    timeout: Option<f64>,
    runner: &dyn Runner,
) -> Result<Refreshed> {
    let failed = || Refreshed::Ended("failed");
    let script = match script.filter(|each| !each.is_empty()) {
        Some(script) => winpath::path_str(script),
        None => winpath::path_str(&winpath::join(
            &winpath::join(project_root, "scripts"),
            "bootstrap.ps1",
        )),
    };
    let lookup = |name: &str| {
        env.iter()
            .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_string_lossy().into_owned())
    };
    let root = lookup("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    // `Path(root) / ...`, as pathlib gives it back.
    let powershell = winpath::path_str(&pwsh::under(&root).to_string_lossy());
    if !Path::new(&script).is_file() || !Path::new(&powershell).is_file() {
        return Ok(Refreshed::Ended("incomplete"));
    }
    let mut environment: Vec<(OsString, OsString)> = Vec::new();
    for (name, value) in env {
        let key = OsString::from(name.to_string_lossy().to_uppercase());
        match environment.iter_mut().find(|(each, _)| *each == key) {
            Some(slot) => slot.1 = value.clone(),
            None => environment.push((key, value.clone())),
        }
    }
    let key = OsString::from("CODEX_AUTO_RESUME_PLUGIN_HOME");
    let home = OsString::from(winpath::path_str(home));
    match environment.iter_mut().find(|(each, _)| *each == key) {
        Some(slot) => slot.1 = home,
        None => environment.push((key, home)),
    }
    let switches = pwsh::Switches {
        no_logo: false,
        non_interactive: true,
    };
    let argv = pwsh::argv(
        &powershell,
        switches,
        pwsh::Run::File(&script, &["-Compatibility"]),
    );
    let (code, stdout) = match runner.run(
        &argv,
        &environment,
        timeout.unwrap_or(REFRESH_TIMEOUT_SECONDS),
    ) {
        Ran::Done { code, stdout } => (code, stdout.unwrap_or_default()),
        Ran::Timeout => return Ok(Refreshed::Ended("unavailable")),
        Ran::Failed => return Ok(failed()),
    };
    let mut line: Option<Vec<String>> = None;
    for raw in splitlines(&stdout) {
        let stripped = strip(&raw);
        if let Some(rest) = stripped.strip_prefix("compatibility: ") {
            line = Some(
                rest.split(is_space)
                    .filter(|each| !each.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
        }
    }
    let Some(line) = line.filter(|line| !line.is_empty()) else {
        return Ok(failed());
    };
    let said = line[0].as_str();
    let Some((word, exit)) = REFRESH_EXIT.iter().find(|(word, _)| *word == said) else {
        return Ok(failed());
    };
    if *exit != code {
        return Ok(failed());
    }
    let more = line.get(1).filter(|more| !more.is_empty());
    Ok(match *word {
        "refreshed" => Refreshed::Refreshed(
            more.filter(|number| number.chars().all(is_python_digit))
                .map(|number| sequence_of(number))
                .transpose()?,
        ),
        "refused" => Refreshed::Refused(more.and_then(|more| {
            words::IMPORT_REASONS
                .iter()
                .copied()
                .find(|reason| reason == more)
        })),
        word => Refreshed::Ended(word),
    })
}

/// `int(number)`.
fn sequence_of(number: &str) -> Result<Int> {
    let mut digits = String::new();
    for c in number.chars() {
        let value = decimal_value(c).ok_or(Error::Python("ValueError"))?;
        digits.push(char::from_digit(value, 10).unwrap_or('0'));
    }
    Ok(Int::parse(digits.trim_start_matches('0')).unwrap_or_else(|| Int::from(0)))
}
