//! Native desktop toasts. Only the worker touches WinRT, never a recovery or UI thread.
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};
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
}

mod delivery;

#[derive(Default)]
struct Deadlines {
    running: Option<Instant>,
    waiting: Option<Instant>,
}

impl Deadlines {
    fn expired_at(&self, now: Instant) -> bool {
        self.running.is_some_and(|end| now >= end) && self.waiting.is_none_or(|end| now >= end)
    }
}

struct Worker {
    space: Arc<std::sync::Condvar>,
    send: mpsc::SyncSender<(Request, mpsc::SyncSender<bool>)>,
    active: Arc<Mutex<Deadlines>>,
}

impl Worker {
    fn start(deliver: Delivery) -> Option<Self> {
        Self::start_with(deliver, Instant::now)
    }

    fn start_with(deliver: Delivery, now: impl Fn() -> Instant + Send + 'static) -> Option<Self> {
        // Reserve the running slot at admission, even before the new thread
        // wakes. Only one further request may wait behind it.
        let (send, receive) = mpsc::sync_channel::<(Request, mpsc::SyncSender<bool>)>(2);
        let active = Arc::new(Mutex::new(Deadlines::default()));
        let running = active.clone();
        let space = Arc::new(std::sync::Condvar::new());
        let freed = space.clone();
        car_machine::stack::try_spawn_deep("toast", move || {
            let _ = car_machine::caught::catch(|| {
                for (request, reply) in receive {
                    let deadline = request.deadline;
                    let shown = now() < deadline
                        && car_machine::caught::catch(|| deliver(request)).unwrap_or(false);
                    let mut call = running.lock().unwrap_or_else(PoisonError::into_inner);
                    let finished = now();
                    freed.notify_all();
                    if call.expired_at(finished) {
                        break;
                    }
                    call.running = call.waiting.take();
                    drop(call);
                    if finished < deadline {
                        let _ = reply.send(shown);
                    }
                }
            });
        })
        .ok()?;
        Some(Self {
            send,
            active,
            space,
        })
    }

    fn enqueue(&self, request: Request, reply: mpsc::SyncSender<bool>, now: Instant) -> bool {
        // Admission and retirement share a lock, never held across delivery.
        let mut call = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let deadline = request.deadline;
        if deadline <= now || call.waiting.is_some() || call.running.is_some_and(|end| end <= now) {
            return false;
        }
        if self.send.try_send((request, reply)).is_err() {
            return false;
        }
        if call.running.is_some() {
            call.waiting = Some(deadline);
        } else {
            call.running = Some(deadline);
        }
        true
    }

    fn stalled(&self, now: Instant) -> bool {
        self.active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .running
            .is_some_and(|end| now >= end)
    }
}

const MAX_WORKERS: usize = 3;

type Delivery = Arc<dyn Fn(Request) -> bool + Send + Sync>;

struct Workers {
    current: Mutex<Option<Worker>>,
    // Exactly one reference here and one per live worker. Only the holder of current
    // can add a reference. Returning from the thread releases its slot even on unwind.
    deliver: Delivery,
}

impl Workers {
    fn new(deliver: impl Fn(Request) -> bool + Send + Sync + 'static) -> Self {
        Self {
            current: Mutex::new(None),
            deliver: Arc::new(deliver),
        }
    }

    fn submit(&self, request: Request) -> bool {
        let deadline = request.deadline;
        let (reply, answer) = mpsc::sync_channel(1);
        self.dispatch(request, reply, Instant::now, Worker::start)
            && answer
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or(false)
    }

    fn dispatch(
        &self,
        request: Request,
        reply: mpsc::SyncSender<bool>,
        now: impl Fn() -> Instant,
        start: impl FnOnce(Delivery) -> Option<Worker>,
    ) -> bool {
        let mut start = Some(start);
        loop {
            let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
            let checked = now();
            if request.deadline <= checked {
                return false;
            }
            if current
                .as_ref()
                .is_none_or(|worker| worker.stalled(checked))
                && Arc::strong_count(&self.deliver) <= MAX_WORKERS
                && let Some(replacement) =
                    start.take().and_then(|start| start(self.deliver.clone()))
            {
                // Dropping the sender lets the old receiver drain its accepted
                // work. On start failure it may already have recovered.
                *current = Some(replacement);
            }
            let Some(worker) = current.as_ref() else {
                return false;
            };
            let active = worker.active.clone();
            let call = active.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(end) = call
                .running
                .filter(|end| *end > checked && call.waiting.is_some())
            else {
                drop(call);
                return worker.enqueue(request, reply, now());
            };
            // Wait outside the pool lock. No request has been handed to a worker yet.
            let space = worker.space.clone();
            drop(current);
            let left = end.min(request.deadline).saturating_duration_since(now());
            drop(
                space
                    .wait_timeout(call, left)
                    .unwrap_or_else(PoisonError::into_inner),
            );
        }
    }
}

impl ToastSink for Native {
    fn show(&self, xml: &str, id: &str, quiet: bool, timeout: Duration) -> bool {
        static WORKERS: OnceLock<Workers> = OnceLock::new();
        show_with(&WORKERS, Request::deliver, xml, id, quiet, timeout)
    }
}

fn show_with(
    workers: &OnceLock<Workers>,
    deliver: impl Fn(Request) -> bool + Send + Sync + 'static,
    xml: &str,
    id: &str,
    quiet: bool,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    workers
        .get_or_init(|| Workers::new(deliver))
        .submit(Request {
            xml: xml.into(),
            id: id.into(),
            quiet,
            deadline,
        })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod timing;

#[cfg(test)]
mod pool;
