//! `ReadDirectoryChangesW` on the root, with subtrees, read by a thread of its own.
//!
//! The call is made synchronously: the thread blocks in it until changes arrive, and the
//! system buffers changes between two calls. A call that returns no bytes means that buffer
//! overflowed. Dropping the stream cancels the blocked call and joins the thread.

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::{Change, Raw, Shared};

const FILE_LIST_DIRECTORY: u32 = 0x1;
const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const NOTIFY_FILTER: u32 = 0x1 /* file name */ | 0x2 /* dir name */ | 0x8 /* size */ | 0x10 /* last write */;
const FILE_ACTION_ADDED: u32 = 1;
const FILE_ACTION_REMOVED: u32 = 2;
const FILE_ACTION_MODIFIED: u32 = 3;
const FILE_ACTION_RENAMED_OLD_NAME: u32 = 4;
const FILE_ACTION_RENAMED_NEW_NAME: u32 = 5;
const ERROR_OPERATION_ABORTED: i32 = 995;
/// The largest buffer that also works on network shares.
const BUFFER_BYTES: usize = 64 * 1024;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *mut c_void,
        disposition: u32,
        flags: u32,
        template: *mut c_void,
    ) -> *mut c_void;
    fn ReadDirectoryChangesW(
        directory: *mut c_void,
        buffer: *mut c_void,
        length: u32,
        subtree: i32,
        filter: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
        routine: *mut c_void,
    ) -> i32;
    fn CancelSynchronousIo(thread: *mut c_void) -> i32;
}

#[derive(Debug)]
pub(super) struct Stream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Stream {
    pub(super) fn start(root: &Path, shared: Arc<Shared>) -> io::Result<Self> {
        let name: Vec<u16> = root.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call; the other
        // pointers may be null.
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                std::ptr::null_mut(),
            )
        };
        if handle.is_null() || handle as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `handle` is a fresh handle that nothing else owns; `OwnedHandle` closes it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("tx0-watch".into())
            .spawn(move || read_changes(&handle, &shared, &stopped))?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else { return };
        self.stop.store(true, Ordering::SeqCst);
        // The thread may be between two calls when the first cancel comes; it then sees the
        // flag before blocking again, or the next cancel reaches it.
        while !thread.is_finished() {
            // SAFETY: the handle belongs to a thread that has not been joined, so it is open.
            unsafe { CancelSynchronousIo(thread.as_raw_handle()) };
            thread::sleep(Duration::from_millis(1));
        }
        let _ = thread.join();
    }
}

fn read_changes(handle: &OwnedHandle, shared: &Shared, stop: &AtomicBool) {
    // `FILE_NOTIFY_INFORMATION` records must be aligned to four bytes.
    let mut buffer = vec![0u32; BUFFER_BYTES / 4];
    while !stop.load(Ordering::SeqCst) {
        let mut returned = 0u32;
        // SAFETY: the handle is open for the life of this thread, `buffer` is valid for
        // writes of `BUFFER_BYTES` bytes and `returned` for one `u32`; without an overlapped
        // structure the call is synchronous, so nothing is written after it returns.
        let ok = unsafe {
            ReadDirectoryChangesW(
                handle.as_raw_handle(),
                buffer.as_mut_ptr().cast(),
                u32::try_from(BUFFER_BYTES).unwrap_or(u32::MAX),
                1,
                NOTIFY_FILTER,
                &raw mut returned,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_OPERATION_ABORTED) && !stop.load(Ordering::SeqCst) {
                shared.push([Raw::Failed(error)]);
            }
            return;
        }
        let bytes: Vec<u8> = buffer.iter().flat_map(|word| word.to_ne_bytes()).collect();
        let len = usize::try_from(returned).unwrap_or(0).min(bytes.len());
        if len == 0 {
            shared.push([Raw::Rescan]);
        } else {
            shared.push(parse(&bytes[..len]));
        }
    }
}

/// Splits a buffer of `FILE_NOTIFY_INFORMATION` records: offset of the next record, action
/// and name length in bytes as 32-bit fields, then the UTF-16 name relative to the root.
fn parse(bytes: &[u8]) -> Vec<Raw> {
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        let field = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]));
        let (Some(next), Some(action), Some(len)) = (field(at), field(at + 4), field(at + 8)) else { break };
        let Some(name) = bytes.get(at + 12..at + 12 + len as usize) else { break };
        let units: Vec<u16> = name.as_chunks::<2>().0.iter().map(|c| u16::from_ne_bytes(*c)).collect();
        let change = match action {
            FILE_ACTION_ADDED | FILE_ACTION_RENAMED_NEW_NAME => Some(Change::Added),
            FILE_ACTION_REMOVED | FILE_ACTION_RENAMED_OLD_NAME => Some(Change::Removed),
            FILE_ACTION_MODIFIED => Some(Change::Modified),
            _ => None,
        };
        match (String::from_utf16(&units), change) {
            (Ok(path), Some(change)) => {
                out.push(Raw::Change { path: path.replace('\\', "/"), change, is_dir: None });
            }
            (Err(_), _) => out.push(Raw::Rescan),
            (Ok(_), None) => {}
        }
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Change, Raw, parse};

    fn record(next: u32, action: u32, name: &str) -> Vec<u8> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let mut out = Vec::new();
        out.extend(next.to_ne_bytes());
        out.extend(action.to_ne_bytes());
        out.extend(u32::try_from(units.len() * 2).unwrap().to_ne_bytes());
        out.extend(units.iter().flat_map(|u| u.to_ne_bytes()));
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out
    }

    #[test]
    fn records_are_split_and_separators_turned() {
        let mut bytes = record(0, 3, "src\\a.go");
        let next = u32::try_from(bytes.len()).unwrap();
        bytes[0..4].copy_from_slice(&next.to_ne_bytes());
        bytes.extend(record(0, 4, "old"));
        let raws = parse(&bytes);
        assert!(
            matches!(&raws[0], Raw::Change { path, change: Change::Modified, is_dir: None } if path == "src/a.go")
        );
        assert!(matches!(&raws[1], Raw::Change { path, change: Change::Removed, .. } if path == "old"));
        assert_eq!(raws.len(), 2);
        assert!(matches!(parse(&record(0, 1, "\u{e9}"))[0], Raw::Change { change: Change::Added, .. }));
        assert!(parse(&[1, 2, 3]).is_empty());
    }
}
