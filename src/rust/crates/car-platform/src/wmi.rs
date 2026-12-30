//! Local process creation for the Dashboard and two windowless starts.
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::System::{
    Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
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
    Started(u32),
    Refused(u32),
    NoReply,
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
    matches!(create(&line, Start::Dashboard(dir)), Ok(Answer::Started(_)))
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
    create(command, Start::Hidden(Instant::now(), timeout)).unwrap_or_else(|answer| answer)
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
            Option<*mut Option<IWbemCallResult>>,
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

fn decode(status: Option<i32>, pid: impl FnOnce() -> Option<i32>) -> Answer {
    match status {
        Some(0) => match pid() {
            Some(id) if id > 0 => Answer::Started(id as u32),
            _ => Answer::Invalid,
        },
        Some(number) if number > 0 => Answer::Refused(number as u32),
        _ => Answer::Invalid,
    }
}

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
        let class = |name: &BSTR| {
            start.request(|flags, out, call| services.GetObject(name, flags, None, out, call))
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
        let result = start.request(|flags, out, call| {
            services.ExecMethod(
                &process,
                &BSTR::from("Create"),
                flags,
                None,
                &input,
                out,
                call,
            )
        })?;
        let number = |name| {
            let mut value = VARIANT::default();
            result.Get(name, 0, &mut value, None, None).ok()?;
            i32::try_from(&value).ok()
        };
        Ok(decode(number(w!("ReturnValue")), || {
            number(w!("ProcessId"))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_success_needs_a_positive_pid() {
        assert_eq!(decode(Some(0), || Some(41)), Answer::Started(41));
        assert_eq!(decode(Some(21), || panic!()), Answer::Refused(21));
        assert_eq!(decode(None, || panic!()), Answer::Invalid);
        for pid in [None, Some(-1), Some(0)] {
            assert_eq!(decode(Some(0), || pid), Answer::Invalid);
        }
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
