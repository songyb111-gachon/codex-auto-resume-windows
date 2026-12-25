//! Process descriptions. Tests inspect them without running the installer.
use car_platform::spawn::{Spawn, Stream};
use std::os::windows::fs::MetadataExt;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
const PID: &str = "CODEX_AUTO_RESUME_UPDATING_DASHBOARD";
const PAGE: &str = "CODEX_AUTO_RESUME_UPDATING_PAGE";
const PROGRESS: &str = "CODEX_AUTO_RESUME_PROGRESS_LINES";
const TOKEN: &str = "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP";

type Environment = Vec<(OsString, OsString)>;

fn set(env: &mut Environment, key: &str, value: Option<&str>) {
    env.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
    if let Some(value) = value {
        env.push((key.into(), value.into()))
    }
}
fn installation(root: &Path) -> Environment {
    let mut env: Environment = std::env::vars_os().collect();
    set(&mut env, HOME, Some(&root.to_string_lossy()));
    env
}
fn updating(root: &Path, install: bool, token: Option<&str>) -> Environment {
    let mut env = installation(root);
    set(&mut env, PID, Some(&std::process::id().to_string()));
    set(&mut env, PAGE, install.then_some("diagnostics"));
    set(&mut env, PROGRESS, token.map(|_| "1"));
    set(&mut env, TOKEN, token);
    env
}
pub(super) fn repair(root: &Path, core: &Path) -> Spawn {
    Spawn::new([core.to_string_lossy().as_ref(), "setup", "--keep-state"])
        .with_program_quoted()
        .with_env(installation(root))
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped)
}
pub(super) fn bootstrap(
    root: &Path,
    shell: &Path,
    script: &Path,
    install: Option<(&str, Option<&str>)>,
) -> Spawn {
    use car_platform::pwsh::{Run, Switches, argv};
    let flags: &[&str] = match install {
        Some((_, Some(version))) => &["-Version", version, "-AskFirst"],
        Some((_, None)) => &["-Update", "-AskFirst"],
        None => &["-CheckOnly"],
    };
    let args = argv(
        &shell.to_string_lossy(),
        Switches {
            non_interactive: true,
            ..Default::default()
        },
        Run::File(&script.to_string_lossy(), flags),
    );
    Spawn::new(args)
        .with_program_quoted()
        .with_env(updating(root, install.is_some(), install.map(|i| i.0)))
        .with_streams(
            if install.is_some() {
                Stream::Piped
            } else {
                Stream::Null
            },
            Stream::Piped,
            Stream::Piped,
        )
}

fn segment(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.ends_with('.')
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
fn present(path: &Path, file: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_attributes() & 0x400 == 0 && if file { m.is_file() } else { m.is_dir() }
    })
}
/// Only the Update switches can be asked for here. Another version belongs to
/// the version picker. Resolve from our token, keeping even the parent checks.
pub(super) fn program(
    said: &str,
    temp: &Path,
    token: &str,
    exists: impl Fn(&Path, bool) -> bool,
) -> Option<(PathBuf, Vec<String>)> {
    let (given, rest) = said.split_once(" -Handover ")?;
    let switches: Vec<_> = rest.split(' ').collect();
    if !matches!(
        &switches[..],
        ["update", "-Edition", "standard" | "advanced"]
            | [
                "update",
                "-Edition",
                "standard" | "advanced",
                "-SkipStartup"
            ]
    ) {
        return None;
    }
    let base = temp.join(format!("codex-auto-resume-{token}"));
    let mut path = base.join("unpacked");
    let prefix = format!("{}\\", path.display());
    let given = given.replace('/', "\\");
    if !Path::new(&given).is_absolute()
        || !given.get(..prefix.len())?.eq_ignore_ascii_case(&prefix)
        || !given.to_ascii_lowercase().ends_with(".exe")
        || !exists(&base, false)
        || !exists(&path, false)
    {
        return None;
    }
    let mut parts = given[prefix.len()..].split('\\').peekable();
    while let Some(part) = parts.next() {
        if !segment(part) {
            return None;
        }
        path.push(part);
        if !exists(&path, parts.peek().is_none()) {
            return None;
        }
    }
    let mut args = vec!["-Handover".to_string()];
    args.extend(switches.into_iter().map(String::from));
    Some((path, args))
}
pub(super) fn setup(root: &Path, path: &Path, args: Vec<String>) -> Option<Spawn> {
    let mut env = updating(root, true, None);
    set(&mut env, "__COMPAT_LAYER", Some("RunAsInvoker"));
    let mut argv = vec![path.to_str()?.to_owned()];
    argv.extend(args);
    Some(
        Spawn::new(argv)
            .with_program_quoted()
            .with_env(env)
            .with_cwd(path.parent()?),
    )
}

#[derive(Default)]
pub(super) struct Handover {
    asked: bool,
}
impl Handover {
    pub fn asked(&self) -> bool {
        self.asked
    }
    pub fn once<T>(&mut self, agreed: bool, begin: impl FnOnce() -> Option<T>) -> Option<T> {
        if std::mem::replace(&mut self.asked, true) || !agreed {
            return None;
        }
        begin()
    }
    pub fn launch(
        &mut self,
        root: &Path,
        token: &str,
        said: &str,
        agreed: bool,
    ) -> Option<car_platform::spawn::Child> {
        use std::os::windows::fs::OpenOptionsExt;
        self.once(agreed, || {
            let (path, args) = program(said, &std::env::temp_dir(), token, present)?;
            let spec = setup(root, &path, args)?;
            let _held = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&path)
                .ok()?;
            car_platform::spawn::SystemStarter.launch(&spec).ok()
        })
    }
}
