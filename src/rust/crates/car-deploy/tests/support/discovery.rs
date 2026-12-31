use super::*;
use crate::event::{Identity, Role};
use crate::windows::{Catalog, Search, observe};
use car_platform::deployment::Program;
#[path = "holders.rs"]
mod holders;

struct List(Vec<Program>);
impl Catalog for List {
    fn programs(&self) -> Answer<Vec<Program>> {
        Ok(self.0.clone())
    }
}
fn row(tmp: &Scratch, path: &str, pid: u32, parent: u32) -> Program {
    let path = tmp.path(path);
    Program {
        name: path.file_name().unwrap().to_str().unwrap().into(),
        pid,
        parent,
        created: Some(u64::from(pid) * 10),
        withheld: false,
        // The process catalog reports the expanded image path even under a short TEMP.
        image: Some(car_platform::paths::try_realpath(path.to_str().unwrap()).unwrap()),
    }
}
fn ids(rows: Vec<Identity>) -> Vec<u32> {
    rows.into_iter().map(|r| r.pid).collect()
}

#[test]
fn a_holder_is_decided_by_the_image_and_the_parent_birth_order() {
    let tmp = Scratch::new();
    let other = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let cache = other.path("cache");
    let search = || Search {
        installer: 1,
        starter: Some(11),
        cache: Some(&cache),
    };
    let list = List(vec![
        row(&tmp, "setup.exe", 1, 0),
        row(&tmp, r"app\bin\CodexAutoResume.exe", 2, 0),
        row(&tmp, "helper.exe", 3, 2),
        row(&tmp, "worker.exe", 4, 3),
        row(&other, r"cache\codex-auto-resume-mcp.exe", 5, 0),
        row(&tmp, "helper.exe", 6, 5),
        row(&tmp, "helper.exe", 7, 8),
        row(&tmp, "codex-auto-resume-mcp.exe", 8, 0),
        row(&tmp, "CodexAutoResume.exe", 9, 0),
        row(&tmp, "CodexAutoResumeSettings.exe", 10, 0),
        row(&tmp, "CodexAutoResumeSettings.exe", 11, 0),
        row(&other, "CodexAutoResumeSettings.exe", 12, 0),
        row(&other, r"cache-sibling\codex-auto-resume-mcp.exe", 13, 0),
        row(&tmp, r"runtime\pythonw.exe", 14, 0),
    ]);
    let scan = observe(&proof, &list, search()).unwrap();
    assert_eq!(ids(scan.occupants(Role::Dashboard).unwrap()), [10]);
    assert_eq!(ids(scan.occupants(Role::Watcher).unwrap()), [2]);
    assert_eq!(ids(scan.runtime_candidates().unwrap()), [14]);
    assert_eq!(ids(scan.occupants(Role::Plugin).unwrap()), [5, 8]);
    assert_eq!(
        ids(scan.occupants(Role::Holder).unwrap()),
        [7, 9, 10, 11, 14]
    );
    assert_eq!(
        ids(scan.running_from(&tmp.path("helper.exe")).unwrap()),
        [3, 6, 7]
    );
    assert!(scan.running_from(&other.path("helper.exe")).is_err());
    assert_eq!(
        scan.still_running(Identity {
            pid: 2,
            created: 20
        }),
        Ok(true)
    );
    assert_eq!(
        scan.still_running(Identity {
            pid: 2,
            created: 19
        }),
        Ok(false)
    );
    assert_eq!(
        scan.still_running(Identity {
            pid: 99,
            created: 20
        }),
        Ok(false)
    );
}

#[test]
fn missing_facts_cannot_clear_a_blocker() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let search = || Search {
        installer: 1,
        starter: None,
        cache: None,
    };
    let mut hidden = row(&tmp, r"app\bin\CodexAutoResume.exe", 2, 0);
    hidden.image = None;
    hidden.created = None;
    let list = List(vec![hidden.clone()]);
    let scan = observe(&proof, &list, search()).unwrap();
    assert_eq!(scan.occupants(Role::Holder), Err(Unreadable::Denied));
    assert_eq!(scan.occupants(Role::Watcher), Err(Unreadable::Denied));
    assert_eq!(
        scan.still_running(Identity { pid: 2, created: 1 }),
        Err(Unreadable::Denied)
    );
    assert!(
        scan.running_from(&tmp.path(r"app\bin\CodexAutoResume.exe"))
            .is_err()
    );
    // The same program under another account of this PC: it is no part of this installation.
    let mut foreign = hidden.clone();
    foreign.withheld = true;
    let list = List(vec![foreign]);
    let scan = observe(&proof, &list, search()).unwrap();
    for role in [Role::Holder, Role::Watcher] {
        assert!(scan.occupants(role).unwrap().is_empty());
    }
    let host = tmp.path(r"app\bin\CodexAutoResume.exe");
    assert!(scan.running_from(&host).unwrap().is_empty());
    assert_eq!(
        scan.still_running(Identity { pid: 2, created: 1 }),
        Ok(false)
    );
    assert!(observe(&proof, &List(vec![hidden.clone(), hidden]), search()).is_err());
    let clear = observe(&proof, &List(vec![]), search()).unwrap();
    assert!(clear.occupants(Role::Holder).unwrap().is_empty());
}

#[test]
fn exclusive_probes_match_the_script_and_leave_the_file_unchanged() {
    use crate::windows::root_files;
    use car_platform::deployment::FileUse;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let icon = "codex-auto-resume.ico";
    tmp.put(icon, b"ordinary");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let probe = || root_files(&proof, &folder).unwrap();
    let script = || tmp.script(r#"Test-FileFree "$pwd\codex-auto-resume.ico""#);
    assert_eq!(probe()[0].1, FileUse::Missing);
    assert_eq!(probe()[1].1, FileUse::Free);
    assert_eq!(script().trim(), "True");
    let guard = fs::File::open(tmp.path(icon)).unwrap();
    assert_eq!(probe()[1].1, FileUse::InUse);
    assert_eq!(script().trim(), "False");
    drop(guard);
    assert_eq!(probe()[1].1, FileUse::Free);
    assert_eq!(fs::read(tmp.path(icon)).unwrap(), b"ordinary");
}

#[test]
fn a_resource_holder_must_still_have_the_observed_birth_time() {
    use crate::windows::FileHolders;
    struct Held(Answer<Vec<Identity>>);
    impl FileHolders for Held {
        fn users(&self, path: &str) -> Answer<Vec<Identity>> {
            assert!(path.ends_with(r"\codex-auto-resume.ico"));
            self.0.clone()
        }
    }
    let tmp = Scratch::new();
    let other = Scratch::new();
    tmp.put(CONFIG, "");
    let icon = Path::new("codex-auto-resume.ico");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let list = List(vec![row(&other, "viewer.exe", 7, 1)]);
    let scan = observe(
        &proof,
        &list,
        Search {
            installer: 1,
            starter: None,
            cache: None,
        },
    )
    .unwrap();
    let empty = Held(Ok(vec![]));
    assert_eq!(scan.file_holders(icon, &empty), Ok(None));
    tmp.put("codex-auto-resume.ico", b"icon");
    assert_eq!(scan.file_holders(icon, &empty), Ok(Some(vec![])));
    assert!(scan.occupants(Role::Holder).unwrap().is_empty());
    let who = Identity {
        pid: 7,
        created: 70,
    };
    assert_eq!(
        scan.file_holders(icon, &Held(Ok(vec![who]))),
        Ok(Some(vec![who]))
    );
    let stale = Identity {
        pid: 7,
        created: 69,
    };
    assert_eq!(
        scan.file_holders(icon, &Held(Ok(vec![stale]))),
        Err(Unreadable::Changed)
    );
    assert_eq!(
        scan.file_holders(icon, &Held(Err(Unreadable::Denied))),
        Err(Unreadable::Denied)
    );
    assert!(scan.file_holders(Path::new(r"..\outside"), &empty).is_err());
}

/// A program that is just ending is in the list and has no image to tell.
#[test]
fn a_program_on_its_way_out_is_looked_at_again() {
    use std::cell::Cell;
    struct Ending(Program, Cell<u32>);
    impl crate::windows::Catalog for Ending {
        fn programs(&self) -> Answer<Vec<Program>> {
            let left = self.1.get();
            self.1.set(left.saturating_sub(1));
            Ok(if left > 0 {
                vec![self.0.clone()]
            } else {
                vec![]
            })
        }
    }
    struct Paused(Cell<std::time::Duration>);
    impl crate::windows::Wait for Paused {
        fn now(&self) -> std::time::Duration {
            self.0.get()
        }
        fn pause(&self, delay: std::time::Duration) {
            self.0.set(self.0.get() + delay);
        }
    }
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let core = r"app\bin\codex-auto-resume.exe";
    let mut program = row(&tmp, core, 2, 0);
    program.image = None;
    for (looks, answer) in [(3, Ok(vec![])), (u32::MAX, Err(Unreadable::Denied))] {
        let catalog = Ending(program.clone(), Cell::new(looks));
        let clock = Paused(Cell::default());
        let site = crate::windows::Installation {
            proof: &proof,
            catalog: &catalog,
            search: Search {
                installer: 1,
                starter: None,
                cache: None,
            },
            clock: &clock,
        };
        tmp.put(core, b"core");
        let scan = site.settled().unwrap();
        assert_eq!(scan.running_from(&tmp.path(core)), answer);
        assert!(clock.0.get() <= std::time::Duration::from_secs(2));
    }
}

/// Between the list and the look at a program its number may be another's, and a file is moved aside while it runs.
/// Neither ends an installation; what runs in the home counts as what its image says.
#[test]
fn a_listed_name_that_is_not_the_images_decides_nothing() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let named = |mut program: Program, name: &str| {
        program.name = name.into();
        program
    };
    let host = row(&tmp, r"app\bin\CodexAutoResume.exe", 2, 0);
    let elsewhere = Scratch::new();
    let list = List(vec![
        host.clone(),
        named(row(&elsewhere, "editor.exe", 3, 2), "CodexAutoResume.exe"),
        named(
            row(&tmp, r"app\bin\codex-auto-resume.exe", 4, 2),
            "editor.exe",
        ),
        named(
            row(&tmp, "CodexAutoResumeSettings.exe.old-20260102030405", 5, 0),
            "CodexAutoResumeSettings.exe",
        ),
        named(
            row(&tmp, r"app\bin\CodexAutoResume.exe", 6, 0),
            "editor.exe",
        ),
    ]);
    let search = Search {
        installer: 1,
        starter: None,
        cache: None,
    };
    let scan = observe(&proof, &list, search).unwrap();
    assert_eq!(ids(scan.occupants(Role::Watcher).unwrap()), [2, 6]);
    assert_eq!(ids(scan.occupants(Role::Dashboard).unwrap()), [5]);
    // The parent told belongs to the name told: it exempts nothing.
    assert_eq!(ids(scan.occupants(Role::Holder).unwrap()), [4, 5]);
}

/// A program that was started by a short name keeps it in what Windows says of it.
#[test]
fn a_program_started_by_a_short_name_is_the_homes_own() {
    let s = Scratch::new();
    s.put(CONFIG, "");
    const WINDOW: &str = "CodexAutoResumeSettings.exe";
    s.put(WINDOW, "never run");
    let Some(short) = car_platform::setup::short_path(&s.0) else {
        return; // this volume keeps no short names
    };
    let folder = car_platform::deployment::Folder::open(&short).unwrap();
    let lock = s.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(short.to_str().unwrap()))
        .unwrap();
    let list = List(vec![Program {
        pid: 9,
        parent: 0,
        created: Some(90),
        withheld: false,
        name: WINDOW.into(),
        image: Some(short.join(WINDOW).display().to_string()),
    }]);
    let search = Search {
        installer: 1,
        starter: None,
        cache: None,
    };
    let scan = observe(&proof, &list, search).unwrap();
    let there = [Identity {
        pid: 9,
        created: 90,
    }];
    assert_eq!(scan.running_from(&short.join(WINDOW)).unwrap(), there);
    assert_eq!(scan.occupants(Role::Dashboard).unwrap(), there);
}
