//! Only the placement keys already read for an icon. Unsupported watches
//! fall back to the ordinary slow check. All handles live on the UI thread.
use super::{FolderNotice, Placement};
use crate::{
    registry::{Open, Root::CurrentUser, WinRegistry},
    win::{self, Handle},
};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0},
    System::Registry::{
        KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegNotifyChangeKeyValue,
    },
    UI::WindowsAndMessaging::{MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT},
};

struct Key<'a> {
    _key: Open<'a>,
    ready: Handle,
}
impl<'a> Key<'a> {
    fn watch(reg: &'a WinRegistry, name: &str, subtree: bool) -> Option<Self> {
        let key = Open::read(reg, CurrentUser, name, KEY_NOTIFY.0).ok()?;
        let ready = Handle::new(win::create_event(false, false, None).0.ok()?)?;
        // SAFETY: closing the key cancels its single outstanding request
        // before the event is dropped. Both stay on the creating thread.
        unsafe {
            RegNotifyChangeKeyValue(
                reg.handle(key.id),
                subtree,
                REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                Some(ready.raw()),
                true,
            )
        }
        .ok()
        .ok()?;
        Some(Self { _key: key, ready })
    }
}

#[derive(Clone, Copy)]
struct Rearm {
    at: Instant,
    inspect: bool,
}
impl Rearm {
    fn signalled(now: Instant) -> Self {
        Self {
            at: now + Duration::from_secs(1),
            inspect: true,
        }
    }
    fn resume(
        &mut self,
        now: Instant,
        delay: Duration,
        subscribe: impl FnOnce(),
        changed: impl FnOnce(),
    ) -> Duration {
        if now < self.at {
            return if self.inspect {
                delay.min(self.at - now)
            } else {
                delay
            };
        }
        subscribe();
        // During the pause a second move had no live watch. Inspect
        // after subscribing, even if the first alarm already fired.
        let inspect = self.inspect;
        *self = Self::retry(now);
        if inspect {
            changed();
            Duration::ZERO
        } else {
            delay
        }
    }
    fn retry(now: Instant) -> Self {
        Self {
            at: now + Duration::from_secs(30),
            inspect: false,
        }
    }
}

pub struct Changes<'a> {
    reg: &'a WinRegistry,
    keys: [Option<Key<'a>>; 2],
    next: [Rearm; 2],
}
impl<'a> Changes<'a> {
    pub fn new(reg: &'a WinRegistry) -> Self {
        Self {
            reg,
            keys: [None, None],
            next: [Rearm {
                at: Instant::now(),
                inspect: false,
            }; 2],
        }
    }

    /// True only for an image-folder notice. Messages, timeouts and
    /// placement changes take the usual turn through the UI.
    pub fn rest(&mut self, delay: Duration, folder: Option<&FolderNotice>) -> bool {
        let now = Instant::now();
        let mut delay = delay;
        let mut handles = [HANDLE::default(); 3];
        let mut slots = [0; 2];
        let mut count = 0;
        for (i, (name, subtree)) in [
            (Placement::SETTINGS_KEY, true),
            (Placement::NOTIFY_KEY, false),
        ]
        .into_iter()
        .enumerate()
        {
            if self.keys[i].is_none() {
                delay = self.next[i].resume(
                    now,
                    delay,
                    || self.keys[i] = Key::watch(self.reg, name, subtree),
                    super::changed,
                );
            }
            if let Some(key) = &self.keys[i] {
                handles[count] = key.ready.raw();
                slots[count] = i;
                count += 1;
            }
        }
        let placements = count;
        if let Some(watch) = folder {
            handles[count] = watch.0;
            count += 1;
        }
        let ms = delay
            .as_micros()
            .div_ceil(1000)
            .min(u128::from(u32::MAX - 1)) as u32;
        // SAFETY: these are our open events, borrowed only during this wait.
        let answer = unsafe {
            MsgWaitForMultipleObjectsEx(
                Some(&handles[..count]),
                ms,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        if answer == WAIT_FAILED {
            self.keys = [None, None];
            self.next = [Rearm::retry(now); 2];
            crate::ui::r#loop::rest(crate::ui::r#loop::Until::Time(delay));
        } else {
            let slot = answer.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if slot == placements && folder.is_some() {
                return true;
            }
            if slot < placements {
                let index = slots[slot];
                self.keys[index] = None;
                self.next[index] = Rearm::signalled(Instant::now());
                super::changed();
            }
        }
        false
    }
}

#[test]
fn review_two_moves_during_one_pause() {
    use crate::registry::{FakeRegistry, TYPE_DWORD, TYPE_SZ, Value};
    let reg = FakeRegistry::new();
    let image = "D:/ExampleUser/app/bin/example.exe";
    let promote = |value| {
        reg.seed(
            CurrentUser,
            r"Control Panel\NotifyIconSettings\7",
            &[
                ("UID", Value::Int(1), TYPE_DWORD),
                ("ExecutablePath", Value::Str(image.into()), TYPE_SZ),
                ("IsPromoted", Value::Int(value), TYPE_DWORD),
            ],
        )
    };
    let mut p = Placement::default();
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    promote(1);
    let mut trace = vec![p.recorded(&reg, Some(vec!["7".into()]), image, epoch)];
    promote(0);
    let mut pause = Rearm::signalled(at(800));
    trace.push(p.recorded(&reg, None, image, at(1000)));
    let slow = Duration::from_secs(30);
    let wake = at(1000)
        + pause.resume(
            at(1000),
            slow,
            || panic!("early subscription"),
            || panic!("early inspection"),
        );
    promote(1);
    let armed = std::cell::Cell::new(false);
    let delay = pause.resume(
        wake,
        slow,
        || armed.set(true),
        || {
            assert!(armed.get());
            trace.push(p.recorded(&reg, None, image, at(2000)));
        },
    );
    assert_eq!((wake, delay), (at(1800), Duration::ZERO));
    assert_eq!(trace, [Some(false), Some(true), Some(false)]);
}
