//! The installation's Dashboard, opened where a run of the setup window ended with a new version: by the setup program's
//! Finish, and by the Dashboard the new one replaces.
use car_platform::{
    spawn::{Spawn, SystemStarter},
    ui::{installer, peer},
};
use std::path::Path;

pub(crate) const PROGRAM: &str = "CodexAutoResumeSettings.exe";

fn once(
    there: bool,
    hand: impl FnOnce() -> bool,
    starting: impl FnOnce() -> bool,
    launch: impl FnOnce() -> bool,
) -> bool {
    there && (hand() || starting() || launch())
}
fn start(home: &Path, page: Option<&str>) -> Option<Spawn> {
    let mut args = vec![home.join(PROGRAM).to_str()?.to_owned()];
    args.extend(page.map(|page| format!("--page={page}")));
    Some(Spawn::new(args).with_program_quoted().with_cwd(home))
}
/// HandOver.OpenOnce: the window that is open comes forward, one still starting is left to show itself, and only where
/// there is neither is the installation's Dashboard started, on `page` where one is named. False where none will be there.
pub fn open(home: &Path, page: Option<&str>) -> bool {
    let Some(start) = start(home, page) else {
        return false;
    };
    let name = &start.argv()[0];
    once(
        Path::new(name).is_file(),
        || peer::to_an_open_one(name, None, None),
        || peer::runs_already(name),
        || {
            SystemStarter
                .launch(&start)
                .inspect(|child| installer::allow_foreground(child.id()))
                .is_ok()
        },
    )
}

#[test]
fn dashboard_is_started_only_when_neither_open_nor_starting() {
    assert!(!once(false, || panic!(), || panic!(), || panic!()));
    assert!(once(true, || true, || panic!(), || panic!()));
    assert!(once(true, || false, || true, || panic!()));
    assert!(once(true, || false, || false, || true));
    assert!(!once(true, || false, || false, || false));
}
#[test]
fn the_new_dashboard_opens_on_the_page_the_old_one_stood_on() {
    let home = Path::new(r"D:\Example Folder");
    let words = |page| start(home, page).unwrap().argv()[1..].to_vec();
    assert!(words(None).is_empty());
    assert_eq!(words(Some("diagnostics")), ["--page=diagnostics"]);
    let start = start(home, None).unwrap();
    assert_eq!(
        start.argv()[0],
        r"D:\Example Folder\CodexAutoResumeSettings.exe"
    );
}
