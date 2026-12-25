//! SettingsRemove. Only the installation's own kept script may be run.
//! The first instance copies the Dashboard away so Windows can remove it.
use crate::{
    Flow, Mode, NOT_STARTED, carrier::Output, folder::Folder, live, look, runner::Delivery,
    window::Window,
};
use car_platform::{
    pwsh,
    spawn::{Spawn, Stream, SystemStarter},
    ui::installer,
};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

const PREFIX: &str = "CodexAutoResume-Uninstall-";
const NOT_OURS: &str = "Codex Auto Resume cannot be removed from here: this is not its installation's own uninstaller.";
const SCRIPT: &str = r"uninstall\install.ps1";
const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
const TIDY: &str = concat!(
    "$p = [int]$env:CODEX_AR_UNINSTALL_PID; try { Wait-Process -Id $p -Timeout 120 -ErrorAction Stop } catch { }; ",
    "$f = $env:CODEX_AR_UNINSTALL_FOLDER; $t = [IO.Path]::GetTempPath().TrimEnd('\\'); ",
    "if ((Split-Path -Leaf $f) -like 'CodexAutoResume-Uninstall-*' -and (Split-Path -Parent $f) -eq $t) ",
    "{ Remove-Item -LiteralPath $f -Recurse -Force -ErrorAction SilentlyContinue }"
);

fn same(a: &Path, b: &Path) -> bool {
    let (Ok(a), Ok(b)) = (a.canonicalize(), b.canonicalize()) else {
        return false;
    };
    a == b
}
fn kept(home: &Path, given: &Path) -> Option<PathBuf> {
    let script = home.join(SCRIPT);
    (home.is_absolute()
        && look::ordinary(given, true)
        && same(given, &script)
        && look::ordinary(&home.join("uninstall"), false)
        && look::ordinary(&script, true))
    .then_some(script)
}
fn ours(folder: &Path, temp: &Path) -> bool {
    copy_folder(folder, temp).is_some()
}
fn copy_folder(folder: &Path, temp: &Path) -> Option<PathBuf> {
    if !look::ordinary(folder, false) || !same(folder.parent()?, temp) {
        return None;
    }
    // Expand an 8.3 leaf, but give Windows PowerShell its own TEMP spelling.
    let full = folder.canonicalize().ok()?;
    let name = full.file_name()?.to_str()?;
    let path = temp.join(name);
    (name.get(..PREFIX.len())?.eq_ignore_ascii_case(PREFIX) && same(&path, folder)).then_some(path)
}
fn copied_script(parent: i32, beside: &Path, temp: &Path, home: &Path) -> Option<PathBuf> {
    if parent < 0 || !ours(beside, temp) {
        return None;
    }
    kept(home, &home.join(SCRIPT))
}

fn copy(exe: &Path, home: &Path, temp: &Path) -> io::Result<()> {
    let name = format!(
        "{PREFIX}{}",
        car_platform::random::token_hex(8).map_err(|_| io::ErrorKind::Other)?
    );
    let mut folder = Folder::fresh(temp, &name).map_err(io::Error::other)?;
    let path = folder
        .path
        .join(exe.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    io::copy(&mut fs::File::open(exe)?, &mut fs::File::create_new(&path)?)?;
    let start = Spawn::new([
        path.to_string_lossy().as_ref(),
        "--uninstall-from",
        home.to_string_lossy().as_ref(),
        &std::process::id().to_string(),
    ])
    .with_program_quoted()
    .with_cwd(&folder.path);
    let child = SystemStarter.launch(&start).map_err(io::Error::other)?;
    folder.leave();
    installer::allow_foreground(child.id());
    Ok(())
}
fn powershell(temp: &Path, run: pwsh::Run<'_>, vars: [(&str, OsString); 2]) -> io::Result<Spawn> {
    let exe =
        car_platform::setup::system_directory()?.join(r"WindowsPowerShell\v1.0\powershell.exe");
    let cmd = pwsh::argv(
        exe.to_str().ok_or(io::ErrorKind::InvalidInput)?,
        pwsh::Switches {
            no_logo: true,
            non_interactive: true,
        },
        run,
    );
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| !vars.iter().any(|(k, _)| name.eq_ignore_ascii_case(k)))
        .collect();
    env.extend(vars.map(|(k, v)| (k.into(), v)));
    Ok(Spawn::new(cmd)
        .with_program_quoted()
        .with_cwd(temp)
        .with_env(env))
}
fn tidy(folder: &Path, temp: &Path) {
    let Some(folder) = copy_folder(folder, temp) else {
        return;
    };
    if let Ok(s) = powershell(
        temp,
        pwsh::Run::Command(TIDY),
        [
            (
                "CODEX_AR_UNINSTALL_PID",
                std::process::id().to_string().into(),
            ),
            ("CODEX_AR_UNINSTALL_FOLDER", folder.into()),
        ],
    ) {
        let _ = SystemStarter.launch(&s);
    }
}
fn uninstall(home: &Path, script: &Path, flow: &Flow, updates: &live::Updates) -> i32 {
    let args = flow.switches(&[]);
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let plan = script
        .to_str()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))
        .and_then(|script| {
            powershell(
                &std::env::temp_dir(),
                pwsh::Run::File(script, &words),
                [(HOME, home.into()), (crate::progress::VARIABLE, "1".into())],
            )
        });
    let plan = match plan {
        Ok(plan) => plan,
        Err(error) => {
            updates.line(&crate::install::uninstall_error(&error));
            return NOT_STARTED;
        }
    };
    let mut hear = |d: Delivery| updates.tell(d);
    let mut out = Output::hearing(&mut hear);
    crate::install::uninstall(
        &plan.with_streams(Stream::Null, Stream::Piped, Stream::Piped),
        &mut out,
    )
}
fn window(home: &Path) -> Window {
    let app = home.join("app");
    let mut facts = look::facts(home, look::edition(&app), look::version(&app));
    facts.installed = None;
    facts.shortcut = look::shortcut(home);
    Window::new(
        Flow::new(Mode::Uninstall, facts),
        look::Look::read(home).words(false),
    )
}
fn refuse(home: &Path, where_: &str) -> i32 {
    let mut w = window(home);
    w.page = crate::Page::Finish;
    w.code = Some(NOT_STARTED);
    w.log = NOT_OURS.into();
    if !where_.is_empty() {
        w.log.push('\n');
        w.log.push_str(where_)
    }
    w.focus = Some(crate::window::Action::Forward);
    let _ = live::present(w, None, |_, _| NOT_STARTED);
    1
}

/// `--uninstall` or `--uninstall-from` with words it is never given.
pub fn refused() -> i32 {
    match std::env::current_exe() {
        Ok(exe) => refuse(exe.parent().unwrap_or(Path::new("")), ""),
        Err(_) => 1,
    }
}

/// The parsed --uninstall (script) or --uninstall-from (home, parent) entry.
pub fn run(named: &str, parent: Option<i32>) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return 1;
    };
    let Some(beside) = exe.parent() else { return 1 };
    let temp = std::env::temp_dir();
    let Some(parent) = parent else {
        if kept(beside, Path::new(named)).is_none() {
            return refuse(beside, named);
        }
        return match copy(&exe, beside, &temp) {
            Ok(()) => 0,
            Err(e) => refuse(beside, &e.to_string()),
        };
    };
    let home = PathBuf::from(named);
    let Some(script) = copied_script(parent, beside, &temp, &home) else {
        return refuse(beside, named);
    };
    car_platform::setup::wait_parent(parent as u32);
    let w = window(&home);
    let result = live::present(w, None, move |flow, updates| {
        uninstall(&home, &script, &flow, updates)
    });
    tidy(beside, &temp);
    result.map_or(1, |end| end.code.unwrap_or(0))
}

#[test]
fn copied_entry_uses_windows_temp_and_the_installed_script() {
    let temp = std::env::temp_dir();
    let name = format!(
        "{PREFIX}car-v0629-w2c-{}",
        car_platform::random::token_hex(8).unwrap()
    );
    let copy = Folder::fresh(&temp, &name).unwrap();
    let exe = copy.path.join("Settings.exe");
    let beside = exe.parent().unwrap();
    let home = copy.path.join("Édition");
    fs::create_dir_all(home.join("uninstall")).unwrap();
    fs::write(home.join(SCRIPT), b"").unwrap();
    assert!(kept(&home, &home.join(SCRIPT)).is_some());
    for location in [
        beside.to_owned(),
        car_platform::setup::short_path(beside).unwrap(),
        beside.canonicalize().unwrap(),
        temp.join(name.to_lowercase()),
        beside.join(""),
    ] {
        assert_eq!(
            copied_script(1, &location, &temp, &home),
            Some(home.join(SCRIPT))
        );
        assert_eq!(copy_folder(&location, &temp).unwrap(), copy.path);
    }
    assert!(copied_script(-1, beside, &temp, &home).is_none());
    assert!(!ours(&home, &temp));
}

#[test]
fn kept_script_accepts_windows_unicode_case() {
    let dir = Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w2c-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let home = dir.path.join("Édition");
    fs::create_dir_all(home.join("uninstall")).unwrap();
    fs::write(home.join(SCRIPT), b"").unwrap();
    assert_eq!(
        kept(&home, &dir.path.join("édition").join(SCRIPT)),
        Some(home.join(SCRIPT))
    );
    assert_eq!(
        kept(&home, &home.join(SCRIPT).canonicalize().unwrap()),
        Some(home.join(SCRIPT))
    );
}
#[test]
fn only_the_kept_script_and_the_direct_copy_qualify() {
    let dir = Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-w4a-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let home = &dir.path;
    let file = home.join(SCRIPT);
    assert!(kept(home, &file).is_none());
    fs::create_dir(home.join("uninstall")).unwrap();
    fs::write(&file, b"").unwrap();
    assert!(kept(home, &file).is_some());
    assert!(kept(home, &home.join("other/install.ps1")).is_none());
    let nested = home.join(format!("{PREFIX}sample"));
    fs::create_dir(&nested).unwrap();
    assert!(ours(&nested, home));
    assert!(!ours(&nested, &std::env::temp_dir()));
    assert!(!ours(&home.join("uninstall"), home));
    let w = Flow::new(Mode::Uninstall, crate::Facts::default());
    let args = w.switches(&[]);
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let plan = powershell(
        home,
        pwsh::Run::File(file.to_str().unwrap(), &words),
        [(HOME, home.into()), (crate::progress::VARIABLE, "1".into())],
    )
    .unwrap();
    assert_ne!(plan.flags() & 0x08000000, 0);
    assert!(plan.argv().ends_with(&[
        file.to_string_lossy().to_string(),
        "-Uninstall".into(),
        "-Silent".into()
    ]));
    assert!(
        plan.env()
            .unwrap()
            .contains(&(crate::progress::VARIABLE.into(), "1".into()))
    );
}
