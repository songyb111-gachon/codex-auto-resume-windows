//! Never wait for an installer, drain a pipe, or hold Install on the UI thread.
use super::answer::{Repair, Update};
use crate::bootstrap::{self, End, Hearing, Output, Request};
use car_platform::{
    spawn::{Spawn, Stream, SystemStarter},
    sync::KeptMutex,
};
use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};
#[derive(Debug, PartialEq)]
pub(super) enum Job {
    Repair,
    Check,
}
pub(super) enum Event {
    Repaired(Repair),
    Checked(Update),
}
pub(super) type Launch = fn(Job) -> Receiver<Event>;
pub(super) fn logs() -> Result<(), String> {
    if let Some(path) = bootstrap::home()
        .map(|p| p.join("logs"))
        .filter(|p| p.is_dir())
    {
        SystemStarter
            .launch(&Spawn::new(["explorer.exe", &path.to_string_lossy()]).with_program_quoted())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(super) fn launch(
    job: Job,
    complete: Option<car_platform::ui::r#loop::Sender<crate::page::Key>>,
) -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    let _ = bootstrap::worker("dashboard maintenance", move || {
        let Some(root) = bootstrap::home() else {
            return;
        };
        let event = match job {
            Job::Repair => Event::Repaired(repair(&root)),
            Job::Check => {
                Event::Checked(Update::of(bootstrap::run(&root, &Request::check(), None)))
            }
        };
        if tx.send(event).is_ok()
            && let Some(complete) = complete
        {
            let _ = complete.send("diagnostics");
        }
    });
    rx
}
/// InstallUpdate's run, on the setup window's worker: the bootstrap, asked to show what is new before it installs.
pub(super) fn update(
    root: &Path,
    request: &Request,
    version: &str,
    locale: &str,
    window: &dyn Hearing,
) -> Update {
    let notes = |docs: &Path| car_installer::notes::read(docs, locale, version);
    Update::of(bootstrap::run(root, request, Some((window, &notes))))
}

struct Held(KeptMutex);
impl Drop for Held {
    fn drop(&mut self) {
        self.0.give()
    }
}
pub(super) fn setup(root: &Path, core: &Path) -> Spawn {
    const HOME: &str = car_installer::start::HOME;
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(key, _)| !key.eq_ignore_ascii_case(HOME))
        .collect();
    env.push((HOME.into(), root.into()));
    Spawn::new([core.to_string_lossy().as_ref(), "setup", "--keep-state"])
        .with_program_quoted()
        .with_env(env)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped)
}
fn repair(root: &Path) -> Repair {
    let core = crate::start::core(root);
    if !core.is_file() {
        return Repair::new("diag.repair_incomplete");
    }
    let gate = KeptMutex::new(car_platform::names::INSTALL_LOCK);
    if gate.take().is_err() {
        return Repair::new("diag.repair_busy");
    }
    let held = Held(gate);
    let result = SystemStarter
        .launch(&setup(root, &core))
        .map_err(|e| e.to_string())
        .and_then(|child| {
            bootstrap::follow(child, Duration::from_secs(120), None).map_err(|e| e.to_string())
        });
    drop(held);
    let mut answer = match result {
        Ok(Output {
            end: End::Done(code),
            printed,
            errors,
        }) => Repair::parse(code, &printed, &errors),
        Ok(_) => Repair::new("diag.repair_running"),
        Err(detail) => Repair {
            detail,
            ..Repair::new("diag.repair_failed")
        },
    };
    if answer.key == "diag.repair_done"
        && std::env::var_os("USERPROFILE").is_some_and(|s| {
            !s.is_empty()
                && Path::new(&s)
                    .join(".codex-auto-resume")
                    .as_os_str()
                    .eq_ignore_ascii_case(root.as_os_str())
        })
    {
        answer.no_entry = !car_platform::addremove::kept_uninstaller_present(root);
    }
    answer
}
