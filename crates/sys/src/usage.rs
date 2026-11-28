//! What a child process cost: wall time, processor time and peak memory; and what this
//! process has used so far.
//!
//! The standard library waits for children but drops the resource usage the system reports
//! with them. Benchmarks need it per child, including the processes that child started and
//! waited for, which is what `wait4` on Unix and the job-free process queries on Windows
//! give.

use std::io;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

/// Resources a finished child used.
#[derive(Clone, Copy, Debug)]
pub struct Usage {
    pub status: ExitStatus,
    pub wall: Duration,
    /// Processor time in user mode, or `None` where the system does not report it.
    pub user: Option<Duration>,
    /// Processor time in the kernel.
    pub system: Option<Duration>,
    /// Largest resident set in bytes. On Unix this is the largest of the child and every
    /// descendant it waited for, not their sum.
    pub peak_rss: Option<u64>,
}

impl Usage {
    /// User and kernel time together.
    #[must_use]
    pub fn cpu(&self) -> Option<Duration> {
        Some(self.user? + self.system?)
    }
}

/// Runs `command` to completion and reports what it used.
///
/// # Errors
///
/// If the child cannot be started or waited for.
pub fn run(command: &mut Command) -> io::Result<Usage> {
    let start = Instant::now();
    let child = command.spawn()?;
    imp::wait(child, start)
}

/// The processor time this process has used so far, in user mode and in the kernel, where
/// the system says (Linux).
#[must_use]
pub fn process_time() -> Option<(Duration, Duration)> {
    // Fields 14 and 15 of /proc/self/stat, after the command name in parentheses, are the
    // user and system time in clock ticks, which are hundredths of a second on Linux.
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let mut fields = stat.get(stat.rfind(')')? + 2..)?.split(' ');
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some((Duration::from_millis(user * 10), Duration::from_millis(system * 10)))
}

/// The largest resident set of this process so far, in bytes, where the system says
/// (Linux).
#[must_use]
pub fn peak_memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?.trim().trim_end_matches(" kB");
    Some(kib.parse::<u64>().ok()? * 1024)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod imp {
    use std::ffi::{c_int, c_long};
    use std::io;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, ExitStatus};
    use std::time::{Duration, Instant};

    use super::Usage;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Timeval {
        sec: i64,
        #[cfg(target_os = "linux")]
        usec: c_long,
        #[cfg(target_os = "macos")]
        usec: i32,
    }

    /// `struct rusage`: two times, then fourteen longs of which the first is the peak
    /// resident set (KiB on Linux, bytes on macOS).
    #[repr(C)]
    #[derive(Default)]
    struct Rusage {
        user: Timeval,
        system: Timeval,
        rest: [c_long; 14],
    }

    unsafe extern "C" {
        fn wait4(pid: c_int, status: *mut c_int, options: c_int, usage: *mut Rusage) -> c_int;
    }

    pub(super) fn wait(child: Child, start: Instant) -> io::Result<Usage> {
        let pid = c_int::try_from(child.id()).map_err(|_| io::Error::other("process id out of range"))?;
        let mut status: c_int = 0;
        let mut usage = Rusage::default();
        loop {
            // SAFETY: `status` and `usage` are valid for writes of their types for the whole
            // call, and `pid` is our own child, which nothing else waits for: the `Child` is
            // only dropped afterwards, and dropping it neither waits nor kills.
            let result = unsafe { wait4(pid, &raw mut status, 0, &raw mut usage) };
            if result == pid {
                break;
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
        let wall = start.elapsed();
        drop(child);
        let time = |t: Timeval| {
            Duration::from_secs(u64::try_from(t.sec).unwrap_or(0))
                + Duration::from_micros(u64::try_from(t.usec).unwrap_or(0))
        };
        let peak = u64::try_from(usage.rest[0]).unwrap_or(0);
        let peak = if cfg!(target_os = "linux") { peak * 1024 } else { peak };
        Ok(Usage {
            status: ExitStatus::from_raw(status),
            wall,
            user: Some(time(usage.user)),
            system: Some(time(usage.system)),
            peak_rss: Some(peak),
        })
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::time::{Duration, Instant};

    use super::Usage;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    /// `PROCESS_MEMORY_COUNTERS`.
    #[repr(C)]
    #[derive(Default)]
    struct MemoryCounters {
        size: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut MemoryCounters, size: u32) -> i32;
    }

    pub(super) fn wait(mut child: Child, start: Instant) -> io::Result<Usage> {
        let status = child.wait()?;
        let wall = start.elapsed();
        let handle = child.as_raw_handle();
        let (mut creation, mut exit, mut kernel, mut user) = Default::default();
        // SAFETY: the handle belongs to `child`, which is alive until the end of this
        // function, and the out-pointers are valid for writes of their types.
        let times = unsafe {
            GetProcessTimes(handle, &raw mut creation, &raw mut exit, &raw mut kernel, &raw mut user)
        };
        let mut counters = MemoryCounters {
            size: u32::try_from(size_of::<MemoryCounters>()).unwrap_or(0),
            ..MemoryCounters::default()
        };
        // SAFETY: as above; `size` tells the system how much of `counters` it may write.
        let memory = unsafe { K32GetProcessMemoryInfo(handle, &raw mut counters, counters.size) };
        // File times count 100 ns steps.
        let time = |t: FileTime| Duration::from_nanos(((u64::from(t.high) << 32) | u64::from(t.low)) * 100);
        Ok(Usage {
            status,
            wall,
            user: (times != 0).then(|| time(user)),
            system: (times != 0).then(|| time(kernel)),
            peak_rss: (memory != 0).then_some(counters.peak_working_set as u64),
        })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use std::io;
    use std::process::Child;
    use std::time::Instant;

    use super::Usage;

    pub(super) fn wait(mut child: Child, start: Instant) -> io::Result<Usage> {
        let status = child.wait()?;
        Ok(Usage { status, wall: start.elapsed(), user: None, system: None, peak_rss: None })
    }
}
