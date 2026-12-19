//! The soak's memory probe (seat soakmem), built only with the feature `soak-probe`: what this process's heaps hold.
//!
//! Never in a shipped build (car-host's `abi_exports` reads the release DLL for the probe's variable). `HeapSummary` of
//! every heap of this process, the process heap first: the bytes its blocks hold, the bytes it has committed for them,
//! the bytes it has reserved. Nothing of any other process is read.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Memory::{
    GetProcessHeap, GetProcessHeaps, HEAP_SUMMARY, HeapSummary, MEM_COMMIT, MEM_FREE, MEM_IMAGE,
    MEM_MAPPED, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
};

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

/// One allocation of this process's address space (its regions under one allocation base, `VirtualQuery`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allocation {
    /// `MEM_PRIVATE`, `MEM_MAPPED` or `MEM_IMAGE` (`MEMORY_BASIC_INFORMATION.Type`).
    pub kind: u32,
    pub base: u64,
    /// Bytes committed in it.
    pub committed: u64,
    /// Of those, the bytes whose protection lets them be written or copied on write: what Windows charges as this
    /// process's private commit for an image or a mapped view.
    pub writable: u64,
    /// Bytes it spans, committed or not.
    pub span: u64,
}

pub const PRIVATE: u32 = MEM_PRIVATE.0;
pub const MAPPED: u32 = MEM_MAPPED.0;
pub const IMAGE: u32 = MEM_IMAGE.0;

/// Every allocation of this process's address space, in address order. The heaps' segments are private ones; what no
/// heap counts is here too (the .NET runtime's heaps, thread stacks, the images' written pages, mapped sections).
pub fn allocations() -> Vec<Allocation> {
    let writable =
        PAGE_READWRITE.0 | PAGE_WRITECOPY.0 | PAGE_EXECUTE_READWRITE.0 | PAGE_EXECUTE_WRITECOPY.0;
    let mut found: Vec<Allocation> = Vec::new();
    let mut at: usize = 0;
    loop {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: a question about this process's own address space; the structure is ours, sized as passed.
        let size = unsafe {
            VirtualQuery(
                Some(at as *const core::ffi::c_void),
                &mut region,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if size == 0 || region.RegionSize == 0 {
            break;
        }
        if region.State != MEM_FREE {
            let base = region.AllocationBase as u64;
            let length = region.RegionSize as u64;
            let committed = if region.State == MEM_COMMIT {
                length
            } else {
                0
            };
            let written = if region.Protect.0 & writable != 0 {
                committed
            } else {
                0
            };
            match found.last_mut() {
                Some(last) if last.base == base && last.kind == region.Type.0 => {
                    last.committed += committed;
                    last.writable += written;
                    last.span += length;
                }
                _ => found.push(Allocation {
                    kind: region.Type.0,
                    base,
                    committed,
                    writable: written,
                    span: length,
                }),
            }
        }
        match (region.BaseAddress as usize).checked_add(region.RegionSize) {
            Some(next) if next > at => at = next,
            _ => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_process_heap_holds_what_is_allocated_on_it() {
        // The heap is the whole process's: a test beside this one may free its own blocks between the two readings, so a
        // pair that such a free disturbed is taken again. A probe that does not see the blocks fails every time.
        let mut seen = Vec::new();
        for _ in 0..20 {
            let before = heaps();
            assert!(!before.is_empty());
            let held: Vec<Vec<u8>> = (0..64).map(|_| vec![7u8; 64 * 1024]).collect();
            let after = heaps();
            assert!(after[0].1 >= after[0].0 && after[0].2 >= after[0].1);
            drop(held);
            if after[0].0 >= before[0].0 + 60 * 64 * 1024 {
                return;
            }
            seen.push((before[0], after[0]));
        }
        panic!("{seen:?}");
    }

    #[test]
    fn a_private_allocation_is_found_with_what_it_commits() {
        // The one allocation that holds these bytes, by its address: the process's sum moves with whatever the tests beside
        // this one allocate and free.
        let held = vec![7u8; 8 << 20];
        let at = held.as_ptr() as u64;
        let all = allocations();
        let found: Vec<&Allocation> = all
            .iter()
            .filter(|each| each.base <= at && at < each.base + each.span)
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, PRIVATE, "{found:?}");
        assert!(found[0].committed >= 8 << 20, "{found:?}");
        assert!(found[0].writable >= 8 << 20, "{found:?}");
        assert!(
            all.iter()
                .any(|each| each.kind == IMAGE && each.writable > 0)
        );
        drop(held);
    }
}
