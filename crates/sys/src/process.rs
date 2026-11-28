//! Processes and descriptors for a server that answers each request in a process of its
//! own: forking, redirecting standard streams, reaping children, starting a session, and
//! waiting for several descriptors at once.
//!
//! A forked child has a copy of the parent's memory, so a server can keep state in memory
//! and let each request work on it in isolation: whatever the request allocates goes away
//! with the child, and a request that fails cannot harm the server. Forking is only sound
//! while the process has a single thread, which [`fork`] checks. On systems other than
//! Linux every function returns [`std::io::ErrorKind::Unsupported`].

use std::io;
use std::time::Duration;

/// Which side of a fork this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forked {
    /// The parent, with the process id of the child.
    Parent(i32),
    Child,
}

/// Forks the process.
///
/// # Errors
///
/// If the process has more than one thread (a child would inherit locks held by threads
/// that do not exist in it), or the system refuses.
pub fn fork() -> io::Result<Forked> {
    imp::fork()
}

/// Makes descriptor `to` refer to what `from` refers to, such as a file in place of
/// standard error.
///
/// # Errors
///
/// If a descriptor is not open.
pub fn redirect(from: i32, to: i32) -> io::Result<()> {
    imp::redirect(from, to)
}

/// Ends the process at once with `code`, without running destructors or exit handlers,
/// as a forked child must.
pub fn exit_now(code: i32) -> ! {
    imp::exit_now(code)
}

/// Collects the exit status of children that have ended, without waiting. Returns how many
/// were collected.
#[must_use]
pub fn reap() -> usize {
    imp::reap()
}

/// Collects the exit status of children that have ended, without waiting. Returns their
/// process ids.
#[must_use]
pub fn reap_each() -> Vec<i32> {
    imp::reap_each()
}

/// Starts a new session, so the process outlives the terminal and process group it was
/// started from.
///
/// # Errors
///
/// If the process already leads a process group.
pub fn new_session() -> io::Result<()> {
    imp::new_session()
}

/// Gives memory that was freed back to the system, so a long-running process is as small
/// as what it holds (see [`crate::alloc::trim`]).
pub fn trim_memory() {
    imp::trim_memory();
}

/// Waits until one of `fds` can be read from, or until `timeout` passes (`None` waits
/// without end). Returns for each descriptor whether it can be read from; all `false`
/// after a timeout.
///
/// # Errors
///
/// If the system refuses; an interrupted wait returns all `false`.
pub fn wait_readable(fds: &[i32], timeout: Option<Duration>) -> io::Result<Vec<bool>> {
    imp::wait_readable(fds, timeout)
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::c_int;
    use std::io;
    use std::time::Duration;

    use super::Forked;

    const WNOHANG: c_int = 1;

    unsafe extern "C" {
        #[link_name = "fork"]
        fn sys_fork() -> c_int;
        fn dup2(old: c_int, new: c_int) -> c_int;
        fn setsid() -> c_int;
        fn _exit(code: c_int) -> !;
        fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    }

    pub(super) fn trim_memory() {
        crate::alloc::trim();
    }

    fn threads() -> io::Result<usize> {
        let status = std::fs::read_to_string("/proc/self/status")?;
        status
            .lines()
            .find_map(|l| l.strip_prefix("Threads:"))
            .and_then(|n| n.trim().parse().ok())
            .ok_or_else(|| io::Error::other("cannot count the threads of the process"))
    }

    pub(super) fn fork() -> io::Result<Forked> {
        if threads()? != 1 {
            return Err(io::Error::other("cannot fork a process with more than one thread"));
        }
        // SAFETY: the process has one thread, checked above, so the child's copy of memory
        // holds no lock that another thread would have released. `fork` takes no pointers.
        match unsafe { sys_fork() } {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(Forked::Child),
            pid => Ok(Forked::Parent(pid)),
        }
    }

    pub(super) fn redirect(from: i32, to: i32) -> io::Result<()> {
        // SAFETY: `dup2` takes two integers and touches no memory of the process; an invalid
        // descriptor is reported as an error.
        if unsafe { dup2(from, to) } == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    pub(super) fn exit_now(code: i32) -> ! {
        // SAFETY: `_exit` ends the process; nothing runs after it.
        unsafe { _exit(code) }
    }

    pub(super) fn reap() -> usize {
        reap_each().len()
    }

    pub(super) fn reap_each() -> Vec<i32> {
        let mut out = Vec::new();
        loop {
            let mut status: c_int = 0;
            // SAFETY: `status` is a valid, writable integer for the duration of the call.
            let pid = unsafe { waitpid(-1, &raw mut status, WNOHANG) };
            if pid <= 0 {
                return out;
            }
            out.push(pid);
        }
    }

    pub(super) fn new_session() -> io::Result<()> {
        // SAFETY: `setsid` takes no arguments and touches no memory of the process.
        if unsafe { setsid() } == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    pub(super) fn wait_readable(fds: &[i32], timeout: Option<Duration>) -> io::Result<Vec<bool>> {
        crate::unix::wait_readable(fds, timeout)
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use std::io;
    use std::time::Duration;

    use super::Forked;

    fn unsupported<T>() -> io::Result<T> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "not supported on this system"))
    }

    pub(super) fn fork() -> io::Result<Forked> {
        unsupported()
    }

    pub(super) fn redirect(_: i32, _: i32) -> io::Result<()> {
        unsupported()
    }

    pub(super) fn exit_now(code: i32) -> ! {
        std::process::exit(code)
    }

    pub(super) fn reap() -> usize {
        0
    }

    pub(super) fn reap_each() -> Vec<i32> {
        Vec::new()
    }

    pub(super) fn new_session() -> io::Result<()> {
        unsupported()
    }

    pub(super) fn trim_memory() {}

    pub(super) fn wait_readable(_: &[i32], _: Option<Duration>) -> io::Result<Vec<bool>> {
        unsupported()
    }
}
