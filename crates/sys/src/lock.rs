//! Exclusive locks on files that other processes see, released when the handle is closed or
//! its process ends.
//!
//! A lock only excludes other locks: the file stays readable and writable through every
//! handle. On Unix that is how `flock` works anyway. Windows locks byte ranges and refuses
//! reads and writes of a locked range through other handles, so there the lock covers one
//! byte far past the end of any file this is used for, which no read or write reaches. The
//! handle must have been opened for reading or writing, not only for appending.

use std::fs::File;
use std::io;

/// Takes the lock, or returns `false` if another handle holds it.
///
/// # Errors
///
/// If the system refuses the lock for another reason.
pub fn try_lock(file: &File) -> io::Result<bool> {
    imp::lock(file, false)
}

/// Takes the lock, waiting for as long as another handle holds it.
///
/// # Errors
///
/// If the system refuses the lock.
pub fn lock(file: &File) -> io::Result<()> {
    imp::lock(file, true).map(drop)
}

#[cfg(not(windows))]
mod imp {
    use std::fs::{File, TryLockError};
    use std::io;

    pub(super) fn lock(file: &File, wait: bool) -> io::Result<bool> {
        if wait {
            return file.lock().map(|()| true);
        }
        match file.try_lock() {
            Ok(()) => Ok(true),
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io;
    use std::os::windows::io::AsRawHandle;

    const LOCKFILE_FAIL_IMMEDIATELY: u32 = 0x1;
    const LOCKFILE_EXCLUSIVE_LOCK: u32 = 0x2;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    /// The locked byte is at 2^62, in two halves: past the end of any file, and far from the
    /// largest offset the system accepts.
    const OFFSET_LOW: u32 = 0;
    const OFFSET_HIGH: u32 = 1 << 30;

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: *mut c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LockFileEx(
            file: *mut c_void,
            flags: u32,
            reserved: u32,
            length_low: u32,
            length_high: u32,
            overlapped: *mut Overlapped,
        ) -> i32;
    }

    pub(super) fn lock(file: &File, wait: bool) -> io::Result<bool> {
        let mut overlapped = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: OFFSET_LOW,
            offset_high: OFFSET_HIGH,
            event: std::ptr::null_mut(),
        };
        let flags = LOCKFILE_EXCLUSIVE_LOCK | if wait { 0 } else { LOCKFILE_FAIL_IMMEDIATELY };
        // SAFETY: the handle belongs to `file`, which outlives the call. Files opened by the
        // standard library are synchronous, so the call returns only once it is done with
        // `overlapped`, which lives until then.
        let locked = unsafe { LockFileEx(file.as_raw_handle(), flags, 0, 1, 0, &raw mut overlapped) };
        if locked != 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        if !wait && error.raw_os_error() == Some(ERROR_LOCK_VIOLATION) { Ok(false) } else { Err(error) }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::{Read, Write};

    use super::*;

    #[test]
    fn a_lock_excludes_other_locks_but_not_reads_and_writes() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("locked");
        fs::write(&path, b"content").unwrap();
        let open = || OpenOptions::new().read(true).append(true).open(&path).unwrap();
        let mut first = open();
        assert!(try_lock(&first).unwrap());
        let second = open();
        assert!(!try_lock(&second).unwrap());
        first.write_all(b" more").unwrap();
        let mut other = OpenOptions::new().read(true).append(true).open(&path).unwrap();
        other.write_all(b" and more").unwrap();
        let mut read = String::new();
        fs::File::open(&path).unwrap().read_to_string(&mut read).unwrap();
        assert_eq!(read, "content more and more");
        drop(first);
        assert!(try_lock(&second).unwrap());
    }
}
