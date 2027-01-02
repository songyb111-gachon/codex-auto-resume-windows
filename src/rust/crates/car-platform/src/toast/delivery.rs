//! One worker, one deadline. Retry only an unregistered class or an explicit rejection.
//! An ambiguous failure could mean Windows already accepted the notice.
use super::{Request, refused};
use crate::spawn::{Spawn, SpawnError, Starter, Stream, SystemStarter};
use crate::{pwsh, win::Apartment};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    REGDB_E_CLASSNOTREG, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_REJECTED,
};
use windows::core::HRESULT;

// The historical command recorded independently by car-harness. Only the environment carries data.
const SCRIPT: &str = "
$ErrorActionPreference = 'Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType=WindowsRuntime] | Out-Null
$doc = New-Object Windows.Data.Xml.Dom.XmlDocument
$doc.LoadXml($env:CODEX_AUTO_RESUME_ARG_XML)
$toast = New-Object Windows.UI.Notifications.ToastNotification $doc
if ($env:CODEX_AUTO_RESUME_ARG_SILENT -eq '1') { $toast.SuppressPopup = $true }
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($env:CODEX_AUTO_RESUME_ARG_AUMID).Show($toast)
";

// The non-UI MTA guard owns COM on this worker. Catch inside the WinRT scope so it
// balances RoInitialize even on unwind. Release all interfaces, including error
// information, before leaving the apartment and starting any fallback.
fn in_apartment(
    call: impl FnOnce() -> windows::core::Result<bool>,
) -> Option<Result<bool, HRESULT>> {
    let _apartment = Apartment::for_connectivity()?;
    crate::presence::with_winrt(|| {
        car_machine::caught::catch(|| call().map_err(|error| error.code())).ok()
    })
}

impl Request {
    pub(super) fn deliver(self) -> bool {
        self.deliver_with(
            refused(),
            Instant::now,
            || self.prepare(),
            |(notifier, toast)| notifier.Show(&toast),
            pwsh::executable,
            |spawn, left| SystemStarter.run(spawn, left),
        )
    }

    fn deliver_with<T>(
        &self,
        blocked: bool,
        now: impl Fn() -> Instant,
        prepare: impl FnOnce() -> windows::core::Result<T>,
        show: impl FnOnce(T) -> windows::core::Result<()>,
        shell: impl FnOnce() -> Option<PathBuf>,
        run: impl FnOnce(&Spawn, Duration) -> Result<i32, SpawnError>,
    ) -> bool {
        if blocked || now() >= self.deadline {
            return false;
        }
        let result = in_apartment(|| {
            let prepared = prepare()?;
            if now() >= self.deadline {
                return Ok(false);
            }
            show(prepared)?;
            Ok(true)
        });
        match result {
            Some(Ok(shown)) => shown,
            Some(Err(REGDB_E_CLASSNOTREG | RPC_E_CALL_REJECTED | RPC_E_SERVERCALL_REJECTED)) => {
                if now() >= self.deadline {
                    return false;
                }
                let Some(command) = self.command(shell) else {
                    return false;
                };
                let left = self.deadline.saturating_duration_since(now());
                !left.is_zero() && matches!(run(&command, left), Ok(0))
            }
            _ => false,
        }
    }

    fn command(&self, shell: impl FnOnce() -> Option<PathBuf>) -> Option<Spawn> {
        let values = [
            ("XML", Some(self.xml.as_str())),
            ("AUMID", Some(self.id.as_str())),
            ("SILENT", Some("1")),
        ];
        let args = if self.quiet {
            &values[..]
        } else {
            &values[..2]
        };
        Some(
            Spawn::new(pwsh::script_argv(&shell()?.to_string_lossy(), SCRIPT))
                .with_env(pwsh::environment(args).ok()?)
                .with_streams(Stream::Null, Stream::Null, Stream::Null),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast::Workers;
    use std::cell::Cell;
    use std::sync::{OnceLock, mpsc};
    use windows::Win32::Foundation::{
        E_ACCESSDENIED, E_FAIL, E_INVALIDARG, ERROR_NOT_FOUND, RPC_E_CHANGED_MODE,
        RPC_E_DISCONNECTED,
    };

    const XML: &str = r#"<toast launch="codex-auto-resume:open?page=overview" activationType="protocol"><visual><binding template="ToastGeneric"><text>알림 &amp; 😀</text></binding></visual></toast>"#;
    const LIMIT: Duration = Duration::from_secs(20);

    fn shell() -> Option<PathBuf> {
        Some("recorder".into())
    }

    fn request(start: Instant, quiet: bool) -> Request {
        Request {
            xml: XML.into(),
            id: crate::startup::AUMID.into(),
            quiet,
            deadline: start + LIMIT,
        }
    }

    #[test]
    fn only_explicit_rejections_and_missing_classes_replay_the_same_notice() {
        let start = Instant::now();
        for (code, retry) in [
            (REGDB_E_CLASSNOTREG, true),
            (RPC_E_CALL_REJECTED, true),
            (RPC_E_SERVERCALL_REJECTED, true),
            (E_ACCESSDENIED, false),
            (HRESULT::from_win32(ERROR_NOT_FOUND.0), false),
            (E_INVALIDARG, false),
            (RPC_E_DISCONNECTED, false),
            (E_FAIL, false),
        ] {
            for quiet in [false, true] {
                for fail_in_show in [false, true] {
                    let time = Cell::new(start);
                    let reject = || {
                        time.set(start + Duration::from_secs(7));
                        Err(windows::core::Error::from_hresult(code))
                    };
                    let mut args = vec![
                        ("CODEX_AUTO_RESUME_ARG_XML", XML),
                        ("CODEX_AUTO_RESUME_ARG_AUMID", "CodexAutoResume.Watcher"),
                    ];
                    if quiet {
                        args.push(("CODEX_AUTO_RESUME_ARG_SILENT", "1"));
                    }
                    let mut called = false;
                    let mut shown = false;
                    let answer = request(start, quiet).deliver_with(
                        false,
                        || time.get(),
                        || if fail_in_show { Ok(()) } else { reject() },
                        |()| {
                            shown = true;
                            reject()
                        },
                        shell,
                        |spawn, left| {
                            assert!(Apartment::sta().is_ok());
                            let values: Vec<_> = spawn
                                .env()
                                .unwrap()
                                .iter()
                                .filter_map(|(key, value)| {
                                    let key = key.to_str()?;
                                    key.starts_with(pwsh::PREFIX)
                                        .then(|| (key, value.to_str().unwrap()))
                                })
                                .collect();
                            let line = pwsh::script_argv("recorder", SCRIPT);
                            assert_eq!(
                                (spawn.argv(), values, left),
                                (line.as_slice(), args, Duration::from_secs(13))
                            );
                            assert!(matches!(
                                (&spawn.stdin, &spawn.stdout, &spawn.stderr),
                                (Stream::Null, Stream::Null, Stream::Null)
                            ));
                            called = true;
                            Ok(0)
                        },
                    );
                    assert_eq!(
                        (shown, called, answer),
                        (fail_in_show, retry, retry),
                        "{code:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_guard_and_deadline_are_final_at_every_boundary() {
        for (blocked, expired_at, expected) in [
            (true, 3, (false, vec![])),
            (false, 0, (false, vec![])),
            (false, 1, (false, vec!["prepare"])),
            (false, 2, (false, vec!["prepare", "show"])),
            (false, 3, (false, vec!["prepare", "show", "lookup"])),
            (
                false,
                4,
                (true, vec!["prepare", "show", "lookup", "script"]),
            ),
        ] {
            let start = Instant::now();
            let log = std::cell::RefCell::new(Vec::new());
            let answer = request(start, false).deliver_with(
                blocked,
                || {
                    if log.borrow().len() >= expired_at {
                        start + LIMIT
                    } else {
                        start
                    }
                },
                || {
                    log.borrow_mut().push("prepare");
                    Ok(())
                },
                |()| {
                    log.borrow_mut().push("show");
                    Err(RPC_E_CALL_REJECTED.into())
                },
                || {
                    log.borrow_mut().push("lookup");
                    shell()
                },
                |_, _| {
                    log.borrow_mut().push("script");
                    Ok(0)
                },
            );
            assert_eq!((answer, log.into_inner()), expected);
        }
    }

    #[test]
    fn script_failures_are_final() {
        for (available, error) in [
            (true, Ok(1)),
            (false, Ok(0)),
            (true, Err(SpawnError::Timeout)),
        ] {
            let mut called = false;
            let answer = request(Instant::now(), false).deliver_with(
                false,
                Instant::now,
                || Err(REGDB_E_CLASSNOTREG.into()),
                |()| unreachable!(),
                || available.then(|| "recorder".into()),
                |_, _| {
                    called = true;
                    error
                },
            );
            assert_eq!((called, answer), (available, false));
        }
    }

    struct Interface<'a>(&'a Cell<bool>);

    impl Drop for Interface<'_> {
        fn drop(&mut self) {
            self.0
                .set(Apartment::sta().err().map(|e| e.code()) == Some(RPC_E_CHANGED_MODE));
        }
    }

    fn batch(count: usize) {
        let (finished, exit) = mpsc::channel::<()>();
        let worker = OnceLock::new();
        let workers = Workers::new(move |request| {
            let _held = &finished;
            let current = std::thread::current().id();
            let released = Cell::new(false);
            let shown = request.deliver_with(
                false,
                Instant::now,
                || Ok(Interface(&released)),
                |_| {
                    if request.quiet {
                        panic!("failed delivery")
                    } else {
                        Ok(())
                    }
                },
                || unreachable!(),
                |_, _| unreachable!(),
            );
            *worker.get_or_init(|| current) == current
                && released.get()
                && Apartment::sta().is_ok()
                && shown != request.quiet
        });
        for index in 0..count {
            assert!(workers.submit(request(Instant::now(), index == 0)));
        }
        drop(workers);
        assert_eq!(
            exit.recv_timeout(LIMIT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn one_worker_releases_every_interface_and_apartment_even_on_unwind() {
        batch(1000);
    }

    #[test]
    #[ignore = "run alone to count process handles"]
    fn a_thousand_deliveries_leave_no_handles() {
        // The channel disconnects when the worker drops its last reference.
        // Windows can still be releasing thread resources at that point.
        fn settled_count() -> u32 {
            let end = Instant::now() + Duration::from_secs(2);
            let mut last = crate::win::handle_count().unwrap();
            loop {
                std::thread::sleep(Duration::from_millis(50));
                let current = crate::win::handle_count().unwrap();
                if last == current {
                    return current;
                }
                assert!(Instant::now() < end, "handle count did not settle");
                last = current;
            }
        }
        batch(10);
        let before = settled_count();
        batch(1000);
        assert_eq!(settled_count(), before);
    }
}
