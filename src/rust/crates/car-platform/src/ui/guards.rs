#![cfg(test)]

#[test]
fn guards_pair_com_and_library_calls_instead_of_manual_cleanup() {
    let paths = [
        include_str!("../shortcut.rs"),
        include_str!("../network.rs"),
        include_str!("mod.rs"),
        include_str!("host_window.rs"),
        include_str!("../win.rs"),
    ];
    for call in ["CoInitializeEx(", "CoUninitialize("] {
        assert_eq!(
            paths.iter().map(|s| s.matches(call).count()).sum::<usize>(),
            1,
            "{call}"
        );
    }
}

#[test]
fn guards_own_both_loaded_libraries() {
    for path in [include_str!("core_dll.rs"), include_str!("tray/native.rs")] {
        assert!(path.contains("Owned::new("));
        assert!(!path.contains("FreeLibrary("));
    }
}

use crate::win::Apartment;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;

struct Interface<'a>(&'a Cell<bool>);
impl Drop for Interface<'_> {
    fn drop(&mut self) {
        self.0
            .set(Apartment::sta().err().map(|e| e.code()) == Some(RPC_E_CHANGED_MODE));
    }
}

fn cycle() {
    let thread = std::thread::current().id();
    assert_eq!(
        crate::ui::host_window::in_mta(|| {
            let released = Cell::new(false);
            {
                let _interface = Interface(&released);
                let _nested = Apartment::mta().unwrap();
            }
            (std::thread::current().id(), released.get())
        })
        .unwrap(),
        (thread, true)
    );

    let sta = Apartment::sta().unwrap();
    drop(Apartment::for_connectivity().unwrap());
    assert_eq!(
        Apartment::mta().err().map(|e| e.code()),
        Some(RPC_E_CHANGED_MODE)
    );
    assert!(crate::ui::host_window::in_mta(|| panic!("wrong mode")).is_err());
    drop(sta);
    let released = Cell::new(false);
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            let _ = crate::ui::host_window::in_mta(|| {
                let _interface = Interface(&released);
                panic!("after acquiring an interface");
            });
        }))
        .is_err()
    );
    assert!(released.get());
    drop(Apartment::sta().unwrap());
}

#[test]
fn guards_keep_interfaces_inside_the_requested_apartment() {
    cycle();
}

#[derive(Default)]
struct Counts {
    acquired: Cell<u32>,
    freed: Cell<u32>,
}
struct Library<'a>(&'a Counts);
impl Drop for Library<'_> {
    fn drop(&mut self) {
        self.0.freed.set(self.0.freed.get() + 1);
    }
}

fn load(counts: &Counts) -> Library<'_> {
    counts.acquired.set(counts.acquired.get() + 1);
    Library(counts)
}

fn libraries(counts: &Counts) {
    assert_eq!(super::publish(load(counts), |_| Ok(6)), Ok(6));
    assert_eq!(
        super::publish(load(counts), |_| Err::<(), _>("missing car_free".into())),
        Err("missing car_free".into())
    );
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            let _: Result<(), String> = super::publish(load(counts), |_| panic!("during lookup"));
        }))
        .is_err()
    );
}

#[test]
fn guards_retain_only_published_libraries() {
    let counts = Counts::default();
    for _ in 0..50 {
        libraries(&counts);
    }
    assert_eq!((counts.acquired.get(), counts.freed.get()), (150, 100));
}

#[test]
#[ignore = "process handle count requires an isolated run"]
fn guards_process_handles() {
    cycle();
    libraries(&Counts::default());
    let before = crate::win::handle_count().unwrap();
    let counts = Counts::default();
    for _ in 0..50 {
        cycle();
        libraries(&counts);
    }
    assert_eq!(
        (
            crate::win::handle_count().unwrap(),
            counts.acquired.get(),
            counts.freed.get()
        ),
        (before, 150, 100)
    );
}

#[test]
fn guards_share_windows_calls() {
    let files = [
        include_str!("../win.rs"),
        include_str!("desktop.rs"),
        include_str!("window.rs"),
        include_str!("window/input.rs"),
        include_str!("peer.rs"),
        include_str!("tray/native.rs"),
    ];
    for call in [
        "GetCursorPos(",
        "IsWindowVisible(",
        "GetWindowThreadProcessId(",
        "GetClassNameW(",
        "IsIconic(",
        "GetWindowLongPtrW(",
        "SetWindowPos(",
        "GetForegroundWindow(",
        "SetForegroundWindow(",
        "ShowWindow(",
        "EnableWindow(",
        "OpenProcess(",
        "GetLastError(",
        "SetWindowLongPtrW(",
        "SendMessageW(",
    ] {
        let count = files
            .iter()
            .flat_map(|s| s.lines())
            .filter(|line| {
                !line.trim_start().starts_with("//")
                    && line
                        .split(|c: char| !c.is_ascii_alphanumeric() && c != '(')
                        .any(|token| token.starts_with(call))
            })
            .count();
        assert_eq!(count, 1, "{call}");
    }
}

#[test]
fn guards_keep_stale_window_answers() {
    use crate::win::window;
    use windows::Win32::Foundation::HWND;
    let gone = HWND::default();
    let mut name = [0; 64];
    assert_eq!(
        (
            window::visible(gone),
            window::minimised(gone),
            window::thread_process(gone),
            window::extended_style(gone),
            window::class_name(gone, &mut name),
            name
        ),
        (false, false, (0, 0), 0, 0, [0; 64])
    );
}
