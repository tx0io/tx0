//! Giving freed memory back to the operating system.
//!
//! The C library's allocator keeps memory that a program frees, in arenas per thread, to hand
//! it out again quickly. A server that analysed a large tree on many threads and then waits
//! would hold all of it while idle. [`release_free_memory`] returns what is free, so that an
//! idle server is small.

/// Returns free heap memory to the operating system, where the C library offers this (glibc
/// on Linux); elsewhere it does nothing. It takes a few milliseconds after large frees, so
/// servers call it after heavy requests, not after every message.
pub fn release_free_memory() {
    imp::trim();
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod imp {
    use std::ffi::c_int;

    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> c_int;
    }

    pub(super) fn trim() {
        // SAFETY: `malloc_trim` takes no pointers and only releases memory that no allocation
        // uses; it is safe to call at any time from any thread.
        unsafe { malloc_trim(0) };
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod imp {
    pub(super) fn trim() {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn releasing_free_memory_keeps_live_memory() {
        let kept: Vec<Vec<u8>> = (0..64u8).map(|i| vec![i; 1 << 16]).collect();
        drop((0..64).map(|_| vec![0u8; 1 << 20]).collect::<Vec<_>>());
        super::release_free_memory();
        assert!(kept.iter().enumerate().all(|(i, v)| v.iter().all(|&b| usize::from(b) == i)));
    }
}
