//! An allocator that counts, for measuring how much a piece of code allocates.
//!
//! Benchmarks install it as the global allocator in place of [`crate::alloc::Allocator`].

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

thread_local! {
    /// Allocations made by the current thread through [`Counting`].
    static THREAD_ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

/// The allocations made so far by the current thread through a [`Counting`] global
/// allocator, for attributing them to a piece of code while other threads also allocate.
#[must_use]
pub fn thread_allocations() -> u64 {
    THREAD_ALLOCATIONS.try_with(Cell::get).unwrap_or(0)
}

/// The system allocator, counting allocations and allocated bytes.
#[derive(Debug, Default)]
pub struct Counting {
    allocations: AtomicU64,
    bytes: AtomicU64,
}

/// Allocations and bytes so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub allocations: u64,
    pub bytes: u64,
}

impl Counting {
    #[must_use]
    pub const fn new() -> Self {
        Self { allocations: AtomicU64::new(0), bytes: AtomicU64::new(0) }
    }

    /// The counts since the program started, by all threads.
    pub fn counts(&self) -> Counts {
        Counts {
            allocations: self.allocations.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
        }
    }

    fn count(&self, size: usize) {
        self.allocations.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(size as u64, Ordering::Relaxed);
        // A constant-initialized cell neither allocates nor registers a destructor; while the
        // thread is torn down it may be gone, and then the allocation is not counted.
        let _ = THREAD_ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
    }
}

// SAFETY: every method forwards to the system allocator with the arguments it was given, so
// the contract of `GlobalAlloc` holds exactly as it does for `System`; counting touches only
// atomics and never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.count(layout.size());
        // SAFETY: forwarded unchanged; the caller upholds the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        self.count(layout.size());
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` through this allocator with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        self.count(new_size);
        // SAFETY: `ptr` was allocated by `System` through this allocator with `layout`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[cfg(test)]
mod tests {
    use std::alloc::{GlobalAlloc, Layout};

    use super::Counting;

    #[test]
    fn allocations_are_counted() {
        let counting = Counting::new();
        let layout = Layout::from_size_align(24, 8).unwrap();
        // SAFETY: a non-zero layout, freed with the same layout by the same allocator.
        unsafe {
            let p = counting.alloc(layout);
            assert!(!p.is_null());
            let p = counting.realloc(p, layout, 48);
            counting.dealloc(p, Layout::from_size_align(48, 8).unwrap());
            let z = counting.alloc_zeroed(layout);
            assert_eq!(*z, 0);
            counting.dealloc(z, layout);
        }
        let counts = counting.counts();
        assert_eq!((counts.allocations, counts.bytes), (3, 24 + 48 + 24));
        assert_eq!(super::thread_allocations(), 3);
    }
}
