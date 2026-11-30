//! A memory allocator for the whole process.
//!
//! The static Linux builds link musl, whose `malloc` takes a global lock and keeps little
//! memory around; with many threads that are parsing and freeing it is several times slower
//! than glibc's. This allocator replaces it on Linux and macOS (x86-64 and `AArch64`). On
//! macOS the system allocator kept what a long-running server freed: a language server that
//! opened and closed thousands of documents grew with each thousand, while the same session
//! stayed flat with this allocator on Linux. On other systems [`Allocator`] forwards to the
//! system allocator.
//!
//! # Layout
//!
//! Memory comes from the kernel in segments of 4 MiB, aligned to their size, so the segment
//! of any pointer is found by masking its low bits. A segment is split into 64 units of
//! 64 KiB. Unit 0 holds the segment header: who owns the segment and one descriptor per
//! unit. The others are grouped into pages, each a run of one or more units that holds
//! blocks of a single size class. There are 53 classes from 8 bytes to 256 KiB, four per
//! doubling, so at most a fifth of a block is padding. Anything larger is a huge block: a
//! mapping of its own with the same header in front, aligned like a segment.
//!
//! # Threads
//!
//! Each thread allocates from its own heap, without locks: a heap owns segments, and for
//! each class a queue of pages with free blocks and a list of full ones. A block freed by
//! the owner goes back onto its page's free list. A block freed by another thread is pushed
//! onto the page's atomic list of remote frees, which the owner takes over in one swap the
//! next time it needs a block from that page. A page that becomes full is parked; if a
//! remote free reaches a parked page, the heap is told so it looks there before it asks the
//! kernel for more. A thread that frees remotely counts itself in the segment for as long as
//! it reads it, so that the owner, which may take the block back at once, does not give the
//! segment back under it. When a thread ends, its heap is trimmed and parked for the next new
//! thread to adopt, with all its pages and pending remote frees, so heaps are never freed
//! and blocks never need to move.
//!
//! # Returning memory
//!
//! Pages carve their blocks lazily, so memory is touched only when it is used. A page that
//! becomes empty is given back to its segment. Free units that stay free for at least a
//! quarter of a second are handed back to the kernel with `madvise(MADV_DONTNEED)`, and
//! segments that stay empty are unmapped, except a heap's last one; memory freed after one
//! file and needed again for the next is not faulted in twice. A thread that ends hands back
//! everything it can, and [`trim`] does the same on demand, for servers that go idle. Up to
//! 8 MiB of freed huge blocks per heap are kept for reuse, because analyses allocate and
//! free buffers of similar size file after file.

use std::alloc::{GlobalAlloc, Layout};

/// The allocator. Install it with `#[global_allocator]`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Allocator;

#[cfg(not(all(
    any(target_os = "linux", target_os = "macos"),
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
mod imp {
    use super::{GlobalAlloc, Layout};

    /// The allocator itself, which [`super::Allocator`] counts for.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Inner;
    use std::alloc::System;

    // SAFETY: every method forwards to the system allocator with the same arguments.
    unsafe impl GlobalAlloc for Inner {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    pub(super) fn trim() {}

    pub(super) fn mapped() -> usize {
        0
    }
}

thread_local! {
    /// Bytes this thread has allocated through [`Allocator`] and not freed itself. Memory one
    /// thread allocates and another frees stays counted in the first, so only the change
    /// over a stretch of work in one thread says what that work holds.
    static LIVE: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

#[inline]
fn count(bytes: i64) {
    // A constant-initialized cell neither allocates nor registers a destructor; while the
    // thread is torn down it may be gone, and then nothing is counted.
    let _ = LIVE.try_with(|live| live.set(live.get().wrapping_add(bytes)));
}

/// Bytes the calling thread has allocated through [`Allocator`] and not freed itself, for
/// a budget of memory per piece of work (see `tx0_budget::set_meter`). Zero while another
/// allocator is installed.
#[must_use]
pub fn thread_live() -> i64 {
    LIVE.try_with(std::cell::Cell::get).unwrap_or(0)
}

#[allow(clippy::cast_possible_wrap, reason = "no allocation is larger than isize::MAX")]
// SAFETY: every method forwards to the allocator of this platform with the arguments it was
// given; counting touches a thread-local cell and never allocates.
unsafe impl GlobalAlloc for Allocator {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as i64);
        // SAFETY: forwarded unchanged.
        unsafe { imp::Inner.alloc(layout) }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as i64);
        // SAFETY: forwarded unchanged.
        unsafe { imp::Inner.alloc_zeroed(layout) }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as i64));
        // SAFETY: forwarded unchanged; the block came from `imp::Inner` through this type.
        unsafe { imp::Inner.dealloc(ptr, layout) }
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size as i64 - layout.size() as i64);
        // SAFETY: forwarded unchanged.
        unsafe { imp::Inner.realloc(ptr, layout, new_size) }
    }
}

/// Hands memory that the calling thread's heap and the heaps of ended threads no longer use
/// back to the operating system. Long-running servers call it when they become idle.
pub fn trim() {
    imp::trim();
}

/// Bytes currently mapped from the operating system by this allocator, including memory
/// that is mapped but has been handed back with `madvise`. Zero where the system allocator
/// is used.
#[must_use]
pub fn mapped() -> usize {
    imp::mapped()
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod imp {
    use super::{GlobalAlloc, Layout};

    /// The allocator itself, which [`super::Allocator`] counts for.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Inner;
    use std::cell::Cell;
    use std::ptr::{self, null_mut};
    use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize};

    const UNIT_SHIFT: u32 = 16;
    pub(super) const UNIT: usize = 1 << UNIT_SHIFT;
    pub(super) const SEGMENT: usize = 1 << 22;
    const UNITS: usize = SEGMENT / UNIT;
    /// The largest block served from pages; larger ones are huge.
    pub(super) const MAX_SMALL: usize = 256 * 1024;
    pub(super) const CLASSES: usize = 53;
    /// Every class but the first is a multiple of this.
    const MIN_ALIGN: usize = 16;
    /// Units retired before it is worth looking for units that stayed free and can go back.
    const PURGE_EVERY: usize = 32;
    /// Units of new pages, at least, after which a heap takes over the remote frees of all its
    /// pages (see [`sweep`]); also at least an eighth of the units its pages hold, so that the
    /// work stays in proportion.
    const SWEEP_EVERY: usize = 16;
    /// How long free units stay resident at least, so that memory freed after one file and
    /// needed again for the next is not handed back and faulted in again in between.
    const PURGE_DELAY_NS: u64 = 250_000_000;
    const HUGE_CACHE_SLOTS: usize = 4;
    const HUGE_CACHE_BYTES: usize = 8 << 20;
    /// A huge block that shrinks by at least this much gives the tail back.
    const HUGE_SHRINK: usize = 1 << 20;

    const SMALL: u8 = 1;
    const HUGE: u8 = 2;

    /// With the feature `alloc-check`, freed blocks are filled with [`POISON`], which is
    /// checked when they are handed out again, and every block taken from a list must lie on
    /// its page. A block written after it was freed, a block freed twice or a corrupted list
    /// then stops the program with a message instead of corrupting memory further.
    const CHECK: bool = cfg!(feature = "alloc-check");
    const POISON: u8 = 0xdb;

    /// Stops the program over a corrupted heap, without allocating.
    #[cold]
    fn corrupt(what: &str, at: *const u8) -> ! {
        let mut text = [0u8; 160];
        let mut n = 0;
        for &b in b"tx0 allocator: ".iter().chain(what.as_bytes()).chain(b" at 0x") {
            if n < text.len() {
                text[n] = b;
                n += 1;
            }
        }
        for shift in (0..16).rev() {
            if n < text.len() {
                text[n] = b"0123456789abcdef"[(at.addr() >> (shift * 4)) & 15];
                n += 1;
            }
        }
        if n < text.len() {
            text[n] = b'\n';
            n += 1;
        }
        os::error(&text[..n]);
        std::process::abort()
    }

    /// Fills a block that is being freed with [`POISON`] after its link, first making sure
    /// it is not poisoned already.
    ///
    /// # Safety
    ///
    /// `block` is a live block of `page`.
    unsafe fn poison(page: *mut Page, block: *mut u8) {
        // SAFETY: the block is the caller's until it is on a list.
        unsafe {
            let size = (*page).size as usize;
            // A live block holds no poison but what the program wrote, since [`unmark`]
            // clears all of it: only a block poisoned from its link to its end was freed.
            if size >= 24 && (8..size).all(|i| *block.add(i) == POISON) {
                corrupt("a block was freed twice", block);
            }
            // Volatile for the reason given at `set_next`.
            for i in 8..size {
                block.add(i).write_volatile(POISON);
            }
        }
    }

    /// Clears the poison of a block that is being handed out, all of it: the bytes the
    /// program does not write stay as they are, and safe code copies them along with the
    /// rest, as a `Vec` does when it moves elements whose padding or variant leaves bytes
    /// unwritten. Poison left there would make a later free of a live block, or of the
    /// block it was copied to, look like a second one.
    ///
    /// # Safety
    ///
    /// `block` is a block of `page` that is being handed out.
    unsafe fn unmark(page: *mut Page, block: *mut u8) {
        // SAFETY: the block is the caller's.
        unsafe {
            let size = (*page).size as usize;
            if size >= 24 {
                // Volatile for the reason given at `set_next`: the program may never read
                // these bytes, so plain stores could be dropped as dead.
                for i in 8..size {
                    block.add(i).write_volatile(0);
                }
            }
        }
    }

    /// Makes sure `block`, taken from a list of `page`, is one of its blocks, and that it
    /// was not written since it was freed if `poisoned`.
    ///
    /// # Safety
    ///
    /// The calling thread owns the page.
    unsafe fn verify(page: *mut Page, block: *mut u8, poisoned: bool) {
        // SAFETY: a block on the page lies in its units; nothing is read before that is known.
        unsafe {
            let size = (*page).size as usize;
            let data = page_data(page);
            let offset = block.addr().wrapping_sub(data.addr());
            if offset >= (*page).bump as usize * size || !offset.is_multiple_of(size) {
                corrupt("a free list points outside its page", block);
            }
            if poisoned && (8..size).any(|i| *block.add(i) != POISON) {
                corrupt("a block was written after it was freed", block);
            }
        }
    }

    /// The class that serves `size` bytes at the minimum alignment.
    pub(super) const fn class_of(size: usize) -> usize {
        if size <= 8 {
            0
        } else if size <= 128 {
            size.div_ceil(16)
        } else {
            let k = (usize::BITS - 1 - (size - 1).leading_zeros()) as usize;
            let step = ((size - 1) >> (k - 2)) & 3;
            9 + (k - 7) * 4 + step
        }
    }

    /// The block size of a class.
    pub(super) const fn class_size(class: usize) -> usize {
        if class == 0 {
            8
        } else if class <= 8 {
            class * 16
        } else {
            let k = 7 + (class - 9) / 4;
            let step = (class - 9) % 4;
            (1 << k) + (step + 1) * (1 << (k - 2))
        }
    }

    /// Units per page of a class: at least four blocks.
    pub(super) const fn class_units(class: usize) -> usize {
        let units = (class_size(class) * 4).div_ceil(UNIT);
        if units == 0 { 1 } else { units }
    }

    /// The class for a request, or `None` if it is huge.
    pub(super) const fn class_for(size: usize, align: usize) -> Option<usize> {
        if align <= MIN_ALIGN {
            let size = if size < align { align } else { size };
            if size <= MAX_SMALL { Some(class_of(if size == 0 { 1 } else { size })) } else { None }
        } else if align <= UNIT {
            // Power-of-two classes start every block at a multiple of their size.
            let size = if size < align { align } else { size }.next_power_of_two();
            if size <= MAX_SMALL { Some(class_of(size)) } else { None }
        } else {
            None
        }
    }

    /// The first run of `n` clear bits in `used`, above bit 0.
    pub(super) fn find_run(used: u64, n: usize) -> Option<usize> {
        let mask = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        (1..=UNITS - n).find(|&start| used & (mask << start) == 0)
    }

    fn run_mask(start: usize, n: usize) -> u64 {
        (if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }) << start
    }

    #[repr(C)]
    struct Block {
        next: *mut Block,
    }

    /// Links a free block to the next one on its list.
    ///
    /// The link is written to memory that the program has just freed, and the compiler knows
    /// `__rust_dealloc` as a function that frees: once the allocator is inlined into a caller
    /// (fat LTO with PGO does this), a plain store there is a dead store into freed memory and
    /// may be removed. The next block handed out then follows whatever the program last wrote
    /// into the block. A volatile store cannot be removed.
    ///
    /// # Safety
    ///
    /// `block` is a free block that the calling thread may write.
    #[inline]
    unsafe fn set_next(block: *mut Block, next: *mut Block) {
        // SAFETY: guaranteed by the caller.
        unsafe { ptr::addr_of_mut!((*block).next).write_volatile(next) }
    }

    /// The block after `block` on its list; read as it is written, see [`set_next`].
    ///
    /// # Safety
    ///
    /// `block` is a free block on a list the calling thread may read.
    #[inline]
    unsafe fn next_of(block: *mut Block) -> *mut Block {
        // SAFETY: guaranteed by the caller.
        unsafe { ptr::addr_of!((*block).next).read_volatile() }
    }

    /// One unit's descriptor. Only the descriptor of a page's first unit is used as the page;
    /// the others only point back to it with `start`.
    #[repr(C)]
    struct Page {
        free: *mut Block,
        /// Blocks freed by other threads, owned by them until the owner swaps the list out.
        thread_free: AtomicPtr<Block>,
        /// Parked in the heap's full list.
        full: AtomicBool,
        start: u8,
        units: u8,
        class: u8,
        /// Blocks handed out and not freed by the owner or taken back from `thread_free`.
        used: u32,
        /// Blocks carved so far.
        bump: u32,
        capacity: u32,
        size: u32,
        prev: *mut Page,
        next: *mut Page,
    }

    #[repr(C)]
    struct Segment {
        kind: u8,
        heap: *mut Heap,
        /// Units in use, bit 0 being the header.
        used: u64,
        /// Free units whose memory may still be resident.
        dirty: u64,
        /// Dirty units that were already dirty at the last purge.
        old: u64,
        /// For a huge block: the length of the mapping and the offset of the block.
        map_len: usize,
        offset: usize,
        prev: *mut Segment,
        next: *mut Segment,
        /// Frees by other threads that may still read the segment, after the block went onto
        /// a page's list. The segment is not given back while there are any.
        remote: Remote,
        pages: [Page; UNITS],
    }

    /// A counter on a cache line of its own, so that other threads changing it do not slow
    /// down the owner, which changes the fields next to it.
    #[repr(C, align(64))]
    struct Remote(AtomicUsize);

    const _: () = assert!(size_of::<Segment>() <= UNIT);

    #[repr(C)]
    struct Heap {
        queue: [*mut Page; CLASSES],
        full: [*mut Page; CLASSES],
        /// A remote free reached a parked page of this class.
        pending: [AtomicBool; CLASSES],
        segments: *mut Segment,
        retired: usize,
        /// Units held by the heap's pages.
        units: usize,
        /// Units of the pages made since the last sweep.
        fresh: usize,
        /// Monotonic time before which no purge happens.
        purge_at: u64,
        huge: [*mut Segment; HUGE_CACHE_SLOTS],
        huge_bytes: usize,
        /// Next heap in the list of parked heaps.
        next: *mut Heap,
    }

    // A null heap pointer means the thread has none yet; `DEAD` means its heap was parked
    // when the thread ended, and later allocations go to the shared heap.
    const DEAD: *mut Heap = ptr::without_provenance_mut(1);

    thread_local! {
        static HEAP: Cell<*mut Heap> = const { Cell::new(null_mut()) };
        static GUARD: Guard = const { Guard };
    }

    struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            let heap = HEAP.with(|h| h.replace(DEAD));
            if heap != DEAD && !heap.is_null() {
                // SAFETY: the heap belonged to this thread, which will not use it again.
                unsafe { park(heap) };
            }
        }
    }

    struct SpinLock(AtomicBool);

    impl SpinLock {
        fn lock(&self) {
            let mut spins = 0u32;
            while self.0.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
                spins += 1;
                if spins < 64 {
                    std::hint::spin_loop();
                } else {
                    std::thread::yield_now();
                }
            }
        }

        fn unlock(&self) {
            self.0.store(false, Release);
        }
    }

    static PARKED_LOCK: SpinLock = SpinLock(AtomicBool::new(false));
    static PARKED: AtomicPtr<Heap> = AtomicPtr::new(null_mut());
    static SHARED_LOCK: SpinLock = SpinLock(AtomicBool::new(false));
    static SHARED: AtomicPtr<Heap> = AtomicPtr::new(null_mut());
    static MAPPED: AtomicUsize = AtomicUsize::new(0);
    /// Where the next segment is tried first: just below the last one.
    static NEXT_END: AtomicUsize = AtomicUsize::new(0);

    mod os {
        use std::ffi::{c_int, c_void};

        const PROT_READ: c_int = 1;
        const PROT_WRITE: c_int = 2;
        const MAP_PRIVATE: c_int = 2;
        #[cfg(target_os = "linux")]
        const MAP_ANONYMOUS: c_int = 0x20;
        #[cfg(target_os = "macos")]
        const MAP_ANONYMOUS: c_int = 0x1000;
        #[cfg(target_os = "linux")]
        const MAP_NORESERVE: c_int = 0x4000;
        #[cfg(target_os = "macos")]
        const MAP_NORESERVE: c_int = 0;
        #[cfg(target_os = "macos")]
        const MAP_FIXED: c_int = 0x10;
        #[cfg(target_os = "linux")]
        const MADV_DONTNEED: c_int = 4;
        const MAP_FAILED: *mut c_void = std::ptr::without_provenance_mut(usize::MAX);

        unsafe extern "C" {
            fn mmap(
                addr: *mut c_void,
                len: usize,
                prot: c_int,
                flags: c_int,
                fd: c_int,
                off: i64,
            ) -> *mut c_void;
            fn munmap(addr: *mut c_void, len: usize) -> c_int;
            #[cfg(target_os = "linux")]
            fn madvise(addr: *mut c_void, len: usize, advice: c_int) -> c_int;
            #[cfg(target_os = "linux")]
            fn mremap(old: *mut c_void, old_len: usize, new_len: usize, flags: c_int, ...) -> *mut c_void;
            fn clock_gettime(clock: c_int, time: *mut Timespec) -> c_int;
            fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
        }

        /// Writes `text` to standard error, without allocating.
        pub(super) fn error(text: &[u8]) {
            // SAFETY: the buffer is valid for its length.
            unsafe { write(2, text.as_ptr().cast(), text.len()) };
        }

        #[repr(C)]
        struct Timespec {
            sec: i64,
            nsec: i64,
        }

        #[cfg(target_os = "linux")]
        const CLOCK_MONOTONIC: c_int = 1;
        #[cfg(target_os = "macos")]
        const CLOCK_MONOTONIC: c_int = 6;

        /// Nanoseconds on the monotonic clock.
        pub(super) fn now() -> u64 {
            let mut time = Timespec { sec: 0, nsec: 0 };
            // SAFETY: `time` is a valid timespec to write to.
            unsafe { clock_gettime(CLOCK_MONOTONIC, &raw mut time) };
            (time.sec.cast_unsigned()).wrapping_mul(1_000_000_000).wrapping_add(time.nsec.cast_unsigned())
        }

        /// Fresh zeroed memory, or null.
        pub(super) fn map(hint: usize, len: usize) -> *mut u8 {
            // SAFETY: an anonymous private mapping without MAP_FIXED touches no existing memory.
            let p = unsafe {
                mmap(
                    std::ptr::without_provenance_mut(hint),
                    len,
                    PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE,
                    -1,
                    0,
                )
            };
            if p == MAP_FAILED { std::ptr::null_mut() } else { p.cast() }
        }

        /// # Safety
        ///
        /// The range must be mapped by this allocator and hold nothing that is still used.
        pub(super) unsafe fn unmap(p: *mut u8, len: usize) {
            // SAFETY: guaranteed by the caller.
            unsafe { munmap(p.cast(), len) };
        }

        /// # Safety
        ///
        /// The range must be mapped by this allocator and hold nothing that is still used.
        #[cfg(target_os = "linux")]
        pub(super) unsafe fn discard(p: *mut u8, len: usize) {
            // SAFETY: guaranteed by the caller; the pages read as zero afterwards.
            unsafe { madvise(p.cast(), len, MADV_DONTNEED) };
        }

        /// # Safety
        ///
        /// The range must be mapped by this allocator and hold nothing that is still used.
        #[cfg(target_os = "macos")]
        pub(super) unsafe fn discard(p: *mut u8, len: usize) {
            // macOS has no advice that frees the pages at once and makes them read as zero:
            // pages given up with MADV_FREE stay counted as resident until the system needs
            // them. The range is replaced by a fresh mapping in place instead.
            // SAFETY: guaranteed by the caller; MAP_FIXED replaces only this range, which
            // belongs to the allocator, and the new pages read as zero.
            unsafe {
                mmap(p.cast(), len, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0)
            };
        }

        /// Grows a mapping without moving it.
        ///
        /// # Safety
        ///
        /// `p` and `len` must be a mapping of this allocator.
        #[cfg(target_os = "linux")]
        pub(super) unsafe fn grow(p: *mut u8, len: usize, new_len: usize) -> bool {
            // SAFETY: guaranteed by the caller; without MREMAP_MAYMOVE nothing else is touched.
            unsafe { mremap(p.cast(), len, new_len, 0) == p.cast() }
        }

        /// Grows a mapping without moving it, by mapping the range after it if that is free.
        ///
        /// # Safety
        ///
        /// `p` and `len` must be a mapping of this allocator.
        #[cfg(target_os = "macos")]
        pub(super) unsafe fn grow(p: *mut u8, len: usize, new_len: usize) -> bool {
            let want = p.wrapping_add(len);
            let more = new_len - len;
            // SAFETY: without MAP_FIXED the address is only a hint, so nothing mapped is
            // touched; a mapping elsewhere is unused and given back at once.
            unsafe {
                let got = mmap(want.cast(), more, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                if got == want.cast() {
                    return true;
                }
                if got != MAP_FAILED {
                    munmap(got, more);
                }
            }
            false
        }
    }

    fn map(len: usize) -> *mut u8 {
        let p = os::map(0, len);
        if !p.is_null() {
            MAPPED.fetch_add(len, Relaxed);
        }
        p
    }

    /// # Safety
    ///
    /// As [`os::unmap`].
    unsafe fn unmap(p: *mut u8, len: usize) {
        MAPPED.fetch_sub(len, Relaxed);
        // SAFETY: guaranteed by the caller.
        unsafe { os::unmap(p, len) };
    }

    /// A zeroed mapping of `len` bytes (a multiple of the unit) aligned to a segment.
    fn map_aligned(len: usize) -> *mut u8 {
        // Mappings grow downwards, so the space just below the last segment is usually free.
        let end = NEXT_END.load(Relaxed);
        if end > len + SEGMENT {
            let want = (end - len) & !(SEGMENT - 1);
            let p = os::map(want, len);
            if p.addr() == want {
                NEXT_END.store(want, Relaxed);
                MAPPED.fetch_add(len, Relaxed);
                return p;
            }
            if !p.is_null() {
                // SAFETY: just mapped, unused.
                unsafe { os::unmap(p, len) };
            }
        }
        let Some(over) = len.checked_add(SEGMENT) else { return null_mut() };
        let p = os::map(0, over);
        if p.is_null() {
            return p;
        }
        let head = p.addr().next_multiple_of(SEGMENT) - p.addr();
        // SAFETY: both pieces are parts of the mapping just made, unused.
        unsafe {
            if head > 0 {
                os::unmap(p, head);
            }
            if over - head > len {
                os::unmap(p.add(head + len), over - head - len);
            }
        }
        let p = p.wrapping_add(head);
        NEXT_END.store(p.addr(), Relaxed);
        MAPPED.fetch_add(len, Relaxed);
        p
    }

    fn segment_of(p: *mut u8) -> *mut Segment {
        p.map_addr(|a| a & !(SEGMENT - 1)).cast()
    }

    /// # Safety
    ///
    /// `page` must be the first descriptor of a page in use.
    unsafe fn page_data(page: *mut Page) -> *mut u8 {
        let base = page.cast::<u8>().map_addr(|a| a & !(SEGMENT - 1));
        // SAFETY: the page's units lie inside its segment.
        unsafe { base.add(usize::from((*page).start) << UNIT_SHIFT) }
    }

    fn current() -> *mut Heap {
        HEAP.with(Cell::get)
    }

    /// A heap for this thread: its own, a parked one, or a new one.
    #[cold]
    fn init() -> *mut Heap {
        PARKED_LOCK.lock();
        let heap = PARKED.load(Relaxed);
        if !heap.is_null() {
            // SAFETY: parked heaps are only touched under the lock.
            PARKED.store(unsafe { (*heap).next }, Relaxed);
        }
        PARKED_LOCK.unlock();
        let heap = if heap.is_null() { new_heap() } else { heap };
        if heap.is_null() {
            return heap;
        }
        HEAP.with(|h| h.set(heap));
        // Registering the destructor may allocate, which now finds the heap.
        let _ = GUARD.try_with(|_| ());
        heap
    }

    fn new_heap() -> *mut Heap {
        // Zeroed memory is an empty heap: null pointers, zero counts, false flags.
        map(size_of::<Heap>().next_multiple_of(4096)).cast()
    }

    /// Trims a heap whose thread ended and parks it for the next thread.
    ///
    /// # Safety
    ///
    /// No thread may use the heap any more.
    unsafe fn park(heap: *mut Heap) {
        // SAFETY: the heap is ours until it is in the list.
        unsafe { trim_heap(heap) };
        PARKED_LOCK.lock();
        // SAFETY: as above.
        unsafe { (*heap).next = PARKED.load(Relaxed) };
        PARKED.store(heap, Relaxed);
        PARKED_LOCK.unlock();
    }

    /// Runs `f` on the heap shared by threads whose own heap is gone.
    fn with_shared<T>(f: impl FnOnce(*mut Heap) -> T) -> T {
        SHARED_LOCK.lock();
        let mut heap = SHARED.load(Relaxed);
        if heap.is_null() {
            heap = new_heap();
            SHARED.store(heap, Relaxed);
        }
        let out = f(heap);
        SHARED_LOCK.unlock();
        out
    }

    // Doubly linked page lists.

    /// # Safety
    ///
    /// `page` is in no list; `head` belongs to the calling heap.
    unsafe fn push(head: &mut *mut Page, page: *mut Page) {
        // SAFETY: guaranteed by the caller.
        unsafe {
            (*page).prev = null_mut();
            (*page).next = *head;
            if !head.is_null() {
                (**head).prev = page;
            }
        }
        *head = page;
    }

    /// # Safety
    ///
    /// `page` is in the list at `head`.
    unsafe fn remove(head: &mut *mut Page, page: *mut Page) {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let (prev, next) = ((*page).prev, (*page).next);
            if prev.is_null() {
                *head = next;
            } else {
                (*prev).next = next;
            }
            if !next.is_null() {
                (*next).prev = prev;
            }
            (*page).prev = null_mut();
            (*page).next = null_mut();
        }
    }

    /// Takes over the blocks other threads freed on a page.
    ///
    /// # Safety
    ///
    /// The calling thread owns the page.
    unsafe fn collect(page: *mut Page) {
        // SAFETY: the owner may take the list; the blocks in it are free.
        unsafe {
            if (*page).thread_free.load(Relaxed).is_null() {
                return;
            }
            let first = (*page).thread_free.swap(null_mut(), Acquire);
            let mut last = first;
            let mut count = 1;
            if CHECK {
                verify(page, first.cast(), true);
            }
            while !next_of(last).is_null() {
                last = next_of(last);
                if CHECK {
                    verify(page, last.cast(), true);
                }
                count += 1;
            }
            set_next(last, (*page).free);
            (*page).free = first;
            (*page).used -= count;
        }
    }

    /// A block from a page, or null if it is full.
    ///
    /// # Safety
    ///
    /// The calling thread owns the page.
    #[inline]
    unsafe fn pop(page: *mut Page) -> *mut u8 {
        // SAFETY: the owner may change its page; carved blocks lie inside it.
        unsafe {
            let block = (*page).free;
            if !block.is_null() {
                if CHECK {
                    verify(page, block.cast(), true);
                    unmark(page, block.cast());
                }
                (*page).free = next_of(block);
                (*page).used += 1;
                return block.cast();
            }
            if (*page).bump < (*page).capacity {
                let p = page_data(page).add((*page).bump as usize * (*page).size as usize);
                if CHECK {
                    unmark(page, p);
                }
                (*page).bump += 1;
                (*page).used += 1;
                return p;
            }
            null_mut()
        }
    }

    /// # Safety
    ///
    /// The calling thread owns the heap.
    #[inline]
    unsafe fn alloc_small(heap: *mut Heap, class: usize) -> *mut u8 {
        // SAFETY: the heap is ours.
        unsafe {
            let page = (*heap).queue[class];
            if !page.is_null() {
                let p = pop(page);
                if !p.is_null() {
                    return p;
                }
            }
            alloc_slow(heap, class)
        }
    }

    /// # Safety
    ///
    /// The calling thread owns the heap.
    #[cold]
    unsafe fn alloc_slow(heap: *mut Heap, class: usize) -> *mut u8 {
        // SAFETY: the heap and its pages are ours.
        unsafe {
            loop {
                loop {
                    let page = (*heap).queue[class];
                    if page.is_null() {
                        break;
                    }
                    collect(page);
                    let p = pop(page);
                    if !p.is_null() {
                        return p;
                    }
                    remove(&mut (*heap).queue[class], page);
                    push(&mut (*heap).full[class], page);
                    (*page).full.store(true, SeqCst);
                    // A remote free that did not yet see the flag is in the list now.
                    if !(*page).thread_free.load(SeqCst).is_null() {
                        (*page).full.store(false, Relaxed);
                        remove(&mut (*heap).full[class], page);
                        push(&mut (*heap).queue[class], page);
                    }
                }
                if !(*heap).pending[class].swap(false, Acquire) {
                    break;
                }
                let mut page = (*heap).full[class];
                while !page.is_null() {
                    let next = (*page).next;
                    if !(*page).thread_free.load(Acquire).is_null() {
                        (*page).full.store(false, Relaxed);
                        remove(&mut (*heap).full[class], page);
                        push(&mut (*heap).queue[class], page);
                    }
                    page = next;
                }
                if (*heap).queue[class].is_null() {
                    break;
                }
            }
            if (*heap).fresh >= SWEEP_EVERY.max((*heap).units / 8) {
                sweep(heap);
            }
            let page = new_page(heap, class);
            if page.is_null() {
                return null_mut();
            }
            push(&mut (*heap).queue[class], page);
            pop(page)
        }
    }

    /// # Safety
    ///
    /// The calling thread owns the heap.
    // Units, classes and starts are below 64, and sizes and capacities below 2^20.
    #[allow(clippy::cast_possible_truncation)]
    unsafe fn new_page(heap: *mut Heap, class: usize) -> *mut Page {
        let units = class_units(class);
        // SAFETY: the heap and its segments are ours.
        unsafe {
            let mut segment = (*heap).segments;
            let mut start = None;
            while !segment.is_null() {
                start = find_run((*segment).used, units);
                if start.is_some() {
                    break;
                }
                segment = (*segment).next;
            }
            let start = if let Some(start) = start {
                start
            } else {
                segment = map_aligned(SEGMENT).cast();
                if segment.is_null() {
                    return null_mut();
                }
                (*segment).kind = SMALL;
                (*segment).heap = heap;
                (*segment).used = 1;
                (*segment).next = (*heap).segments;
                if !(*heap).segments.is_null() {
                    (*(*heap).segments).prev = segment;
                }
                (*heap).segments = segment;
                1
            };
            let mask = run_mask(start, units);
            (*heap).units += units;
            (*heap).fresh += units;
            (*segment).used |= mask;
            (*segment).dirty &= !mask;
            (*segment).old &= !mask;
            let pages = ptr::addr_of_mut!((*segment).pages).cast::<Page>();
            for unit in start..start + units {
                (*pages.add(unit)).start = start as u8;
            }
            let page = pages.add(start);
            let size = class_size(class);
            (*page).free = null_mut();
            (*page).full.store(false, Relaxed);
            (*page).units = units as u8;
            (*page).class = class as u8;
            (*page).used = 0;
            (*page).bump = 0;
            (*page).size = size as u32;
            (*page).capacity = (units * UNIT / size) as u32;
            page
        }
    }

    /// Takes over the blocks other threads freed on every page of the heap and gives back
    /// the pages that are empty then; units that were free at the last sweep and still are
    /// go back to the system.
    ///
    /// A block freed by another thread is otherwise taken over only when the owner next needs
    /// a block of its class. A thread whose requests move on to other classes, such as one
    /// that reads ever longer messages and hands each to a thread that frees it, would keep
    /// the pages of every class it left behind, all but empty. This runs when the heap needs
    /// a new page after it made enough of them since the last sweep.
    ///
    /// # Safety
    ///
    /// The calling thread owns the heap.
    unsafe fn sweep(heap: *mut Heap) {
        // SAFETY: the heap and its pages are ours.
        unsafe {
            (*heap).fresh = 0;
            for class in 0..CLASSES {
                if (*heap).pending[class].swap(false, Acquire) {
                    let mut page = (*heap).full[class];
                    while !page.is_null() {
                        let next = (*page).next;
                        if !(*page).thread_free.load(Acquire).is_null() {
                            (*page).full.store(false, Relaxed);
                            remove(&mut (*heap).full[class], page);
                            push(&mut (*heap).queue[class], page);
                        }
                        page = next;
                    }
                }
                let mut page = (*heap).queue[class];
                while !page.is_null() {
                    let next = (*page).next;
                    collect(page);
                    if (*page).used == 0 {
                        remove(&mut (*heap).queue[class], page);
                        retire(heap, page, true);
                    }
                    page = next;
                }
            }
            // Units that stayed free since the last sweep go back to the system.
            purge(heap, false);
        }
    }

    /// Gives an empty page back to its segment. When trimming, an empty segment goes back to
    /// the system at once; otherwise at a purge, once it has stayed empty.
    ///
    /// # Safety
    ///
    /// The calling thread owns the heap, and the page is empty and in no list.
    unsafe fn retire(heap: *mut Heap, page: *mut Page, keep_segment: bool) {
        // SAFETY: the heap, segment and page are ours; no block of the page is in use.
        unsafe {
            let segment = segment_of(page.cast());
            let units = usize::from((*page).units);
            let mask = run_mask(usize::from((*page).start), units);
            (*segment).used &= !mask;
            (*segment).dirty |= mask;
            (*heap).units -= units;
            (*heap).retired += units;
            let released = (*segment).used == 1 && !keep_segment && release_segment(heap, segment);
            if !released && (*heap).retired >= PURGE_EVERY {
                let now = os::now();
                if now >= (*heap).purge_at {
                    purge(heap, false);
                    (*heap).purge_at = now + PURGE_DELAY_NS;
                }
            }
        }
    }

    /// Unmaps an empty segment, unless another thread that freed a block in it may still
    /// read it; then it stays, empty, until a later purge. Says whether it went.
    ///
    /// # Safety
    ///
    /// The calling thread owns the heap, and no unit of the segment is in use.
    unsafe fn release_segment(heap: *mut Heap, segment: *mut Segment) -> bool {
        // SAFETY: as guaranteed.
        unsafe {
            if (*segment).remote.0.load(Acquire) != 0 {
                return false;
            }
            let (prev, next) = ((*segment).prev, (*segment).next);
            if prev.is_null() {
                (*heap).segments = next;
            } else {
                (*prev).next = next;
            }
            if !next.is_null() {
                (*next).prev = prev;
            }
            unmap(segment.cast(), SEGMENT);
            true
        }
    }

    /// Hands free units back to the system: all of them, or those that were already free at
    /// the previous purge, so units that are reused quickly keep their memory. Segments that
    /// are empty and have nothing left to hand back are unmapped, except the heap's last one
    /// unless everything goes.
    ///
    /// # Safety
    ///
    /// The calling thread owns the heap.
    unsafe fn purge(heap: *mut Heap, all: bool) {
        // SAFETY: the heap and segments are ours; dirty units hold no blocks.
        unsafe {
            (*heap).retired = 0;
            let mut segment = (*heap).segments;
            while !segment.is_null() {
                let mut purge = if all { (*segment).dirty } else { (*segment).dirty & (*segment).old };
                (*segment).dirty &= !purge;
                (*segment).old = (*segment).dirty;
                let next = (*segment).next;
                let only = (*heap).segments == segment && next.is_null();
                if (*segment).used == 1
                    && (all || ((*segment).dirty == 0 && !only))
                    && release_segment(heap, segment)
                {
                    segment = next;
                    continue;
                }
                while purge != 0 {
                    let start = purge.trailing_zeros() as usize;
                    let len = (purge >> start).trailing_ones() as usize;
                    os::discard(segment.cast::<u8>().add(start << UNIT_SHIFT), len << UNIT_SHIFT);
                    purge &= !run_mask(start, len);
                }
                segment = next;
            }
        }
    }

    /// Takes over remote frees, gives back empty pages and segments, and hands their memory
    /// and the cached huge blocks back to the system.
    ///
    /// # Safety
    ///
    /// The calling thread owns the heap.
    unsafe fn trim_heap(heap: *mut Heap) {
        // SAFETY: the heap and everything in it are ours.
        unsafe {
            for class in 0..CLASSES {
                (*heap).pending[class].store(false, Relaxed);
                let mut page = (*heap).full[class];
                while !page.is_null() {
                    let next = (*page).next;
                    (*page).full.store(false, SeqCst);
                    remove(&mut (*heap).full[class], page);
                    push(&mut (*heap).queue[class], page);
                    page = next;
                }
                let mut page = (*heap).queue[class];
                while !page.is_null() {
                    let next = (*page).next;
                    collect(page);
                    if (*page).used == 0 {
                        remove(&mut (*heap).queue[class], page);
                        retire(heap, page, false);
                    }
                    page = next;
                }
            }
            purge(heap, true);
            for slot in &mut (*heap).huge {
                if !slot.is_null() {
                    unmap(slot.cast(), (**slot).map_len);
                    *slot = null_mut();
                }
            }
            (*heap).huge_bytes = 0;
        }
    }

    /// # Safety
    ///
    /// The calling thread owns the heap.
    unsafe fn alloc_huge(heap: *mut Heap, size: usize, align: usize, zero: bool) -> *mut u8 {
        let offset = align.max(UNIT);
        if offset >= SEGMENT {
            return null_mut();
        }
        let Some(len) = offset.checked_add(size).and_then(|n| n.checked_next_multiple_of(UNIT)) else {
            return null_mut();
        };
        // SAFETY: the heap and its cache are ours; a cached mapping holds no live block.
        unsafe {
            let mut segment = null_mut::<Segment>();
            for slot in &mut (*heap).huge {
                if !slot.is_null() && (**slot).map_len >= len && (**slot).map_len / 2 <= len {
                    segment = *slot;
                    *slot = null_mut();
                    (*heap).huge_bytes -= (*segment).map_len;
                    break;
                }
            }
            let fresh = segment.is_null();
            if fresh {
                segment = map_aligned(len).cast();
                if segment.is_null() {
                    return null_mut();
                }
                (*segment).kind = HUGE;
                (*segment).map_len = len;
            }
            (*segment).heap = heap;
            (*segment).offset = offset;
            let p = segment.cast::<u8>().add(offset);
            if zero && !fresh {
                p.write_bytes(0, size);
            }
            p
        }
    }

    /// # Safety
    ///
    /// `segment` holds a live huge block that is not used any more.
    unsafe fn free_huge(segment: *mut Segment, heap: *mut Heap) {
        // SAFETY: only the owner touches its cache; everyone may unmap a dead huge block.
        unsafe {
            let len = (*segment).map_len;
            if (*segment).heap == heap && heap != DEAD && !heap.is_null() && len <= HUGE_CACHE_BYTES {
                if (*heap).huge_bytes + len > HUGE_CACHE_BYTES {
                    for slot in &mut (*heap).huge {
                        if !slot.is_null() {
                            (*heap).huge_bytes -= (**slot).map_len;
                            unmap(slot.cast(), (**slot).map_len);
                            *slot = null_mut();
                        }
                    }
                }
                if let Some(slot) = (*heap).huge.iter_mut().find(|slot| slot.is_null()) {
                    *slot = segment;
                    (*heap).huge_bytes += len;
                    return;
                }
            }
            unmap(segment.cast(), len);
        }
    }

    /// Never inlined: in a caller, the compiler knows `p` as memory that is being freed, and
    /// may drop any store through it as dead, among them the links of the free lists and
    /// the headers of huge blocks (see [`set_next`]). Here `p` is a plain pointer.
    ///
    /// # Safety
    ///
    /// `p` is a live block of this allocator.
    #[inline(never)]
    unsafe fn free(p: *mut u8) {
        let segment = segment_of(p);
        let heap = current();
        // SAFETY: a live block's segment and page descriptors stay valid until it is freed;
        // only the owner changes the page's plain fields.
        unsafe {
            if (*segment).kind == HUGE {
                free_huge(segment, heap);
                return;
            }
            let pages = ptr::addr_of_mut!((*segment).pages).cast::<Page>();
            let page = pages.add(usize::from((*pages.add((p.addr() - segment.addr()) >> UNIT_SHIFT)).start));
            // Every block is aligned to at least 8 bytes.
            #[allow(clippy::cast_ptr_alignment)]
            let block = p.cast::<Block>();
            if CHECK {
                poison(page, p);
            }
            if (*segment).heap == heap {
                set_next(block, (*page).free);
                (*page).free = block;
                (*page).used -= 1;
                let class = usize::from((*page).class);
                if (*page).full.load(Relaxed) {
                    (*page).full.store(false, Relaxed);
                    remove(&mut (*heap).full[class], page);
                    push(&mut (*heap).queue[class], page);
                }
                if (*page).used == 0 {
                    // Keep a class's last small page, so one block allocated and freed in a
                    // loop does not map and unmap memory each time.
                    let last = (*heap).queue[class] == page && (*page).next.is_null();
                    if last && (*page).units <= 2 {
                        (*page).free = null_mut();
                        (*page).bump = 0;
                    } else {
                        remove(&mut (*heap).queue[class], page);
                        retire(heap, page, true);
                    }
                }
            } else {
                // Once the block is on the list, the owner may take it, find the page empty,
                // and give the segment back. Until this thread is done with the segment, the
                // count of remote frees in it keeps it mapped; the block is still in use while
                // the count goes up, so the segment cannot be gone before.
                let owner = (*segment).heap;
                let class = usize::from((*page).class);
                (*segment).remote.0.fetch_add(1, SeqCst);
                let mut first = (*page).thread_free.load(Relaxed);
                loop {
                    set_next(block, first);
                    match (*page).thread_free.compare_exchange_weak(first, block, SeqCst, Relaxed) {
                        Ok(_) => break,
                        Err(now) => first = now,
                    }
                }
                if (*page).full.load(SeqCst) {
                    (*owner).pending[class].store(true, Release);
                }
                (*segment).remote.0.fetch_sub(1, Release);
            }
        }
    }

    /// # Safety
    ///
    /// The calling thread owns the heap.
    unsafe fn alloc_in(heap: *mut Heap, layout: Layout, zero: bool) -> *mut u8 {
        // SAFETY: the heap is ours.
        unsafe {
            match class_for(layout.size(), layout.align()) {
                Some(class) => {
                    let p = alloc_small(heap, class);
                    if zero && !p.is_null() {
                        p.write_bytes(0, layout.size());
                    }
                    p
                }
                None => alloc_huge(heap, layout.size(), layout.align(), zero),
            }
        }
    }

    fn alloc(layout: Layout, zero: bool) -> *mut u8 {
        let mut heap = current();
        if heap.is_null() {
            heap = init();
            if heap.is_null() {
                return null_mut();
            }
        }
        if heap == DEAD {
            // SAFETY: the shared heap is used under its lock.
            return with_shared(|heap| unsafe { alloc_in(heap, layout, zero) });
        }
        // SAFETY: the heap is this thread's.
        unsafe { alloc_in(heap, layout, zero) }
    }

    // SAFETY: blocks are disjoint, aligned as asked, and live until freed; see the module
    // documentation for how threads share segments.
    unsafe impl GlobalAlloc for Inner {
        #[inline]
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            alloc(layout, false)
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            alloc(layout, true)
        }

        unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
            // SAFETY: the caller hands back a live block.
            unsafe { free(ptr) }
        }

        // Never inlined, as `free`: in a caller, the compiler may take `ptr` for memory that
        // is being freed and drop the stores to a huge block's header.
        #[inline(never)]
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            let segment = segment_of(ptr);
            // SAFETY: the block is live, so its descriptors are valid; a huge block belongs to
            // whoever holds it, so its header may be changed.
            unsafe {
                if (*segment).kind == HUGE {
                    if class_for(new_size, layout.align()).is_none() {
                        let offset = (*segment).offset;
                        let len = (*segment).map_len;
                        if let Some(new_len) =
                            offset.checked_add(new_size).and_then(|n| n.checked_next_multiple_of(UNIT))
                        {
                            if new_len <= len {
                                if len - new_len >= HUGE_SHRINK {
                                    unmap(segment.cast::<u8>().add(new_len), len - new_len);
                                    (*segment).map_len = new_len;
                                }
                                return ptr;
                            }
                            if os::grow(segment.cast(), len, new_len) {
                                MAPPED.fetch_add(new_len - len, Relaxed);
                                (*segment).map_len = new_len;
                                return ptr;
                            }
                        }
                    }
                } else {
                    let pages = ptr::addr_of_mut!((*segment).pages).cast::<Page>();
                    let page = pages
                        .add(usize::from((*pages.add((ptr.addr() - segment.addr()) >> UNIT_SHIFT)).start));
                    if class_for(new_size, layout.align()) == Some(usize::from((*page).class)) {
                        return ptr;
                    }
                }
                let new = alloc(Layout::from_size_align_unchecked(new_size, layout.align()), false);
                if !new.is_null() {
                    ptr::copy_nonoverlapping(ptr, new, layout.size().min(new_size));
                    free(ptr);
                }
                new
            }
        }
    }

    pub(super) fn trim() {
        let heap = current();
        if heap != DEAD && !heap.is_null() {
            // SAFETY: the heap is this thread's.
            unsafe { trim_heap(heap) };
        }
        PARKED_LOCK.lock();
        let mut heap = PARKED.load(Relaxed);
        while !heap.is_null() {
            // SAFETY: parked heaps belong to nobody and are only touched under the lock.
            unsafe {
                trim_heap(heap);
                heap = (*heap).next;
            }
        }
        PARKED_LOCK.unlock();
    }

    pub(super) fn mapped() -> usize {
        MAPPED.load(Relaxed)
    }

    /// A heap of its own for a test, a block from it, and the units its pages hold.
    #[cfg(test)]
    pub(super) mod probe {
        use super::{Heap, Layout, alloc_in, new_heap};

        pub(crate) struct TestHeap(*mut Heap);

        impl TestHeap {
            pub(crate) fn new() -> Self {
                Self(new_heap())
            }

            /// A block of `size` bytes, as an address another thread can free.
            pub(crate) fn alloc(&self, size: usize) -> usize {
                let layout = Layout::from_size_align(size, 8).unwrap();
                // SAFETY: only this test uses the heap, from the thread that made it.
                unsafe { alloc_in(self.0, layout, false) }.expose_provenance()
            }

            pub(crate) fn units(&self) -> usize {
                // SAFETY: as above.
                unsafe { (*self.0).units }
            }
        }

        /// Frees a block from any thread.
        pub(crate) fn free(block: usize) {
            // SAFETY: the block is live and freed once.
            unsafe { super::free(std::ptr::with_exposed_provenance_mut(block)) }
        }
    }
}

#[cfg(test)]
#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod tests {
    use super::imp::probe::{TestHeap, free};
    use super::imp::{CLASSES, MAX_SMALL, UNIT, class_for, class_of, class_size, class_units, find_run};

    #[test]
    fn classes_cover_every_size_with_little_padding() {
        assert_eq!(class_of(MAX_SMALL), CLASSES - 1);
        assert_eq!(class_size(CLASSES - 1), MAX_SMALL);
        for class in 1..CLASSES {
            assert!(class_size(class) > class_size(class - 1));
            assert!(class_size(class).is_multiple_of(16), "class {class}");
        }
        for size in 1..=MAX_SMALL {
            let class = class_of(size);
            assert!(class_size(class) >= size, "size {size}");
            assert!(class == 0 || class_size(class - 1) < size, "size {size} is not in the smallest class");
            assert!(size <= 128 || class_size(class) * 4 <= size * 5, "size {size} wastes more than a fifth");
        }
    }

    #[test]
    fn pages_hold_at_least_four_blocks() {
        for class in 0..CLASSES {
            let units = class_units(class);
            assert!((1..=16).contains(&units), "class {class}");
            assert!(units * UNIT / class_size(class) >= 4, "class {class}");
        }
    }

    #[test]
    fn aligned_requests_get_power_of_two_classes() {
        for align in [32, 64, 128, 4096, UNIT] {
            for size in [0, 1, align - 1, align, align + 1, 3 * align] {
                let Some(class) = class_for(size, align) else { continue };
                let block = class_size(class);
                assert!(
                    block >= size && block.is_power_of_two() && block.is_multiple_of(align),
                    "{size} at {align}"
                );
            }
        }
        assert_eq!(class_for(4, 16), Some(1), "a 16-aligned block is never in the 8-byte class");
        assert_eq!(class_for(0, 1), Some(0));
        assert_eq!(class_for(MAX_SMALL + 1, 8), None);
        assert_eq!(class_for(8, 2 * UNIT), None);
    }

    #[test]
    fn runs_are_found_above_the_header() {
        assert_eq!(find_run(1, 1), Some(1));
        assert_eq!(find_run(0b111, 2), Some(3));
        assert_eq!(find_run(0b1011, 1), Some(2));
        assert_eq!(find_run(u64::MAX, 1), None);
        assert_eq!(find_run(1, 63), Some(1));
        assert_eq!(find_run(0b11, 63), None);
    }

    #[test]
    fn blocks_freed_by_another_thread_leave_no_pages_behind_when_sizes_move_on() {
        // A thread that reads ever longer messages and hands each to another that frees it.
        let heap = TestHeap::new();
        let (send, received) = std::sync::mpsc::channel::<usize>();
        let (ack, acked) = std::sync::mpsc::channel();
        let freeing = std::thread::spawn(move || {
            for block in received {
                free(block);
                ack.send(()).unwrap();
            }
        });
        let mut size = 1024;
        let mut most = 0;
        while size <= MAX_SMALL {
            send.send(heap.alloc(size)).unwrap();
            acked.recv().unwrap();
            most = most.max(heap.units());
            size += size / 50;
        }
        drop(send);
        freeing.join().unwrap();
        // Without sweeps every class from 1 KiB up keeps a page: 117 units.
        assert!(most <= 32, "the heap held {most} units of 64 KiB");
    }
}
