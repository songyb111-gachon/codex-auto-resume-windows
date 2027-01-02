//! A nonzero WM_GETOBJECT reply says nothing about whether UIA ever reached
//! the returned root. Keep the normal identity once a client has used it.
use super::{Access, HWND, IRawElementProviderSimple, Key};
use windows::Win32::UI::WindowsAndMessaging::WM_GETOBJECT;
#[cfg(test)]
use windows::core::Interface;

// A private positive object id for a posted visit to the same handler. All
// windows, including popup layers, already route WM_GETOBJECT here.
pub(super) const RENEW: isize = 0x434152;

// A single successful walk can ask for the root five times.
const UNANSWERED_LIMIT: u8 = 6;

#[derive(Default)]
pub(super) struct Handoff {
    answers: u8,
    pub(super) posted: bool,
    inside: bool,
    used: bool,
    pub(super) renewed: bool,
}

impl Handoff {
    fn unreached(&self) -> bool {
        !self.inside && !self.renewed && !self.used && self.answers >= UNANSWERED_LIMIT
    }

    pub fn created(&mut self) {
        self.posted = false;
        self.answers = 0;
        self.used = false;
    }

    pub fn reached(&mut self) {
        // The handoff itself can query the provider synchronously. Only a
        // subsequent call proves the client can actually get back to it.
        if !self.inside {
            self.used = true;
        }
    }
}

impl Access {
    pub(super) fn hand_out(
        &self,
        window: HWND,
        key: Key,
        send: impl FnOnce(&IRawElementProviderSimple) -> isize,
    ) -> isize {
        let shared = &self.shared;
        let state = &shared.handoff;
        let root = shared.provider(key);
        self.replacement.take();
        {
            let mut progress = state.borrow_mut();
            if progress.inside {
                drop(progress);
                return send(&root);
            }
            progress.inside = true;
        }
        #[cfg(test)]
        let calls = shared.trace.sending(root.as_raw() as usize);
        let answer = send(&root);
        #[cfg(test)]
        if let Some(calls) = calls {
            calls.returned();
        }
        let mut progress = state.borrow_mut();
        progress.inside = false;
        if answer != 0 && !progress.used {
            progress.answers = progress.answers.saturating_add(1);
        }
        if progress.unreached() && !progress.posted && shared.living.count() == 1 {
            // No COM call-out from a sent WM_GETOBJECT (RPC_E_CANTCALLOUT_ININPUTSYNCCALL).
            progress.posted = super::post(window, WM_GETOBJECT, RENEW);
        }
        answer
    }

    pub(super) fn renew(&self, window: HWND) {
        let shared = &self.shared;
        let Some(key) = shared.model.borrow().root() else {
            return;
        };
        let Some(root) = shared.existing(key) else {
            return;
        };
        {
            let mut progress = shared.handoff.borrow_mut();
            // The client might have reached the root or taken a child meanwhile.
            if !std::mem::take(&mut progress.posted)
                || !progress.unreached()
                || shared.living.count() != 1
            {
                return;
            }
            progress.inside = true;
        }
        // Withdraw the HWND registration as at close, but keep the tree
        // intact and available while Windows identifies the old provider.
        #[cfg(test)]
        shared.trace.retiring();
        Self::withdraw(window);
        let disconnected = super::disconnect(&root);
        #[cfg(test)]
        shared.trace.disconnected(&disconnected);
        let _ = disconnected;
        shared.handoff.borrow_mut().inside = false;
        if shared.model.borrow().root() == Some(key) {
            shared.handoff.borrow_mut().renewed = true;
            shared.made.borrow_mut().remove(&key);
            // Allocate while the old address is still taken.
            self.replacement.set(Some(shared.provider(key)));
        }
    }
}
