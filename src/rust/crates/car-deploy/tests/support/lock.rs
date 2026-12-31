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
