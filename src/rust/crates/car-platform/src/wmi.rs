//! Local process creation for the Dashboard and two windowless starts.
use car_machine::caught::catch;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::System::{
    Com::{
        CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
        RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
    },
    Variant::VARIANT,
    Wmi::{
        IWbemCallResult, IWbemClassObject, IWbemLocator, WBEM_E_TIMED_OUT,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_RETURN_WBEM_COMPLETE, WBEM_GENERIC_FLAG_TYPE,
        WBEM_S_TIMEDOUT, WbemLocator,
    },
};
use windows::core::{BSTR, Error, HRESULT, IUnknown, Interface, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    // Retain even a zero or negative reported ID for the caller's wording.
    Started(i64),
    Refused(i32),
    NoReply,
    Busy,
    Timeout,
    Failed,
    Invalid,
}

impl From<Error> for Answer {
    fn from(error: Error) -> Self {
        if error.code().0 == WBEM_E_TIMED_OUT.0 {
            Self::Timeout
        } else {
            Self::Failed
        }
    }
}

#[cfg(feature = "ui")]
pub(crate) fn dashboard(path: &str, args: &str, dir: &str) -> bool {
    let line = format!("{} {args}", crate::cmdline::quote_argument(path));
    matches!(create(&line, Start::Dashboard(dir)), Ok(Answer::Started(id)) if id > 0 && id <= i64::from(i32::MAX))
}

/// Only the sign-in command for this installation, as supplied by the controller.
pub fn watcher(home: &str, command: &str, timeout: Duration) -> Answer {
    if !watcher_for(home, command) {
        return Answer::Failed;
    }
    hidden(command, timeout)
}

fn watcher_for(home: &str, command: &str) -> bool {
    Path::new(home).is_absolute()
        && !command.contains('\0')
        && command.starts_with('"')
        && crate::startup::run_belongs_to(command, home)
}

/// Only the current executable's heartbeat role, writing its own record.
pub fn heartbeat(command: &str, timeout: Duration) -> Answer {
    let Ok(exe) = std::env::current_exe() else {
        return Answer::Failed;
    };
    if !own_heartbeat(&exe, command) {
        return Answer::Failed;
    }
    hidden(command, timeout)
}

fn own_heartbeat(exe: &Path, command: &str) -> bool {
    let argv = crate::cmdline::parse_command(command);
    matches!(&argv[..], [program, role, file]
        if Path::new(program) == exe && role == "heartbeat"
        && Path::new(file).ends_with("heartbeat.json")
        && crate::cmdline::quote_all(&argv) == command)
}

fn hidden(command: &str, timeout: Duration) -> Answer {
    if crate::realworld::launch_refused(&[command.into()]) {
        return Answer::Failed;
    }
    let command = command.to_owned();
    bounded(&BUSY, timeout, move |start| {
        create(&command, start).unwrap_or_else(|answer| answer)
    })
}

// Only one outstanding hidden call per process, including after its caller leaves.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Free again when its worker has let go of it, by a panic too.
struct Slot(&'static AtomicBool);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn bounded(
    busy: &'static AtomicBool,
    timeout: Duration,
    run: impl FnOnce(Start<'static>) -> Answer + Send + 'static,
) -> Answer {
    let begin = Instant::now();
    if busy.swap(true, Ordering::Acquire) {
        return Answer::Busy;
    }
    let slot = Slot(busy);
    if timeout.is_zero() {
        return Answer::Timeout;
    }
    let (reply, receive) = std::sync::mpsc::sync_channel(1);
    // The worker owns the apartment and all interfaces through their final
    // release. Neither a blocked connection nor teardown can hold the caller.
    let worker = std::thread::Builder::new().spawn(move || {
        let answer = catch(|| run(Start::Hidden(begin, timeout))).unwrap_or(Answer::Failed);
        drop(slot);
        let _ = reply.send(answer);
    });
    if worker.is_err() {
        return Answer::Failed;
    }
    let left = timeout.saturating_sub(begin.elapsed());
    let result = receive.recv_timeout(left);
    if begin.elapsed() >= timeout {
        return Answer::Timeout;
    }
    result.unwrap_or(Answer::Failed)
}

enum Start<'a> {
    #[cfg_attr(
        not(any(feature = "ui", test)),
        expect(dead_code, reason = "UI builds only")
    )]
    Dashboard(&'a str),
    Hidden(Instant, Duration),
}

impl Start<'_> {
    fn show(&self) -> i32 {
        i32::from(matches!(self, Self::Dashboard(_)))
    }

    fn remaining(&self) -> Result<i32, Answer> {
        let Self::Hidden(start, limit) = self else {
            return Ok(-1);
        };
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Answer::Timeout);
        }
        Ok(left.as_millis().clamp(1, i32::MAX as u128) as i32)
    }

    // The Dashboard keeps its synchronous calls. The hidden starts share one
    // deadline for both class lookups and the single Create request.
    fn request(
        &self,
        send: impl FnOnce(
            WBEM_GENERIC_FLAG_TYPE,
            Option<*mut Option<IWbemClassObject>>,
            Option<&mut Option<IWbemCallResult>>,
        ) -> windows::core::Result<()>,
    ) -> Result<IWbemClassObject, Answer> {
        let mut object = None;
        match self {
            Self::Dashboard(_) => send(WBEM_FLAG_RETURN_WBEM_COMPLETE, Some(&mut object), None)?,
            Self::Hidden(..) => {
                self.remaining()?;
                let mut pending = None;
                send(WBEM_FLAG_RETURN_IMMEDIATELY, None, Some(&mut pending))?;
                let call = pending.ok_or(Answer::NoReply)?;
                let wait = self.remaining()?;
                // SAFETY: the live call owns this interface. The out slot is
                // initialized to null and receives one owned COM reference.
                // The generated wrapper loses the success code WBEM_S_TIMEDOUT.
                let status = unsafe {
                    (call.vtable().GetResultObject)(call.as_raw(), wait, (&raw mut object).cast())
                };
                completion(status)?;
            }
        }
        object.ok_or(Answer::NoReply)
    }
}

fn completion(status: HRESULT) -> Result<(), Answer> {
    if status.0 == WBEM_S_TIMEDOUT.0 {
        return Err(Answer::Timeout);
    }
    status.ok().map_err(Answer::from)
}

fn decode(status: Option<i32>, pid: impl FnOnce() -> Option<i64>) -> Answer {
    match status {
        Some(0) => pid().map_or(Answer::Invalid, Answer::Started),
        // A missing return property took the refusal branch, then converted to zero.
        other => Answer::Refused(other.unwrap_or_default()),
    }
}

fn properties(mut get: impl FnMut(windows::core::PCWSTR) -> Option<VARIANT>) -> Answer {
    let status = get(w!("ReturnValue")).filter(|v| !v.is_empty());
    decode(status.as_ref().and_then(|v| i32::try_from(v).ok()), || {
        let value = get(w!("ProcessId"))?;
        match value.vt() {
            windows::Win32::System::Variant::VT_BSTR => {
                let text = BSTR::try_from(&value).ok()?.to_string();
                text.trim().parse().ok()
            }
            windows::Win32::System::Variant::VT_EMPTY
            | windows::Win32::System::Variant::VT_NULL => None,
            _ => i64::try_from(&value).ok(),
        }
    })
}

// As rpcdce.h names them.
const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

fn create(line: &str, start: Start<'_>) -> Result<Answer, Answer> {
    start.remaining()?;
    let _apartment = crate::win::Apartment::sta()?;
    let empty = BSTR::new();
    // SAFETY: COM interfaces and their variants stay in this apartment.
    // Each call borrows live inputs and writes into fresh output slots.
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let services = locator.ConnectServer(
            &BSTR::from(r"ROOT\CIMV2"),
            &empty,
            &empty,
            &empty,
            0,
            &empty,
            None,
        )?;
        // The service starts a program only as its caller. A connection's default lets it see who that is, and every
        // start is then refused.
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        let class = |name: &BSTR| {
            start.request(|flags, out, call| {
                services.GetObject(name, flags, None, out, call.map(std::ptr::from_mut))
            })
        };
        let process = BSTR::from("Win32_Process");
        let mut signature = None;
        let mut output = None;
        class(&process)?.GetMethod(w!("Create"), 0, &mut signature, &mut output)?;
        let input = signature.ok_or(Answer::Invalid)?.SpawnInstance(0)?;
        let show = class(&BSTR::from("Win32_ProcessStartup"))?.SpawnInstance(0)?;
        show.Put(w!("ShowWindow"), 0, &VARIANT::from(start.show()), 0)?;
        input.Put(w!("CommandLine"), 0, &VARIANT::from(line), 0)?;
        if let Start::Dashboard(dir) = start {
            input.Put(w!("CurrentDirectory"), 0, &VARIANT::from(dir), 0)?;
        }
        input.Put(
            w!("ProcessStartupInformation"),
            0,
            &VARIANT::from(show.cast::<IUnknown>()?),
            0,
        )?;
        let method = BSTR::from("Create");
        let result = start.request(|flags, out, call| {
            services.ExecMethod(
                &process,
                &method,
                flags,
                None,
                &input,
                out,
                call.map(std::ptr::from_mut),
            )
        })?;
        Ok(properties(|name| {
            let mut value = VARIANT::default();
            result.Get(name, 0, &mut value, None, None).ok()?;
            Some(value)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only on GitHub's runners: a real start, of a program of Windows' own that ends by itself.
    #[test]
    fn windows_lets_the_caller_start_a_program() {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            eprintln!("not a runner: no program is started");
            return;
        }
        static SLOT: AtomicBool = AtomicBool::new(false);
        let whoami = crate::cmdline::quote_argument(r"C:\Windows\System32\whoami.exe");
        let answer = bounded(&SLOT, Duration::from_secs(60), move |start| {
            create(&whoami, start).unwrap_or_else(|answer| answer)
        });
        assert!(
            matches!(answer, Answer::Started(id) if id > 0),
            "{answer:?}"
        );
    }

    #[cfg(feature = "ui")]
    #[test]
    fn a_different_apartment_can_call() {
        static SLOT: AtomicBool = AtomicBool::new(false);
        let _caller = crate::win::Apartment::mta().unwrap();
        assert_eq!(
            bounded(&SLOT, Duration::from_secs(5), |_| {
                let _entry = crate::win::Apartment::sta().unwrap();
                Answer::Started(71)
            }),
            Answer::Started(71)
        );
    }

    #[test]
    fn an_occupied_slot_never_reports_an_unanswered_request() {
        static SLOT: AtomicBool = AtomicBool::new(true);
        for _ in 0..4 {
            let result = bounded(&SLOT, Duration::from_secs(30), |_| {
                panic!("unexpected start")
            });
            assert_eq!(result, Answer::Busy);
            assert!(SLOT.load(Ordering::Acquire));
        }
    }

    #[test]
    fn a_worker_that_panics_answers_failed_and_frees_its_slot() {
        static SLOT: AtomicBool = AtomicBool::new(false);
        let limit = Duration::from_secs(30);
        assert_eq!(
            bounded(&SLOT, limit, |_| panic!("inside the worker")),
            Answer::Failed
        );
        assert_eq!(
            bounded(&SLOT, limit, |_| Answer::Started(5)),
            Answer::Started(5)
        );
    }

    #[test]
    fn a_blocked_connection_cannot_submit_or_collect_workers() {
        static SLOT: AtomicBool = AtomicBool::new(false);
        let (release, wait) = std::sync::mpsc::channel();
        let (done, result) = std::sync::mpsc::channel();
        let answer = bounded(&SLOT, Duration::from_millis(150), move |start| {
            let _ = wait.recv_timeout(Duration::from_secs(15));
            let response = start.request(|_, _, _| panic!("late submission"));
            done.send(response.err()).unwrap();
            Answer::Started(23)
        });
        assert_eq!(answer, Answer::Timeout);
        assert_eq!(
            bounded(&SLOT, Duration::from_secs(1), |_| panic!("second worker")),
            Answer::Busy
        );
        release.send(()).unwrap();
        assert_eq!(
            result.recv_timeout(Duration::from_secs(5)),
            Ok(Some(Answer::Timeout))
        );
    }

    #[cfg(feature = "ui")]
    mod pending {
        use super::*;
        use windows::Win32::System::Wmi::{IWbemCallResult_Impl, IWbemServices};

        #[windows::core::implement(IWbemCallResult)]
        struct Pending(std::sync::mpsc::Sender<i32>);

        impl IWbemCallResult_Impl for Pending_Impl {
            fn GetResultObject(&self, wait: i32) -> windows::core::Result<IWbemClassObject> {
                let _ = self.0.send(wait);
                Err(windows::Win32::Foundation::E_FAIL.into())
            }
            fn GetResultString(&self, _: i32) -> windows::core::Result<BSTR> {
                Err(Error::empty())
            }
            fn GetResultServices(&self, _: i32) -> windows::core::Result<IWbemServices> {
                Err(Error::empty())
            }
            fn GetCallStatus(&self, _: i32) -> windows::core::Result<i32> {
                Err(Error::empty())
            }
        }

        #[test]
        fn a_pending_call_is_read_once_with_the_remaining_budget() {
            let start = Start::Hidden(
                Instant::now() - Duration::from_secs(10),
                Duration::from_secs(30),
            );
            let (sent, answers) = std::sync::mpsc::channel();
            let answer = start.request(|_, _, call| {
                *call.unwrap() = Some(Pending(sent).into());
                Ok(())
            });
            assert_eq!(answer.err(), Some(Answer::Failed));
            let waits: Vec<_> = answers.iter().collect();
            assert!(matches!(waits.as_slice(), [1..=20000]));
        }
    }

    #[test]
    fn late_creation_is_not_repeated_or_accepted() {
        static SLOT: AtomicBool = AtomicBool::new(false);
        let (send, calls) = std::sync::mpsc::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let answer = bounded(&SLOT, Duration::from_secs(3), move |start| {
            let _ = start.request(|_, _, _| {
                send.send(1).unwrap();
                let _ = wait.recv_timeout(Duration::from_secs(15));
                Ok(())
            });
            Answer::Started(23)
        });
        assert_eq!(answer, Answer::Timeout);
        release.send(()).unwrap();
        assert_eq!(calls.iter().collect::<Vec<_>>(), [1]);
        // A fresh call has its own reply, even if the previous one finished late.
        let end = Instant::now() + Duration::from_secs(5);
        while SLOT.load(Ordering::Acquire) && Instant::now() < end {
            std::thread::yield_now();
        }
        assert_eq!(
            bounded(&SLOT, Duration::from_secs(5), |_| Answer::Started(27)),
            Answer::Started(27)
        );
    }

    #[test]
    fn malformed_results_keep_the_reference_exit_and_pid() {
        assert_eq!(decode(Some(0), || Some(0)), Answer::Started(0));
        assert_eq!(decode(None, || panic!()), Answer::Refused(0));
    }

    #[test]
    fn only_success_reads_the_pid_property() {
        assert_eq!(decode(Some(0), || Some(41)), Answer::Started(41));
        assert_eq!(decode(Some(21), || panic!()), Answer::Refused(21));
        for (value, expected) in [
            (VARIANT::default(), Answer::Invalid),
            (VARIANT::from("bad"), Answer::Invalid),
            (VARIANT::from("-25"), Answer::Started(-25)),
            (VARIANT::from(0), Answer::Started(0)),
            (VARIANT::from(117), Answer::Started(117)),
        ] {
            let mut values = [VARIANT::from(0), value].into_iter();
            assert_eq!(properties(|_| values.next()), expected);
        }
        assert_eq!(properties(|_| None), Answer::Refused(0));
        let mut status = Some(VARIANT::from(0));
        assert_eq!(properties(|_| status.take()), Answer::Invalid);
    }

    #[test]
    fn deadlines_and_missing_replies_are_distinct() {
        let hidden = Start::Hidden(Instant::now(), Duration::from_secs(30));
        assert_eq!(hidden.show(), 0);
        let dashboard = Start::Dashboard("here");
        assert_eq!(dashboard.show(), 1);
        for start in [dashboard, hidden] {
            let result = start.request(|flags, object, call| {
                let timed = start.show() == 0;
                assert_eq!(flags == WBEM_FLAG_RETURN_IMMEDIATELY, timed);
                assert_eq!((object.is_some(), call.is_some()), (!timed, timed));
                Ok(())
            });
            assert_eq!(result.err(), Some(Answer::NoReply));
        }
        let expired = Start::Hidden(Instant::now(), Duration::ZERO);
        assert_eq!(
            expired.request(|_, _, _| panic!()).err(),
            Some(Answer::Timeout)
        );
        for code in [WBEM_S_TIMEDOUT, WBEM_E_TIMED_OUT] {
            assert_eq!(completion(HRESULT(code.0)), Err(Answer::Timeout));
        }
        assert_eq!(
            completion(windows::Win32::Foundation::E_FAIL),
            Err(Answer::Failed)
        );
    }

    #[test]
    fn the_controller_command_only_qualifies_for_its_own_home() {
        let home = r"C:\My App\test home";
        let command = crate::startup::host_command(home);
        assert!(watcher_for(home, &command));
        assert!(!watcher_for(r"C:\My App\other", &command));
        assert!(!watcher_for(home, &format!("{command} --outside")));
        assert!(!watcher_for(home, &format!("{command}\0")));
    }

    #[test]
    fn only_the_current_program_and_record_qualify() {
        let exe = Path::new(r"C:\My App\test.exe");
        let command = r#""C:\My App\test.exe" "heartbeat" "C:\T\heartbeat.json""#;
        assert!(own_heartbeat(exe, command));
        for change in ["test.exe", "heartbeat.json", "heartbeat"] {
            assert!(!own_heartbeat(exe, &command.replacen(change, "other", 1)));
        }
        assert_eq!(watcher(r"C:\T", command, Duration::ZERO), Answer::Failed);
    }
}
