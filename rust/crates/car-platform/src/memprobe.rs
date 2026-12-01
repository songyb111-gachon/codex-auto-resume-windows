//! The soak's memory probe (seat soakmem), built only with the feature `soak-probe`: what this process's heaps hold.
//!
//! Never in a shipped build (car-host's `abi_exports` reads the release DLL for the probe's variable). `HeapSummary` of
//! every heap of this process, the process heap first: the bytes its blocks hold, the bytes it has committed for them,
//! the bytes it has reserved. Nothing of any other process is read.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Memory::{GetProcessHeap, GetProcessHeaps, HEAP_SUMMARY, HeapSummary};

/// One heap's numbers: (allocated, committed, reserved) bytes.
pub type Heap = (u64, u64, u64);

/// Every heap of this process, the process heap (the one Rust's `System` and the C runtime's `malloc` use) first.
pub fn heaps() -> Vec<Heap> {
    let mut handles = vec![HANDLE::default(); 256];
    // SAFETY: the slice is ours; the call writes at most its length of handles and says how many there are.
    let count = unsafe { GetProcessHeaps(&mut handles) } as usize;
    handles.truncate(count.min(256));
    // SAFETY: no argument.
    let main = unsafe { GetProcessHeap() }.ok();
    if let Some(main) = main
        && let Some(at) = handles.iter().position(|each| *each == main)
    {
        handles.swap(0, at);
    }
    handles
        .into_iter()
        .filter_map(|heap| {
            let mut summary = HEAP_SUMMARY {
                cb: std::mem::size_of::<HEAP_SUMMARY>() as u32,
                ..Default::default()
            };
            // SAFETY: a heap of this process, listed just now; the structure is ours, sized as it says.
            let asked = unsafe { HeapSummary(heap, 0, &mut summary) };
            asked.as_bool().then_some((
                summary.cbAllocated as u64,
                summary.cbCommitted as u64,
                summary.cbReserved as u64,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_process_heap_holds_what_is_allocated_on_it() {
        let before = heaps();
        assert!(!before.is_empty());
        let held: Vec<Vec<u8>> = (0..64).map(|_| vec![7u8; 64 * 1024]).collect();
        let after = heaps();
        assert!(
            after[0].0 >= before[0].0 + 60 * 64 * 1024,
            "{before:?} -> {after:?}"
        );
        assert!(after[0].1 >= after[0].0 && after[0].2 >= after[0].1);
        drop(held);
    }
}
