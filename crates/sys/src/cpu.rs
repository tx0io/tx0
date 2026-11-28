//! Processor time used by the current thread, for measuring a piece of code on a machine
//! that is busy with other work, where elapsed time says little.

use std::time::Duration;

/// The processor time the current thread has used so far, or `None` where the operating
/// system offers no such clock.
#[must_use]
pub fn thread_time() -> Option<Duration> {
    imp::thread_time()
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::{c_int, c_long};
    use std::time::Duration;

    const CLOCK_THREAD_CPUTIME_ID: c_int = 3;

    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: c_long,
    }

    unsafe extern "C" {
        fn clock_gettime(clock: c_int, time: *mut Timespec) -> c_int;
    }

    pub(super) fn thread_time() -> Option<Duration> {
        let mut time = Timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `time` is a valid, writable `struct timespec` for the duration of the call;
        // a non-zero result reports an error and leaves nothing to clean up.
        let result = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &raw mut time) };
        if result != 0 {
            return None;
        }
        let secs = u64::try_from(time.tv_sec).ok()?;
        let nanos = u32::try_from(time.tv_nsec).ok()?;
        Some(Duration::new(secs, nanos))
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use std::time::Duration;

    pub(super) fn thread_time() -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thread_time_advances_with_work() {
        let Some(before) = super::thread_time() else { return };
        let mut x = 0u64;
        for i in 0..2_000_000u64 {
            x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(i));
        }
        assert!(super::thread_time().unwrap() > before, "{x}");
    }
}
