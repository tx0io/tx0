//! Removing and renaming files that other processes may hold open.
//!
//! On Unix a removed file loses its name at once and stays readable through open handles,
//! and a rename replaces its target whoever reads it. Windows by default only marks a removed
//! file for deletion: its name stays until the last handle closes, and meanwhile every
//! attempt to open it, or to create or rename a file to that name, is refused.
//! [`remove_file`] asks for the Unix behaviour there, which NTFS offers since Windows 10.
//! Programs that open files without letting others remove them, such as virus scanners and
//! indexers looking at a file just written, still make a removal or a rename fail for a
//! moment; both are then tried again for up to about two seconds.

use std::io;
use std::path::Path;

/// Removes the file at `path`, so that its name is free at once even while other handles
/// hold it open.
///
/// # Errors
///
/// As [`std::fs::remove_file`].
pub fn remove_file(path: &Path) -> io::Result<()> {
    imp::retry(|| imp::remove_file(path))
}

/// Renames `from` to `to`, replacing `to` if it exists.
///
/// # Errors
///
/// As [`std::fs::rename`].
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    imp::retry(|| std::fs::rename(from, to))
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    use std::path::Path;

    pub(super) fn remove_file(path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    pub(super) fn retry(mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        f()
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    const DELETE: u32 = 0x0001_0000;
    const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_DISPOSITION_INFO_EX: i32 = 21;
    const FILE_DISPOSITION_FLAG_DELETE: u32 = 0x1;
    const FILE_DISPOSITION_FLAG_POSIX_SEMANTICS: u32 = 0x2;
    const FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE: u32 = 0x10;
    const ERROR_INVALID_FUNCTION: i32 = 1;
    const ERROR_INVALID_PARAMETER: i32 = 87;
    const ERROR_NOT_SUPPORTED: i32 = 50;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;

    /// Runs `f` until it succeeds, fails for another reason than a handle of another program
    /// that is in the way, or about two seconds have passed.
    pub(super) fn retry(mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        let mut wait = std::time::Duration::from_millis(1);
        loop {
            match f() {
                Err(error)
                    if matches!(
                        error.raw_os_error(),
                        Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
                    ) && wait < std::time::Duration::from_secs(1) =>
                {
                    std::thread::sleep(wait);
                    wait *= 2;
                }
                result => return result,
            }
        }
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetFileInformationByHandle(file: *mut c_void, class: i32, info: *const c_void, size: u32) -> i32;
    }

    pub(super) fn remove_file(path: &Path) -> io::Result<()> {
        let file = OpenOptions::new()
            .access_mode(DELETE)
            .share_mode(FILE_SHARE_ALL)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        let flags: u32 = FILE_DISPOSITION_FLAG_DELETE
            | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS
            | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE;
        // SAFETY: the handle belongs to `file`, which outlives the call, and `flags` is the
        // whole `FILE_DISPOSITION_INFO_EX` structure, valid for reads of its size.
        let done = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FILE_DISPOSITION_INFO_EX,
                (&raw const flags).cast(),
                u32::try_from(size_of::<u32>()).unwrap_or(4),
            )
        };
        if done != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        drop(file);
        match error.raw_os_error() {
            Some(ERROR_INVALID_FUNCTION | ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED) => {
                std::fs::remove_file(path)
            }
            _ => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Read;

    #[test]
    fn an_open_file_loses_its_name_at_once_and_stays_readable() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("open");
        fs::write(&path, b"content").unwrap();
        let mut open = fs::File::open(&path).unwrap();
        super::remove_file(&path).unwrap();
        assert!(!path.exists());
        fs::write(&path, b"new").unwrap();
        let mut read = String::new();
        open.read_to_string(&mut read).unwrap();
        assert_eq!(read, "content");
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(
            super::remove_file(&dir.path().join("missing")).unwrap_err().kind(),
            std::io::ErrorKind::NotFound
        );
    }
}
