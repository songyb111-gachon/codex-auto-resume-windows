//! The heap the watcher has (v0.6.28, DESIGN-REPLACE-24H.md part C). The host's manifest (gui/host.manifest) asks
//! Windows for the segment heap; a test program has none, so what it commits would be the default heap's, which a day of
//! small blocks of every size leaves in pieces (from 16.0 to 22.5 MiB in a 24-hour run of v0.6.27). So the program
//! runs again from a copy of itself with the host's own manifest in it; `CAR_REPEAT_HEAP=default` leaves the manifest
//! out, which is that cause put back.
#![allow(dead_code)]

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;

const ASKED: &str = "CAR_REPEAT_HEAP";
const MANIFEST: &[u8] = include_bytes!("../../../../../gui/host.manifest");

#[link(name = "kernel32")]
unsafe extern "system" {
    fn BeginUpdateResourceW(file: *const u16, delete: i32) -> isize;
    fn UpdateResourceW(
        update: isize,
        kind: *const u16,
        name: *const u16,
        language: u16,
        data: *const u8,
        size: u32,
    ) -> i32;
    fn EndUpdateResourceW(update: isize, discard: i32) -> i32;
    fn GetProcessHeap() -> isize;
}

/// Whether this process's own heap is the segment heap - read, so that no check passes for having lost its manifest.
/// HeapQueryInformation says the same of both; the heap's own signature, 16 bytes in, does not.
fn segment() -> bool {
    // SAFETY: both kinds of heap begin with a header longer than this, readable for as long as the process runs.
    let signature = unsafe { std::ptr::read_volatile((GetProcessHeap() + 16) as *const u32) };
    assert!(
        [0xddee_ddee, 0xffee_ffee].contains(&signature),
        "a heap of neither kind: {signature:#x}"
    );
    signature == 0xddee_ddee
}

fn manifest_into(program: &Path) {
    let wide: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // RT_MANIFEST is 24 and a program's own manifest is number 1, both as MAKEINTRESOURCE spells them.
    // SAFETY: the strings and the bytes outlive the calls.
    let done = unsafe {
        let update = BeginUpdateResourceW(wide.as_ptr(), 0);
        update != 0
            && UpdateResourceW(
                update,
                24 as *const u16,
                1 as *const u16,
                0,
                MANIFEST.as_ptr(),
                MANIFEST.len() as u32,
            ) != 0
            && EndUpdateResourceW(update, 0) != 0
    };
    assert!(done, "the host's manifest was not written into the copy");
}

/// Runs this whole program again as `heap` (`segment` or `default`) has it, with these variables too; what it printed.
pub fn again(heap: &str, with: &[(&str, &str)]) -> (bool, String) {
    // Beside this program, in its build folder: the advanced edition finds its source tree, and with it its words,
    // from where the program is (car_adv::product::project_root).
    let this = std::env::current_exe().expect("this");
    let folder = this
        .parent()
        .expect("a folder")
        .join(format!("car-heap-{heap}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the copy");
    let copy = folder.join("repeat.exe");
    std::fs::copy(&this, &copy).expect("the copy");
    if heap == "segment" {
        manifest_into(&copy);
    }
    let mut child = std::process::Command::new(&copy)
        .args(["--nocapture", "--test-threads=1"])
        .env(ASKED, heap)
        .envs(with.iter().copied())
        .creation_flags(0x0800_0000)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the copy runs");
    let mut said = String::new();
    for line in
        std::io::BufRead::lines(std::io::BufReader::new(child.stdout.take().expect("piped")))
            .map_while(Result::ok)
    {
        println!("{line}");
        said.push_str(&line);
        said.push('\n');
    }
    let ended = child.wait().expect("the copy ends").success();
    let _ = std::fs::remove_dir_all(&folder);
    (ended, said)
}

/// The heap this process was started to have, or None where it is the first and starts the others. A heap that is not
/// the one asked for fails here.
pub fn mine() -> Option<String> {
    let asked = std::env::var(ASKED).ok()?;
    assert_eq!(
        segment(),
        asked == "segment",
        "this process's heap is not the {asked} one"
    );
    Some(asked)
}
