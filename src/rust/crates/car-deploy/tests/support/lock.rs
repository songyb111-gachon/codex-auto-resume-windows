use super::*;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CHILD: &str = "CAR_DEPLOY_TEST_MUTEX";
fn ready_file(id: u32) -> std::path::PathBuf {
    car_platform::setup::temp().join(format!("car-deploy-ready-{id}"))
}

#[test]
fn holder() {
    let Ok(name) = std::env::var(CHILD) else {
        return;
    };
    let mutex = Installer::scratch(&name);
    let _lock = mutex.enter(|_| Ok(())).unwrap();
    if std::env::var_os("CAR_DEPLOY_TEST_RETURN").is_some() {
        return;
    }
    let id = name
        .strip_prefix(r"Local\car-deploy-test-")
        .unwrap()
        .parse()
        .unwrap();
    let _ready = std::fs::File::create_new(ready_file(id)).unwrap();
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_competitor_cannot_enter_and_a_dead_owner_requires_reconciliation() {
    assert_eq!(INSTALL_MUTEX, r"Local\CodexAutoResume.Install");
    let name = format!(r"Local\car-deploy-test-{}", std::process::id());
    let mutex = Installer::scratch(&name);
    let first = mutex
        .enter(|abandoned| {
            assert!(!abandoned);
            Ok(())
        })
        .unwrap();
    {
        let _nested = mutex.enter(|_| Ok(())).unwrap();
    }
    std::thread::scope(|scope| {
        scope.spawn(|| {
            assert!(matches!(
                mutex.enter(|_| panic!("busy")),
                Err(EnterError::Refused(Refusal::Busy))
            ))
        });
    });
    drop(first);
    let ready = ready_file(std::process::id());
    assert!(!ready.exists());
    let mut child = Command::new(std::env::current_exe().unwrap())
        .creation_flags(0x08000000)
        .args(["--exact", "transaction::tests::holder"])
        .env(CHILD, &name)
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !ready.exists() && start.elapsed() < Duration::from_secs(40) {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let started = ready.exists();
    let busy = matches!(
        mutex.enter(|_| Ok(())),
        Err(EnterError::Refused(Refusal::Busy))
    );
    let _ = child.kill();
    child.wait().unwrap();
    if started {
        std::fs::remove_file(&ready).unwrap();
    }
    assert!(started, "worker could not open the scratch mutex");
    assert!(busy);
    let failed = mutex.enter(|abandoned| {
        assert!(abandoned);
        Err(Unreadable::Invalid)
    });
    assert!(matches!(
        failed,
        Err(EnterError::Recheck(Unreadable::Invalid))
    ));
    let again = Command::new(std::env::current_exe().unwrap())
        .creation_flags(0x08000000)
        .args(["--exact", "transaction::tests::holder"])
        .env(CHILD, &name)
        .env("CAR_DEPLOY_TEST_RETURN", "1")
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(again.success(), "a fresh process must be able to re-enter");
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _again = mutex
                .enter(|abandoned| {
                    assert!(!abandoned);
                    Ok(())
                })
                .unwrap();
        });
    });
}

#[test]
fn an_abandoned_thread_cannot_skip_the_recheck() {
    let name = format!(r"Local\car-deploy-test-thread-{}", std::process::id());
    let mutex = Installer::scratch(&name);
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let locked = mutex.enter(|_| Ok(())).unwrap();
                std::mem::forget(locked);
            })
            .join()
            .unwrap();
    });
    let result = mutex.enter(|abandoned| {
        assert!(abandoned);
        Err(Unreadable::Changed)
    });
    assert!(matches!(
        result,
        Err(EnterError::Recheck(Unreadable::Changed))
    ));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _again = mutex
                .enter(|abandoned| {
                    assert!(!abandoned);
                    Ok(())
                })
                .unwrap();
        });
    });
}

/// The script of an older version's Install another version holds the lock on its own thread, waits for the event and
/// lets go. The lock comes here before anybody who only looks, and goes back to the script at the end.
#[test]
fn a_lock_that_is_let_go_for_the_event_is_taken_and_one_that_is_kept_is_busy() {
    let id = std::process::id();
    let mutex = Installer::scratch(&format!(r"Local\car-deploy-test-let-{id}"));

    let mut event = car_platform::sync::DemoEvent::new(&format!("car-deploy-let-{id}")).unwrap();
    let name = event.name.clone();
    event.enter().unwrap();
    let raised = || {
        let until = Instant::now() + Duration::from_secs(10);
        while !event.taken() {
            assert!(Instant::now() < until, "nothing said that it waits");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    drop(mutex.let_in(&name).expect("nobody holds it"));
    raised();
    for keeps in [false, true] {
        let held = mutex.enter(|_| Ok(())).unwrap();
        std::thread::scope(|scope| {
            let let_in = scope.spawn(|| {
                let taken = mutex.let_in(&name);
                taken.is_some() && mutex.enter(|_| Ok(())).is_ok()
            });
            raised();
            let kept = keeps.then_some(held);
            assert_eq!(let_in.join().unwrap(), !keeps);
            drop(kept);
        });
        // The script takes it back on its own thread.
        let _back = mutex.enter(|_| Ok(())).unwrap();
    }
}
