//! Evidence for the two-reader test. Never retain a provider, window, or COM identity.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use windows::core::Result;

#[derive(Default)]
struct Seen {
    windows: HashSet<isize>,
    roots: HashMap<usize, usize>,
    serial: usize,
}

static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(Default::default);

pub(super) type Root = Option<Arc<Calls>>;

pub(super) struct History {
    hwnd: isize,
    serial: usize,
    reused: bool,
    roots: std::cell::RefCell<Vec<Arc<Calls>>>,
    pub(super) disconnect: std::cell::Cell<Option<i32>>,
}

impl History {
    pub fn new(hwnd: isize) -> Self {
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        seen.serial += 1;
        Self {
            hwnd,
            serial: seen.serial,
            reused: !seen.windows.insert(hwnd),
            roots: Default::default(),
            disconnect: Default::default(),
        }
    }

    pub fn provider(&self, is_root: impl FnOnce() -> bool) -> Root {
        is_root().then(|| {
            let calls = Arc::new(Calls::default());
            self.roots.borrow_mut().push(calls.clone());
            calls
        })
    }

    pub fn sending(&self, address: usize) -> Option<Arc<Calls>> {
        let calls = self.roots.borrow().last()?.clone();
        let mut data = calls.data.lock().unwrap_or_else(PoisonError::into_inner);
        if data.address == 0 {
            data.address = address;
            let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
            data.reused = *seen.roots.entry(address).or_insert(self.serial) != self.serial;
        }
        drop(data);
        calls.inside.store(true, Ordering::Release);
        Some(calls)
    }

    pub fn retiring(&self) {
        if let Some(calls) = self.roots.borrow().last() {
            calls
                .data
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retiring = true;
        }
    }

    pub fn disconnected(&self, result: &Result<()>) {
        self.disconnect
            .set(Some(result.as_ref().err().map_or(0, |e| e.code().0)));
    }

    pub fn describe(&self) -> String {
        use std::fmt::Write;
        let mut text = format!("hwnd={:#x} reused={}", self.hwnd, self.reused);
        if let Some(code) = self.disconnect.get() {
            let _ = write!(text, " disconnect HRESULT={code:#010x}");
        }
        for root in self.roots.borrow().iter() {
            let data = root.data.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = write!(
                text,
                " root={:#x} reused={} replies={} callbacks={:?}",
                data.address, data.reused, data.replies, data.calls
            );
        }
        text
    }
}

#[derive(Default)]
struct Data {
    address: usize,
    reused: bool,
    replies: usize,
    retiring: bool,
    calls: BTreeMap<String, usize>,
}

#[derive(Default)]
pub(super) struct Calls {
    inside: AtomicBool,
    data: Mutex<Data>,
}

impl Calls {
    pub fn returned(&self) {
        self.inside.store(false, Ordering::Release);
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replies += 1;
    }

    pub fn record<T>(&self, method: std::fmt::Arguments<'_>, result: &Result<T>) {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let when = if data.retiring {
            "retiring"
        } else if self.inside.load(Ordering::Acquire) {
            "during"
        } else if data.replies == 0 {
            "before"
        } else {
            "after"
        };
        let answer = match result {
            Ok(_) => "ok".to_owned(),
            Err(error) if error.code().is_ok() => "none".to_owned(),
            Err(error) => format!("HRESULT={:#010x}", error.code().0),
        };
        *data
            .calls
            .entry(format!("{when} {method} {answer}"))
            .or_default() += 1;
    }
}
