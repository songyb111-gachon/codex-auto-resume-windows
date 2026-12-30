//! SettingsRemove. Only the installation's own kept script may be run.
//! The first instance copies the Dashboard away so Windows can remove it.
use crate::{
    Flow, Mode, NOT_STARTED, carrier::Output, live, look, runner::Delivery, window::Window,
};
use car_platform::{
    pwsh,
    spawn::{
        Spawn, Stream,
        removal::{self, Temporary},
    },
    ui::installer,
};
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

use removal::PREFIX;
const NOT_OURS: &str = "Codex Auto Resume cannot be removed from here: this is not its installation's own uninstaller.";
const SCRIPT: &str = r"uninstall\install.ps1";
const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
#[cfg(test)]
use {crate::folder::Folder, std::fs};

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

fn powershell<const N: usize>(
    temp: &Path,
    run: pwsh::Run<'_>,
    vars: [(&str, OsString); N],
) -> io::Result<Spawn> {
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
/// The kept script's uninstall, for the installation at `home` and no other.
fn plan(home: &Path, script: &Path, flow: &Flow, temp: &Path) -> io::Result<Spawn> {
    let args = flow.switches(&[]);
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let script = script.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    powershell(
        temp,
        pwsh::Run::File(script, &words),
        [
            (HOME, home.into()),
            (crate::progress::VARIABLE, "1".into()),
            (
                crate::install::CONFIRM,
                flow.confirmation().unwrap_or_default().into(),
            ),
        ],
    )
}
fn uninstall(home: &Path, script: &Path, flow: &Flow, updates: &live::Updates, temp: &Path) -> i32 {
    let plan = match plan(home, script, flow, temp) {
        Ok(plan) => plan,
        Err(error) => {
            updates.line(&crate::lines::windows(&error));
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
fn cleanup_notice(window: &mut Window, saved: bool) {
    if !saved {
        window
            .log
            .push_str("A copy of the uninstaller may remain in your temporary folder.\r\n");
    }
}

#[test]
fn the_log_warns_only_when_cleanup_has_no_record() {
    let folder = crate::contracts::scratch("removal-log");
    let mut view = observed_window(&folder.path, |_| false);
    cleanup_notice(&mut view, true);
    assert_eq!(view.log, "");
    cleanup_notice(&mut view, false);
    assert_eq!(
        view.log,
        "A copy of the uninstaller may remain in your temporary folder.\r\n"
    );
}
fn window(home: &Path) -> Window {
    observed_window(home, look::shortcut)
}
pub(crate) fn observed_window(home: &Path, observe: impl FnOnce(&Path) -> bool) -> Window {
    let app = home.join("app");
    let mut facts = look::facts(home, look::edition(&app), look::version(&app));
    facts.installed = None;
    facts.shortcut = observe(home);
    Window::new(
        Flow::new(Mode::Uninstall, facts),
        look::Look::read(home).words(false),
    )
}
fn refusal(mut w: Window, where_: &str) -> Window {
    w.page = crate::Page::Finish;
    w.code = Some(NOT_STARTED);
    w.log = NOT_OURS.into();
    if !where_.is_empty() {
        w.log.push('\n');
        w.log.push_str(where_)
    }
    w.focus = Some(crate::window::Action::Forward);
    w
}
fn refuse(home: &Path, where_: &str) -> i32 {
    let w = refusal(window(home), where_);
    let _ = live::present(w, |_, _| NOT_STARTED);
    1
}

/// `--uninstall` or `--uninstall-from` with words it is never given.
pub fn refused() -> i32 {
    match std::env::current_exe() {
        Ok(exe) => refuse(exe.parent().unwrap_or(Path::new("")), ""),
        Err(_) => 1,
    }
}

/// What the entry does to the PC. A test's only writes it down.
trait Acts {
    /// Where the copy's note is kept, for the next uninstall if this one is cut off.
    fn notes(&self) -> Option<PathBuf>;
    fn refuse(&mut self, home: &Path, where_: &str) -> i32;
    fn start(&mut self, copy: Temporary) -> io::Result<()>;
    fn wait(&mut self, parent: u32);
    /// The window's code, or nothing where it was closed before its run.
    fn show(&mut self, home: &Path, script: &Path) -> io::Result<Option<i32>>;
    fn tidy(&mut self, folder: &Path, temp: &Path) -> io::Result<()>;
}
fn start_copy(
    plan: &Spawn,
    launch: impl FnOnce(&Spawn) -> io::Result<u32>,
    grant: impl FnOnce(u32),
) -> io::Result<()> {
    let pid = launch(plan)?;
    grant(pid);
    Ok(())
}
struct Windows(Option<removal::Cleanup>);
impl Acts for Windows {
    fn notes(&self) -> Option<PathBuf> {
        removal::records()
    }
    fn refuse(&mut self, home: &Path, where_: &str) -> i32 {
        refuse(home, where_)
    }
    fn start(&mut self, copy: Temporary) -> io::Result<()> {
        start_copy(copy.plan(), |_| copy.launch(), installer::allow_foreground)
    }
    fn wait(&mut self, parent: u32) {
        car_platform::setup::wait_parent(parent)
    }
    fn show(&mut self, home: &Path, script: &Path) -> io::Result<Option<i32>> {
        let mut w = window(home);
        let cleanup = self.0.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        cleanup_notice(&mut w, cleanup.recorded());
        let temp = cleanup.root().to_owned();
        let (home, script) = (home.to_owned(), script.to_owned());
        live::present(w, move |flow, updates| {
            uninstall(&home, &script, &flow, updates, &temp)
        })
        .map(|end| end.code)
        .map_err(|e| io::Error::other(e.to_string()))
    }
    fn tidy(&mut self, _: &Path, _: &Path) -> io::Result<()> {
        self.0.take().ok_or(io::ErrorKind::InvalidData)?.finish()
    }
}

/// The parsed --uninstall (script) or --uninstall-from (home, parent) entry.
pub fn run(named: &str, parent: Option<i32>) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return 1;
    };
    let cleanup = if parent.is_some() {
        let Ok(received) = removal::Cleanup::receive() else {
            return refused();
        };
        Some(received)
    } else {
        None
    };
    let temp = cleanup
        .as_ref()
        .map_or_else(removal::temporary_root, |copy| copy.root().to_owned());
    entry(&exe, named, parent, &temp, &mut Windows(cleanup))
}
fn entry(exe: &Path, named: &str, parent: Option<i32>, temp: &Path, pc: &mut dyn Acts) -> i32 {
    let Some(beside) = exe.parent() else { return 1 };
    let Some(parent) = parent else {
        if kept(beside, Path::new(named)).is_none() {
            return pc.refuse(beside, named);
        }
        return match Temporary::prepare(exe, beside, temp, pc.notes().as_deref())
            .and_then(|copy| pc.start(copy))
        {
            Ok(()) => 0,
            Err(e) => pc.refuse(beside, &crate::lines::windows(&e)),
        };
    };
    let home = PathBuf::from(named);
    let Some(script) = copied_script(parent, beside, temp, &home) else {
        let code = pc.refuse(&home, named);
        // The installation went while this copy started, by another copy or by
        // hand: this one still takes itself away.
        if ours(beside, temp) {
            let _ = pc.tidy(beside, temp);
        }
        return code;
    };
    pc.wait(parent as u32);
    let code = pc.show(&home, &script);
    let _ = pc.tidy(beside, temp);
    code.map_or(1, |code| code.unwrap_or(0))
}

/// The two programs of one uninstall, from the command Windows keeps to the folder that goes last.
#[test]
fn the_first_program_starts_its_copy_and_the_copy_waits_shows_and_tidies() {
    #[derive(Default)]
    struct Told {
        said: Vec<String>,
        copy: Vec<String>,
        held: Option<Temporary>,
        blocked: bool,
        code: Option<i32>,
        notes: PathBuf,
    }
    impl Acts for Told {
        fn notes(&self) -> Option<PathBuf> {
            Some(self.notes.clone())
        }
        fn refuse(&mut self, home: &Path, where_: &str) -> i32 {
            let w = refusal(observed_window(home, |_| false), where_);
            assert_eq!((w.page, w.code), (crate::Page::Finish, Some(NOT_STARTED)));
            assert!(!w.closed && !w.running());
            assert_eq!(w.log, format!("{NOT_OURS}\n{where_}"));
            self.said
                .push(format!("refuse {} {where_}", home.display()));
            1
        }
        fn start(&mut self, copy: Temporary) -> io::Result<()> {
            if self.blocked {
                return Err(io::Error::from_raw_os_error(5));
            }
            self.copy = copy.plan().argv().to_vec();
            let plan = copy.plan();
            let folder = Path::new(&plan.argv()[0]).parent().unwrap();
            assert!(format!("{plan:?}").contains(&format!("cwd: Some({folder:?})")));
            self.held = Some(copy);
            Ok(())
        }
        fn wait(&mut self, parent: u32) {
            self.said.push(format!("wait {parent}"))
        }
        fn show(&mut self, _: &Path, script: &Path) -> io::Result<Option<i32>> {
            self.said.push(format!("show {}", script.display()));
            Ok(self.code)
        }
        fn tidy(&mut self, folder: &Path, _: &Path) -> io::Result<()> {
            self.said.push(format!("tidy {}", folder.display()));
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
    let temp = Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-hand-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let home = temp.path.join("home folder");
    let (exe, script) = (home.join(crate::dashboard::PROGRAM), home.join(SCRIPT));
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    fs::write(&exe, b"program").unwrap();
    fs::write(&script, b"").unwrap();
    let place = home.to_str().unwrap();
    let copies = || {
        fs::read_dir(&temp.path)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name() != "home folder")
            .count()
    };

    // A script that is not this installation's, or a copy Windows would not start: said, code 1, nothing left behind.
    let mut pc = Told::default();
    let other = temp.path.join("install.ps1");
    let other = other.to_str().unwrap();
    assert_eq!(entry(&exe, other, None, &temp.path, &mut pc), 1);
    assert_eq!(pc.said, [format!("refuse {place} {other}")]);
    let named = script.to_str().unwrap();
    let mut pc = Told {
        blocked: true,
        notes: temp.path.clone(),
        ..Told::default()
    };
    assert_eq!(entry(&exe, named, None, &temp.path, &mut pc), 1);
    let why = crate::lines::windows(&io::Error::from_raw_os_error(5));
    assert!(!why.is_empty() && !why.contains("os error") && !why.ends_with('.'));
    assert_eq!(pc.said, [format!("refuse {place} {why}")]);
    assert_eq!(copies(), 0);

    let mut pc = Told::default();
    assert_eq!(entry(&exe, named, None, &temp.path, &mut pc), 0);
    assert!(pc.said.is_empty());
    let own = std::process::id().to_string();
    assert_eq!(pc.copy[1..], ["--uninstall-from", place, &own]);
    let copied = PathBuf::from(&pc.copy[0]);
    assert_eq!(copied.file_name(), exe.file_name());
    assert_eq!(fs::read(&copied).unwrap(), b"program");

    // The copy, given just those words. It ends on the script's code, and on 0 where the person put it off.
    let folder = copied.parent().unwrap().display();
    for (code, ends) in [(Some(0), 0), (Some(14), 14), (Some(-2), -2), (None, 0)] {
        let mut pc = Told {
            code,
            ..Told::default()
        };
        assert_eq!(entry(&copied, place, Some(71), &temp.path, &mut pc), ends);
        let steps = [
            "wait 71".to_owned(),
            format!("show {named}"),
            format!("tidy {folder}"),
        ];
        assert_eq!(pc.said, steps);
    }
    // The installation went before this copy looked, as another uninstall takes it: said, and the copy goes too.
    fs::remove_file(&script).unwrap();
    let mut pc = Told::default();
    assert_eq!(entry(&copied, place, Some(71), &temp.path, &mut pc), 1);
    assert_eq!(
        pc.said,
        [format!("refuse {place} {place}"), format!("tidy {folder}")]
    );
    fs::write(&script, b"").unwrap();
    // Anywhere else, it is no copy, and the installation's own program never removes itself.
    let mut pc = Told::default();
    assert_eq!(entry(&exe, place, Some(71), &temp.path, &mut pc), 1);
    assert_eq!(pc.said, [format!("refuse {place} {place}")]);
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
    let plan = plan(home, &file, &w, &dir.path).unwrap();
    assert_eq!(
        Path::new(&plan.argv()[0]),
        car_platform::setup::system_directory()
            .unwrap()
            .join(r"WindowsPowerShell\v1.0\powershell.exe")
    );
    assert_eq!(plan.flags() & 0x08000018, 0x08000000);
    assert_ne!(plan.flags() & 0x08000000, 0);
    assert!(plan.argv().ends_with(&[
        file.to_string_lossy().to_string(),
        "-Uninstall".into(),
        "-Silent".into()
    ]));
    let env = plan.env().unwrap();
    assert!(env.contains(&(crate::progress::VARIABLE.into(), "1".into())));
    assert!(env.contains(&(HOME.into(), home.into())));
}

#[test]
fn only_the_started_copy_gets_foreground_rights() {
    let folder = crate::contracts::scratch("foreground");
    let temp = &folder.path;
    let exe = temp.join("setup.exe");
    fs::write(&exe, "sample").unwrap();
    for blocked in [false, true] {
        let mut grant = None;
        let result = Temporary::prepare(&exe, temp, temp, None).and_then(|copy| {
            start_copy(
                copy.plan(),
                |p| {
                    assert_eq!(p.argv()[1], "--uninstall-from");
                    if blocked {
                        Err(io::ErrorKind::PermissionDenied.into())
                    } else {
                        Ok(1234)
                    }
                },
                |pid| grant = Some(pid),
            )
        });
        assert_eq!(result.is_err(), blocked);
        assert_eq!(grant, (!blocked).then_some(1234));
    }
}
