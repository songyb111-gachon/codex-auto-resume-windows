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

/// The process heap walked (`HeapWalk`, the heap locked meanwhile): busy blocks (count, bytes, overhead), free blocks
/// (count, bytes) under 1 KiB, under 16 KiB, under 256 KiB and larger, the regions' committed bytes and the
/// uncommitted ranges' bytes. Numbers only.
pub fn walk() -> Vec<u64> {
    use windows::Win32::System::Memory::{HeapLock, HeapUnlock, HeapWalk, PROCESS_HEAP_ENTRY};
    // SAFETY: no argument.
    let Ok(heap) = (unsafe { GetProcessHeap() }) else {
        return Vec::new();
    };
    let mut out = vec![0u64; 14];
    // SAFETY: this process's own heap; locked while walked, unlocked after.
    if unsafe { HeapLock(heap) }.is_err() {
        return out;
    }
    let mut entry = PROCESS_HEAP_ENTRY::default();
    // SAFETY: the entry is ours and starts zeroed, as HeapWalk's first call asks.
    while unsafe { HeapWalk(heap, &mut entry) }.is_ok() {
        let flags = entry.wFlags as u32;
        let size = entry.cbData as u64;
        if flags & 1 != 0 {
            // SAFETY: a region entry's union member is the region's.
            let region = unsafe { entry.Anonymous.Region };
            out[10] += region.dwCommittedSize as u64;
            out[11] += region.dwUnCommittedSize as u64;
        } else if flags & 2 != 0 {
            out[12] += size;
        } else if flags & 4 != 0 {
            out[0] += 1;
            out[1] += size;
            out[2] += entry.cbOverhead as u64;
        } else {
            let at = 3 + if size < 1024 {
                0
            } else if size < 16384 {
                1
            } else if size < 262144 {
                2
            } else {
                3
            } * 2;
            out[at.min(9)] += 1;
            out[(at + 1).min(9)] += size;
            out[13] += size;
        }
    }
    // SAFETY: locked above.
    let _ = unsafe { HeapUnlock(heap) };
    out
}

/// `HeapCompact` of the process heap (an experiment's, `CAR_SOAK_COMPACT`): the largest free block it reports.
pub fn compact() -> u64 {
    use windows::Win32::System::Memory::{HEAP_FLAGS, HeapCompact};
    // SAFETY: no argument.
    let Ok(heap) = (unsafe { GetProcessHeap() }) else {
        return 0;
    };
    // SAFETY: this process's own heap.
    unsafe { HeapCompact(heap, HEAP_FLAGS(0)) as u64 }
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

    #[test]
    fn a_private_allocation_is_found_with_what_it_commits() {
        let private = || -> u64 {
            allocations()
                .iter()
                .filter(|each| each.kind == PRIVATE)
                .map(|each| each.committed)
                .sum()
        };
        let before = private();
        let held = vec![7u8; 8 << 20];
        let after = private();
        assert!(
            allocations()
                .iter()
                .any(|each| each.kind == IMAGE && each.writable > 0)
        );
        assert!(after >= before + (8 << 20) - 65536, "{before} -> {after}");
        drop(held);
    }
}
