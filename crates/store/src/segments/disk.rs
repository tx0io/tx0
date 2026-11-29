//! File operations of the segment store.
//!
//! Every operation that changes a file or a directory entry goes through this module. In unit
//! tests, a countdown can stop the store at any of these steps as if its process had been
//! killed there: the step and every later one fail, and a stopped write leaves the first half
//! of its bytes behind.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Names the file an operation failed on in its error, keeping the kind of the error.
pub(crate) trait At<T> {
    fn at(self, path: &Path) -> io::Result<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &Path) -> io::Result<T> {
        self.map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))
    }
}

/// Runs an open of one file of the store. Between marking a file for removal and closing the
/// handle that does so, which with POSIX semantics follows at once, Windows refuses every
/// other open of it with access denied; such an open is tried again for a moment, until the
/// file is gone or can be opened.
pub(crate) fn retry_pending<T>(mut open: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut wait = std::time::Duration::from_millis(5);
    for _ in 0..4 {
        match open() {
            Err(error) if cfg!(windows) && error.kind() == ErrorKind::PermissionDenied => {
                std::thread::sleep(wait);
                wait *= 2;
            }
            result => return result,
        }
    }
    open()
}

/// Whether an open of one file of the store, through [`retry_pending`], failed because the
/// file is gone. On Windows a file still refused after the retries counts as gone too: it is
/// being removed by a handle that has not yet let go of it. A store directory that cannot be
/// read is never taken for empty; its listing fails.
pub(crate) fn gone(error: &io::Error) -> bool {
    error.kind() == ErrorKind::NotFound || cfg!(windows) && error.kind() == ErrorKind::PermissionDenied
}

/// Opens a file for appending. This changes nothing, so it is not a step. The handle may
/// read as well, which Windows requires of a handle that locks.
pub(crate) fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).append(true).open(path).at(path)
}

pub(crate) fn write(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    if killed() {
        let _ = file.write_all(&bytes[..bytes.len() / 2]);
        return Err(kill_error());
    }
    file.write_all(bytes)
}

pub(crate) fn sync(file: &File) -> io::Result<()> {
    if killed() {
        return Err(kill_error());
    }
    file.sync_data()
}

/// Removes a file, freeing its name at once even where other handles hold it open. A file
/// that is already gone counts as removed.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    if killed() {
        return Err(kill_error());
    }
    match tx0_sys::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error).at(path),
        _ => Ok(()),
    }
}

/// Creates an empty file if none exists. Returns whether this call created it.
pub(crate) fn claim(path: &Path) -> io::Result<bool> {
    if killed() {
        return Err(kill_error());
    }
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error).at(path),
    }
}

/// Creates `path` holding `bytes` unless a file of that name exists, and returns it opened
/// for appending. Nothing is synced: a file that a crash leaves incomplete is recognized as
/// such by its content.
pub(crate) fn create_new(path: &Path, bytes: &[u8]) -> io::Result<Option<File>> {
    if killed() {
        return Err(kill_error());
    }
    let mut file = match OpenOptions::new().read(true).append(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(None),
        Err(error) => return Err(error).at(path),
    };
    write(&mut file, bytes).at(path)?;
    Ok(Some(file))
}

/// Creates a temporary file next to `path` for [`commit`].
pub(crate) fn temporary(path: &Path) -> io::Result<(PathBuf, File)> {
    let temp = temp_path(path);
    Ok((temp.clone(), create_truncated(&temp)?))
}

/// Makes a temporary file durable and renames it to `path`, durably.
pub(crate) fn commit(temp: &Path, file: &File, path: &Path) -> io::Result<()> {
    sync(file)?;
    if killed() {
        return Err(kill_error());
    }
    tx0_sys::fs::rename(temp, path).at(path)?;
    sync_parent(path)
}

/// Replaces `path` with `bytes` through a temporary file and a rename, so that readers see
/// the old content or the new, never a mix. With `durable`, the content and the rename are
/// on disk when this returns. A temporary file left behind by a failure is removed when the
/// store is next opened for writing.
pub(crate) fn replace(path: &Path, bytes: &[u8], durable: bool) -> io::Result<()> {
    let temp = temp_path(path);
    let mut file = create_truncated(&temp)?;
    write(&mut file, bytes).at(&temp)?;
    if durable {
        sync(&file).at(&temp)?;
    }
    if killed() {
        return Err(kill_error());
    }
    tx0_sys::fs::rename(&temp, path).at(path)?;
    if durable { sync_parent(path) } else { Ok(()) }
}

/// A temporary name next to `path`, unique to this process: several processes write to a
/// store at once.
pub(crate) fn temp_path(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut name = OsString::from(path.as_os_str());
    name.push(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    PathBuf::from(name)
}

fn create_truncated(path: &Path) -> io::Result<File> {
    if killed() {
        return Err(kill_error());
    }
    OpenOptions::new().write(true).create(true).truncate(true).open(path).at(path)
}

/// Makes a change to the entries of `path`'s directory durable. Only Unix offers this; other
/// systems order such changes themselves or not at all.
fn sync_parent(path: &Path) -> io::Result<()> {
    if killed() {
        return Err(kill_error());
    }
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Reads at `offset` without moving a cursor that other threads share.
pub(crate) fn read_at(file: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::read_at(file, buf, offset);
    // Windows moves the cursor as well, which is harmless: no handle used here relies on it.
    #[cfg(windows)]
    return std::os::windows::fs::FileExt::seek_read(file, buf, offset);
}

pub(crate) fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
    while !buf.is_empty() {
        match read_at(file, buf, offset) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                buf = &mut buf[n..];
                offset += n as u64;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn kill_error() -> io::Error {
    io::Error::other("the store was stopped by a simulated kill")
}

#[cfg(not(test))]
const fn killed() -> bool {
    false
}

#[cfg(test)]
fn killed() -> bool {
    kill::step()
}

#[cfg(test)]
pub(crate) mod kill {
    use std::cell::Cell;

    thread_local! {
        static LEFT: Cell<Option<u64>> = const { Cell::new(None) };
        static TAKEN: Cell<u64> = const { Cell::new(0) };
    }

    /// Lets `steps` more steps succeed on this thread and fails all after them. `None` lifts
    /// the limit. Either way the count of steps taken starts again from zero.
    pub(crate) fn after(steps: Option<u64>) {
        LEFT.set(steps);
        TAKEN.set(0);
    }

    pub(crate) fn steps_taken() -> u64 {
        TAKEN.get()
    }

    pub(super) fn step() -> bool {
        TAKEN.set(TAKEN.get() + 1);
        match LEFT.get() {
            Some(0) => true,
            Some(left) => {
                LEFT.set(Some(left - 1));
                false
            }
            None => false,
        }
    }
}
