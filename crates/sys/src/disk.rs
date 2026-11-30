//! The free space of a file system, so that a cache can stay small on a full disk.

use std::path::Path;

/// The bytes the current user may still write on the file system that holds `path`, or
/// `None` where it cannot be had (other systems, a path that does not exist).
#[must_use]
pub fn available(path: &Path) -> Option<u64> {
    imp::available(path)
}

#[cfg(all(
    unix,
    any(target_os = "linux", target_os = "android", target_os = "macos"),
    target_pointer_width = "64"
))]
mod imp {
    use std::ffi::{CString, c_char, c_int};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    unsafe extern "C" {
        fn statvfs(path: *const c_char, buf: *mut u8) -> c_int;
    }

    /// Larger than `struct statvfs` on every system here (112 bytes on Linux, 64 on macOS).
    const SIZE: usize = 256;

    pub(super) fn available(path: &Path) -> Option<u64> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut buf = [0u8; SIZE];
        // SAFETY: `path` is a NUL-terminated string and `buf` is larger than the structure
        // the call fills in; both live across the call.
        let result = unsafe { statvfs(path.as_ptr(), buf.as_mut_ptr()) };
        if result != 0 {
            return None;
        }
        let word = |at: usize| u64::from_ne_bytes(buf[at..at + 8].try_into().unwrap_or([0; 8]));
        // `f_frsize` is the second field, an unsigned long, on every system here.
        let fragment = word(8);
        let blocks = if cfg!(target_os = "macos") {
            // `f_bavail` is the fifth field, after two longs and two 32-bit counts.
            u64::from(u32::from_ne_bytes(buf[24..28].try_into().unwrap_or([0; 4])))
        } else {
            // `f_bavail` is the fifth field, after five 64-bit words.
            word(32)
        };
        blocks.checked_mul(fragment)
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(path: *const u16, available: *mut u64, total: *mut u64, free: *mut u64)
        -> i32;
    }

    pub(super) fn available(path: &Path) -> Option<u64> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut available = 0u64;
        // SAFETY: `wide` is NUL-terminated, `available` is a valid place for the result, and
        // the other results may be null.
        let ok = unsafe {
            GetDiskFreeSpaceExW(wide.as_ptr(), &raw mut available, std::ptr::null_mut(), std::ptr::null_mut())
        };
        (ok != 0).then_some(available)
    }
}

#[cfg(not(any(
    windows,
    all(
        unix,
        any(target_os = "linux", target_os = "android", target_os = "macos"),
        target_pointer_width = "64"
    )
)))]
mod imp {
    pub(super) fn available(_: &std::path::Path) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_free_space_of_the_temporary_directory_is_known() {
        let free = super::available(&std::env::temp_dir());
        if cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            assert!(free.is_some_and(|n| n > 0), "{free:?}");
        }
        assert_eq!(super::available(std::path::Path::new("/no/such/directory/here")), None);
    }
}
