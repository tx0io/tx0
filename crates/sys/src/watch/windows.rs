//! `ReadDirectoryChangesW` on the root, with subtrees, read by a thread of its own.
//!
//! The system collects changes only from the first call on, so that call is made before
//! [`Stream::start`] returns: a change made right after the watcher was created is seen. It is
//! made asynchronously, and the thread waits for each result and makes the next call; the
//! system buffers changes between two calls. A result of no bytes means that buffer
//! overflowed. Dropping the stream cancels the pending call and joins the thread.

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::{Change, Raw, Shared};

const FILE_LIST_DIRECTORY: u32 = 0x1;
const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
const NOTIFY_FILTER: u32 = 0x1 /* file name */ | 0x2 /* dir name */ | 0x8 /* size */ | 0x10 /* last write */;
const FILE_ACTION_ADDED: u32 = 1;
const FILE_ACTION_REMOVED: u32 = 2;
const FILE_ACTION_MODIFIED: u32 = 3;
const FILE_ACTION_RENAMED_OLD_NAME: u32 = 4;
const FILE_ACTION_RENAMED_NEW_NAME: u32 = 5;
const ERROR_OPERATION_ABORTED: i32 = 995;
/// The largest buffer that also works on network shares.
const BUFFER_BYTES: usize = 64 * 1024;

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
        overlapped: *mut Overlapped,
        routine: *mut c_void,
    ) -> i32;
    fn GetOverlappedResult(
        file: *mut c_void,
        overlapped: *mut Overlapped,
        transferred: *mut u32,
        wait: i32,
    ) -> i32;
    fn CancelIoEx(file: *mut c_void, overlapped: *mut Overlapped) -> i32;
}

/// The directory handle with the buffer and the state of its pending call. It stays on the
/// heap, where the system writes to it, until the call is done.
struct Request {
    handle: OwnedHandle,
    /// `FILE_NOTIFY_INFORMATION` records must be aligned to four bytes.
    buffer: Vec<u32>,
    overlapped: Overlapped,
}

// SAFETY: the raw pointer in `Overlapped` is always null; the system writes to the request
// only while a call is pending, and the one thread that owns the request waits for that.
unsafe impl Send for Request {}

impl Request {
    /// Starts the next call, which completes when changes arrive.
    fn issue(&mut self) -> io::Result<()> {
        self.overlapped = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            event: std::ptr::null_mut(),
        };
        // SAFETY: the handle is open, and `buffer` (`BUFFER_BYTES` bytes) and `overlapped`
        // stay where they are until the call completes: `Request` is boxed, and its owner
        // waits for the result before it drops or reuses it.
        let ok = unsafe {
            ReadDirectoryChangesW(
                self.handle.as_raw_handle(),
                self.buffer.as_mut_ptr().cast(),
                u32::try_from(BUFFER_BYTES).unwrap_or(u32::MAX),
                1,
                NOTIFY_FILTER,
                std::ptr::null_mut(),
                &raw mut self.overlapped,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    /// Cancels the pending call and waits until the system is done with it.
    fn cancel(&mut self) {
        // SAFETY: the handle is open and `overlapped` belongs to the pending call.
        unsafe { CancelIoEx(self.handle.as_raw_handle(), &raw mut self.overlapped) };
        let _ = self.result();
    }

    /// Waits for the pending call and returns the bytes it wrote.
    fn result(&mut self) -> io::Result<usize> {
        let mut returned = 0u32;
        // SAFETY: as in `issue`; with `wait` set, the call returns once the system is done
        // with the request.
        let ok = unsafe {
            GetOverlappedResult(self.handle.as_raw_handle(), &raw mut self.overlapped, &raw mut returned, 1)
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(usize::try_from(returned).unwrap_or(0).min(BUFFER_BYTES))
    }
}

pub(super) struct Stream {
    stop: Arc<AtomicBool>,
    /// The directory handle, for cancelling; the thread owns it and closes it at its end.
    handle: usize,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stream").finish_non_exhaustive()
    }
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
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            )
        };
        if handle.is_null() || handle as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `handle` is a fresh handle that nothing else owns; `OwnedHandle` closes it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let mut request = Box::new(Request {
            handle,
            buffer: vec![0u32; BUFFER_BYTES / 4],
            overlapped: Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                event: std::ptr::null_mut(),
            },
        });
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        // The thread exists before the first call is made, so that no pending call is ever
        // dropped with a thread that failed to start.
        let (send, receive) = mpsc::channel::<Box<Request>>();
        let thread = thread::Builder::new().name("tx0-watch".into()).spawn(move || {
            if let Ok(mut request) = receive.recv() {
                read_changes(&mut request, &shared, &stopped);
            }
        })?;
        if let Err(error) = request.issue() {
            drop(send);
            let _ = thread.join();
            return Err(error);
        }
        let handle = request.handle.as_raw_handle().expose_provenance();
        if let Err(mpsc::SendError(mut request)) = send.send(request) {
            request.cancel();
            return Err(io::Error::other("the thread that reads changes ended"));
        }
        Ok(Self { stop, handle, thread: Some(thread) })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else { return };
        self.stop.store(true, Ordering::SeqCst);
        // The thread may be between two calls when the first cancel comes; it then sees the
        // flag before making the next, or the next cancel reaches it.
        while !thread.is_finished() {
            // SAFETY: the thread owns the handle and closes it only when it ends, which it has
            // not; cancelling every call on it is harmless.
            unsafe { CancelIoEx(std::ptr::with_exposed_provenance_mut(self.handle), std::ptr::null_mut()) };
            thread::sleep(Duration::from_millis(1));
        }
        let _ = thread.join();
    }
}

fn read_changes(request: &mut Request, shared: &Shared, stop: &AtomicBool) {
    loop {
        let len = match request.result() {
            Ok(len) => len,
            Err(error) => {
                if error.raw_os_error() != Some(ERROR_OPERATION_ABORTED) && !stop.load(Ordering::SeqCst) {
                    shared.push([Raw::Failed(error)]);
                }
                return;
            }
        };
        let bytes: Vec<u8> = request.buffer.iter().flat_map(|word| word.to_ne_bytes()).take(len).collect();
        // The next call starts before these changes are handed on, so that none in between
        // is missed.
        let next = if stop.load(Ordering::SeqCst) { Ok(false) } else { request.issue().map(|()| true) };
        if len == 0 {
            shared.push([Raw::Rescan]);
        } else {
            shared.push(parse(&bytes));
        }
        match next {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                if !stop.load(Ordering::SeqCst) {
                    shared.push([Raw::Failed(error)]);
                }
                return;
            }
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
