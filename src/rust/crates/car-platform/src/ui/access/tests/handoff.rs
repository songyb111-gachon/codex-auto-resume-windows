use super::*;

// Stand in for UIA retaining the returned COM reference without ever getting
// through to the provider. No made-up WM_GETOBJECT token goes to Windows.
fn answer(stage: &Stage) -> IRawElementProviderSimple {
    let mut held = None;
    let result = stage
        .access
        .hand_out(HWND(stage.window.handle() as *mut _), Key(1), |root| {
            held = Some(root.clone());
            1
        });
    assert_eq!(result, 1);
    stage.window.pump(Duration::ZERO, || true);
    held.unwrap()
}

fn ask_name(root: &IRawElementProviderSimple) -> windows::core::Result<()> {
    // SAFETY: a retained COM reference on its window thread, even after disconnect.
    unsafe { root.GetPropertyValue(windows::Win32::UI::Accessibility::UIA_NamePropertyId) }
        .map(drop)
}

fn prepared() -> Stage {
    let stage = Stage::new(Kind::Plain);
    let page = page();
    stage.access.keep(page.nodes, page.focus);
    stage
}

#[test]
fn a_root_never_reached_is_replaced_once() {
    let _alone = alone();
    let stage = prepared();
    let original = answer(&stage);
    let mut current = original.clone();
    for _ in 0..12 {
        current = answer(&stage);
        if current != original {
            break;
        }
    }
    assert_ne!(
        current, original,
        "every answer repeated the unreachable root"
    );
    let old = ask_name(&original);
    assert_eq!(old.unwrap_err().code().0 as u32, UIA_E_ELEMENTNOTAVAILABLE);
    drop(original);
    assert_eq!(stage.access.living().count(), 1);
    for _ in 0..32 {
        assert_eq!(answer(&stage), current);
    }
    let mut reader = Reader::start(CLIENT);
    assert_eq!(reader.tree(&stage.window), TREE);
    assert_eq!(answer(&stage), current);
    let living = stage.access.living();
    stage.access.close();
    drop(current);
    assert!(
        stage
            .window
            .pump(Duration::from_secs(5), || living.count() == 0)
    );
}

#[test]
fn a_reached_root_or_a_held_child_keeps_the_same_root() {
    let _alone = alone();
    for child in [false, true] {
        let stage = prepared();
        let original = answer(&stage);
        let _held = if child {
            Some(stage.access.shared.provider(Key(9)))
        } else {
            ask_name(&original).unwrap();
            None
        };
        for _ in 0..32 {
            assert_eq!(answer(&stage), original);
        }
    }
}

#[test]
fn negotiating_the_handoff_is_not_a_later_client_call() {
    let _alone = alone();
    let stage = prepared();
    let original = answer(&stage);
    for _ in 1..6 {
        stage
            .access
            .hand_out(HWND(stage.window.handle() as *mut _), Key(1), |root| {
                assert_eq!(root, &original);
                // SAFETY: synchronous questions UIA asks before it returns its token.
                unsafe {
                    root.ProviderOptions().unwrap();
                    root.HostRawElementProvider().unwrap();
                    let fragment: IRawElementProviderFragment = root.cast().unwrap();
                    assert!(fragment.Navigate(NavigateDirection_Parent).is_err());
                }
                1
            });
    }
    stage.window.pump(Duration::ZERO, || true);
    assert_ne!(answer(&stage), original);
}

#[test]
fn the_disconnect_waits_until_the_sent_message_has_returned() {
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_GETOBJECT};
    let _alone = alone();
    let stage = prepared();
    let original = answer(&stage);
    let access = stage.access.clone();
    // A synchronous cross-thread call, just like a client's WM_GETOBJECT.
    // Hold one COM reference without calling it and request it repeatedly.
    let handle = stage.window.handle();
    stage.window.answers(move |w, l| {
        if l == 1 {
            for _ in 0..8 {
                access.hand_out(HWND(handle as *mut _), Key(1), |_| 1);
            }
            return Some(isize::from(access.shared.handoff.borrow().renewed));
        }
        access.get_object(w, l, || ([], None))
    });
    let caller = std::thread::spawn(move || {
        // SAFETY: the window stays live and pumps until this call returns.
        unsafe {
            SendMessageW(
                HWND(handle as *mut _),
                WM_GETOBJECT,
                Some(WPARAM(0)),
                Some(LPARAM(1)),
            )
        }
        .0
    });
    assert!(
        stage
            .window
            .pump(Duration::from_secs(5), || caller.is_finished())
    );
    assert_eq!(
        caller.join().unwrap(),
        0,
        "a synchronous send forbids COM call-outs"
    );
    assert!(stage.access.shared.handoff.borrow().renewed);
    let status = stage.access.shared.trace.disconnect.get().unwrap();
    assert_ne!(
        status as u32, 0x8001010d,
        "COM refused a synchronous call-out"
    );
    assert_ne!(answer(&stage), original);
}

#[test]
fn reaching_the_root_before_dispatch_cancels_the_replacement() {
    let _alone = alone();
    let stage = prepared();
    let original = answer(&stage);
    for _ in 1..6 {
        stage
            .access
            .hand_out(HWND(stage.window.handle() as *mut _), Key(1), |_| 1);
    }
    assert!(stage.access.shared.handoff.borrow().posted);
    ask_name(&original).unwrap();
    stage.window.pump(Duration::ZERO, || true);
    assert!(!stage.access.shared.handoff.borrow().posted);
    assert_eq!(answer(&stage), original);
    assert!(stage.access.shared.trace.disconnect.get().is_none());
}
