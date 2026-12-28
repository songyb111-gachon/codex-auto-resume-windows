//! Native desktop toasts. Only the worker touches WinRT, never a recovery or UI thread.
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{IToastNotificationFactory, IToastNotificationManagerStatics};
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::Win32::System::WinRT::{RoActivateInstance, RoGetActivationFactory};
use windows::core::{HSTRING, Interface, RuntimeName, Type};

/// A nonempty value forbids Show. An absolute path also records each attempt for the test harness.
pub const NO_REAL_TOAST: &str = "CAR_NO_REAL_TOAST";

pub(crate) fn refused() -> bool {
    let Some(record) = std::env::var_os(NO_REAL_TOAST).filter(|value| !value.is_empty()) else {
        return false;
    };
    let record = PathBuf::from(record);
    if record.is_absolute() {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&record)
        {
            let _ = file.write_all(b"toast\n");
        }
    }
    true
}

/// The surface owns the wording and XML. Only successful delivery answers true.
pub trait ToastSink {
    fn available(&self) -> bool {
        true
    }
    fn show(&self, xml: &str, id: &str, quiet: bool, timeout: Duration) -> bool;
}

pub struct Native;

struct Request {
    xml: String,
    id: String,
    quiet: bool,
    deadline: Instant,
}

impl Request {
    fn prepare(&self) -> windows::core::Result<(ToastNotifier, ToastNotification)> {
        // The generated static methods cache factories across RoUninitialize. Acquire fresh
        // references in this apartment instead, just as the presence probes do.
        // SAFETY: the runtime class names and interfaces come from the generated bindings.
        // The document lives through the factory call. Each successful out pointer is owned once.
        let toast = unsafe {
            let document: XmlDocument =
                RoActivateInstance(&HSTRING::from(XmlDocument::NAME))?.cast()?;
            document.LoadXml(&HSTRING::from(&self.xml))?;
            let factory: IToastNotificationFactory =
                RoGetActivationFactory(&HSTRING::from(ToastNotification::NAME))?;
            let mut result = std::ptr::null_mut();
            (factory.vtable().CreateToastNotification)(
                factory.as_raw(),
                document.as_raw(),
                &mut result,
            )
            .ok()?;
            ToastNotification::from_abi(result)?
        };
        if self.quiet {
            toast.SetSuppressPopup(true)?;
        }
        // SAFETY: the ID outlives its borrowed HSTRING handle. The factory hands out one
        // reference to the default notifier interface, released with the returned value.
        let notifier = unsafe {
            let factory: IToastNotificationManagerStatics =
                RoGetActivationFactory(&HSTRING::from(ToastNotificationManager::NAME))?;
            let id = HSTRING::from(&self.id);
            let mut result = std::ptr::null_mut();
            (factory.vtable().CreateToastNotifierWithId)(
                factory.as_raw(),
                std::mem::transmute_copy(&id),
                &mut result,
            )
            .ok()?;
            ToastNotifier::from_abi(result)?
        };
        Ok((notifier, toast))
    }

    fn deliver(self) -> bool {
        crate::presence::with_winrt(|| {
            let prepared = self.prepare();
            Some(
                !refused()
                    && Instant::now() < self.deadline
                    && prepared.is_ok_and(|(notifier, toast)| notifier.Show(&toast).is_ok()),
            )
        })
        .unwrap_or_else(|| {
            // Even an apartment initialization failure counts as a prohibited attempt.
            let _ = refused();
            false
        })
    }
}

struct Worker {
    send: mpsc::SyncSender<(Request, mpsc::SyncSender<bool>)>,
    active: Arc<Mutex<Option<Instant>>>,
}

impl Worker {
    // One active call and at most one waiting. An expired call cannot be interrupted inside
    // Windows. Refuse further work immediately until it returns. Never replay a stale copy.
    fn start(deliver: impl Fn(Request) -> bool + Send + 'static) -> Option<Self> {
        let (send, receive) = mpsc::sync_channel::<(Request, mpsc::SyncSender<bool>)>(1);
        let active = Arc::new(Mutex::new(None));
        let running = active.clone();
        std::thread::Builder::new()
            .name("toast".into())
            .spawn(move || {
                for (request, reply) in receive {
                    *running.lock().unwrap() = Some(request.deadline);
                    let shown = Instant::now() < request.deadline && deliver(request);
                    *running.lock().unwrap() = None;
                    let _ = reply.send(shown);
                }
            })
            .ok()?;
        Some(Self { send, active })
    }

    fn submit(&self, request: Request) -> bool {
        if self
            .active
            .lock()
            .unwrap()
            .is_some_and(|end| Instant::now() >= end)
        {
            return false;
        }
        let deadline = request.deadline;
        let (reply, answer) = mpsc::sync_channel(1);
        self.send.try_send((request, reply)).is_ok()
            && answer
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or(false)
    }
}

impl ToastSink for Native {
    fn show(&self, xml: &str, id: &str, quiet: bool, timeout: Duration) -> bool {
        static WORKER: OnceLock<Option<Worker>> = OnceLock::new();
        let deadline = Instant::now() + timeout;
        WORKER
            .get_or_init(|| Worker::start(Request::deliver))
            .as_ref()
            .is_some_and(|worker| {
                worker.submit(Request {
                    xml: xml.into(),
                    id: id.into(),
                    quiet,
                    deadline,
                })
            })
    }
}

#[cfg(test)]
mod tests;
