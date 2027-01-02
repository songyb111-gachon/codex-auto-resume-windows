//! Closing one verified installation window, with an optional legacy tab.
use crate::handover::{basename, find};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// As CloseMainWindow, never TerminateProcess. Keep the process handle
/// until the post and recheck ownership after the accessibility query.
pub fn close_dashboard(
    pid: u32,
    created: u64,
    image: &str,
    read_page: bool,
) -> Option<Option<usize>> {
    use crate::win;
    use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
    use windows::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, PostMessageW, WM_CLOSE};
    if created == 0
        || crate::realworld::stand_in_processes().is_some()
        || !basename(image).eq_ignore_ascii_case("CodexAutoResumeSettings.exe")
    {
        return None;
    }
    let handle = win::open_process(PROCESS_QUERY_LIMITED_INFORMATION.0, pid)?;
    let live = || {
        win::process_created(handle.raw()) == Some(created)
            && crate::kernel::image_of(handle.raw(), 32768)
                .is_some_and(|s| s.eq_ignore_ascii_case(image))
    };
    if !live() {
        return None;
    }
    let windows = find(image, &|_| Some(image.to_owned()), Some(pid));
    let window = HWND(windows.first()?.0 as *mut _);
    // SAFETY: Windows validates the window number. No pointer travels
    // with WM_CLOSE and the PID buffer is local to this call.
    unsafe {
        let page = if read_page && !IsHungAppWindow(window).as_bool() {
            selected(window, pid)
        } else {
            None
        };
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&mut owner));
        if owner != pid || !live() {
            return None;
        }
        PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).ok()?;
        Some(page)
    }
}

// Read only the six-item navigation control of an old Dashboard. No
// labels, text, or screenshot. Unsupported providers fall back to Overview.
fn selected(window: HWND, pid: u32) -> Option<usize> {
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Accessibility::*;
    let end = Instant::now() + Duration::from_secs(3);
    // SAFETY: COM interfaces belong to this thread and are released
    // before balancing this call's initialization, including on errors.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let answer = (|| {
            let client: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            client.SetConnectionTimeout(500).ok()?;
            client.SetTransactionTimeout(500).ok()?;
            let root = client.ElementFromHandle(window).ok()?;
            if root.CurrentProcessId().ok()? as u32 != pid {
                return None;
            }
            let walker = client.ControlViewWalker().ok()?;
            let mut pending = vec![root];
            let mut left = 512usize;
            while let Some(element) = pending.pop() {
                if Instant::now() >= end {
                    return None;
                }
                let tab = element.CurrentControlType().ok()? == UIA_TabControlTypeId;
                let mut count = 0;
                let mut selection = None;
                let mut child = walker.GetFirstChildElement(&element).ok();
                while let Some(item) = child {
                    if Instant::now() >= end {
                        return None;
                    }
                    left = left.checked_sub(1)?;
                    if tab && item.CurrentControlType().ok()? == UIA_TabItemControlTypeId {
                        let pattern: IUIAutomationSelectionItemPattern =
                            item.GetCurrentPatternAs(UIA_SelectionItemPatternId).ok()?;
                        if pattern.CurrentIsSelected().ok()?.as_bool()
                            && selection.replace(count).is_some()
                        {
                            return None;
                        }
                        count += 1;
                    }
                    child = walker.GetNextSiblingElement(&item).ok();
                    pending.push(item);
                }
                if tab && count == 6 && selection.is_some() {
                    return selection;
                }
            }
            None
        })();
        CoUninitialize();
        answer
    }
}
