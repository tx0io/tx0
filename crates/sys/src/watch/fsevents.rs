//! `FSEvents` on the root, with file-level events, delivered on a serial dispatch queue.
//!
//! The stream holds a counted reference to the shared queue through its context's retain
//! and release callbacks, so the queue lives as long as any callback may still run, even
//! after the stream is stopped and released.

use std::ffi::{CStr, c_char, c_void};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Change, Raw, Shared};

type CFRef = *const c_void;

const UTF8: u32 = 0x0800_0100;
const SINCE_NOW: u64 = u64::MAX;
/// How long `FSEvents` may gather changes before calling back, in seconds. With `NO_DEFER`
/// the first change after a quiet period is delivered at once.
const LATENCY: f64 = 0.02;
const NO_DEFER: u32 = 0x02;
const WATCH_ROOT: u32 = 0x04;
const FILE_EVENTS: u32 = 0x10;

const MUST_SCAN_SUBDIRS: u32 = 0x01;
const USER_DROPPED: u32 = 0x02;
const KERNEL_DROPPED: u32 = 0x04;
const HISTORY_DONE: u32 = 0x10;
const ROOT_CHANGED: u32 = 0x20;
const MOUNT: u32 = 0x40;
const UNMOUNT: u32 = 0x80;
const ITEM_CREATED: u32 = 0x100;
const ITEM_REMOVED: u32 = 0x200;
const ITEM_RENAMED: u32 = 0x800;
const ITEM_IS_DIR: u32 = 0x2_0000;
const LOST: u32 = MUST_SCAN_SUBDIRS | USER_DROPPED | KERNEL_DROPPED | ROOT_CHANGED | MOUNT | UNMOUNT;

/// `FSEventStreamContext`.
#[repr(C)]
struct Context {
    version: isize,
    info: *mut c_void,
    retain: Option<unsafe extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<unsafe extern "C" fn(*const c_void)>,
    copy_description: *const c_void,
}

type Callback = unsafe extern "C" fn(*const c_void, *mut c_void, usize, *mut c_void, *const u32, *const u64);

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeArrayCallBacks: [usize; 5];
    fn CFStringCreateWithBytes(
        alloc: CFRef,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: u8,
    ) -> CFRef;
    fn CFArrayCreate(alloc: CFRef, values: *const CFRef, count: isize, callbacks: *const c_void) -> CFRef;
    fn CFRelease(object: CFRef);
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn FSEventStreamCreate(
        alloc: CFRef,
        callback: Callback,
        context: *const Context,
        paths: CFRef,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> *mut c_void;
    fn FSEventStreamSetDispatchQueue(stream: *mut c_void, queue: *mut c_void);
    fn FSEventStreamStart(stream: *mut c_void) -> u8;
    fn FSEventStreamFlushSync(stream: *mut c_void);
    fn FSEventStreamStop(stream: *mut c_void);
    fn FSEventStreamInvalidate(stream: *mut c_void);
    fn FSEventStreamRelease(stream: *mut c_void);
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> *mut c_void;
    fn dispatch_release(object: *mut c_void);
}

/// What the callbacks see: the queue, and the root in the form `FSEvents` reports paths.
#[derive(Debug)]
struct Info {
    shared: Arc<Shared>,
    root: PathBuf,
}

#[derive(Debug)]
pub(super) struct Stream {
    stream: *mut c_void,
    queue: *mut c_void,
}

// SAFETY: the stream and queue are only used to stop and release them, which FSEvents and
// libdispatch allow from any thread.
unsafe impl Send for Stream {}

impl Stream {
    pub(super) fn start(root: &Path, shared: Arc<Shared>) -> io::Result<Self> {
        // FSEvents reports resolved paths (`/private/var` for `/var`).
        let root = std::fs::canonicalize(root)?;
        let info = Arc::new(Info { shared, root });
        let bytes = info.root.as_os_str().as_bytes();
        let len = isize::try_from(bytes.len()).map_err(|_| io::Error::other("path too long"))?;
        // SAFETY: `bytes` is valid for `len` bytes during the call; a null allocator is the
        // default one. The result is checked for null below.
        let path = unsafe { CFStringCreateWithBytes(std::ptr::null(), bytes.as_ptr(), len, UTF8, 0) };
        if path.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "the root is not UTF-8"));
        }
        // SAFETY: one valid value is passed, and the callbacks retain it in the array.
        let paths = unsafe {
            CFArrayCreate(std::ptr::null(), &raw const path, 1, (&raw const kCFTypeArrayCallBacks).cast())
        };
        // SAFETY: the array holds its own reference to the string.
        unsafe { CFRelease(path) };
        if paths.is_null() {
            return Err(io::Error::other("cannot create the list of paths"));
        }
        let context = Context {
            version: 0,
            info: Arc::as_ptr(&info).cast_mut().cast(),
            retain: Some(retain),
            release: Some(release),
            copy_description: std::ptr::null(),
        };
        // SAFETY: `context` and `paths` are valid during the call; the stream copies the
        // context and takes its own reference to `info` through `retain`.
        let stream = unsafe {
            FSEventStreamCreate(
                std::ptr::null(),
                callback,
                &raw const context,
                paths,
                SINCE_NOW,
                LATENCY,
                NO_DEFER | WATCH_ROOT | FILE_EVENTS,
            )
        };
        // SAFETY: the stream keeps its own reference to the list.
        unsafe { CFRelease(paths) };
        drop(info);
        if stream.is_null() {
            return Err(io::Error::other("cannot create an event stream"));
        }
        // SAFETY: the label is a NUL-terminated string; null attributes make a serial queue.
        let queue = unsafe { dispatch_queue_create(c"tx0-watch".as_ptr(), std::ptr::null()) };
        let this = Self { stream, queue };
        // SAFETY: both objects are valid; the stream is started only once.
        let started = unsafe {
            FSEventStreamSetDispatchQueue(stream, queue);
            FSEventStreamStart(stream)
        };
        if started == 0 {
            return Err(io::Error::other("cannot start the event stream"));
        }
        Ok(this)
    }
}

impl Stream {
    /// Delivers the changes `FSEvents` holds back for its latency or has not passed on yet,
    /// and returns once the callbacks for them have run.
    pub(super) fn flush(&self) {
        // SAFETY: the stream is started and valid until `drop`; flushing blocks until the
        // callbacks ran on the queue, which never waits for this thread.
        unsafe { FSEventStreamFlushSync(self.stream) };
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: the stream and queue were created by `start` and are released only here.
        // Stopping a stream that never started is allowed.
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            FSEventStreamRelease(self.stream);
            dispatch_release(self.queue);
        }
    }
}

unsafe extern "C" fn retain(info: *const c_void) -> *const c_void {
    // SAFETY: `info` came from `Arc::as_ptr` of an `Info` that is alive, because the caller
    // holds a counted reference while calling.
    unsafe { Arc::increment_strong_count(info.cast::<Info>()) };
    info
}

unsafe extern "C" fn release(info: *const c_void) {
    // SAFETY: every release matches an earlier retain.
    unsafe { Arc::decrement_strong_count(info.cast::<Info>()) };
}

unsafe extern "C" fn callback(
    _stream: *const c_void,
    info: *mut c_void,
    count: usize,
    paths: *mut c_void,
    flags: *const u32,
    _ids: *const u64,
) {
    // SAFETY: the stream holds a reference to `info` while it may call back.
    let info = unsafe { &*info.cast_const().cast::<Info>() };
    let paths = paths.cast_const().cast::<*const c_char>();
    let mut raws = Vec::with_capacity(count);
    for i in 0..count {
        // SAFETY: FSEvents passes `count` NUL-terminated paths and `count` flags.
        let (path, flag) = unsafe { (CStr::from_ptr(*paths.add(i)).to_bytes(), *flags.add(i)) };
        if let Some(raw) = translate(&info.root, path, flag) {
            raws.push(raw);
        }
    }
    info.shared.push(raws);
}

/// The report for one `FSEvents` event. `FSEvents` gathers what happened to a path within the
/// latency into one set of flags, so whether the entry was added or removed is decided by
/// whether it exists now.
fn translate(root: &Path, path: &[u8], flag: u32) -> Option<Raw> {
    if flag & LOST != 0 {
        return Some(Raw::Rescan);
    }
    if flag & HISTORY_DONE != 0 {
        return None;
    }
    let root = root.as_os_str().as_bytes();
    let relative = path.strip_prefix(root)?.strip_prefix(b"/")?;
    let Ok(relative) = std::str::from_utf8(relative) else { return Some(Raw::Rescan) };
    let change = if flag & (ITEM_CREATED | ITEM_REMOVED | ITEM_RENAMED) == 0 {
        Change::Modified
    } else if std::fs::symlink_metadata(Path::new(std::ffi::OsStr::from_bytes(path))).is_ok() {
        Change::Added
    } else {
        Change::Removed
    };
    Some(Raw::Change { path: relative.to_owned(), change, is_dir: Some(flag & ITEM_IS_DIR != 0) })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Change, ITEM_CREATED, ITEM_IS_DIR, KERNEL_DROPPED, Raw, translate};

    #[test]
    fn events_become_relative_reports() {
        let root = Path::new("/nonexistent-root");
        assert!(
            matches!(translate(root, b"/nonexistent-root/a.go", 0x1000), Some(Raw::Change { path, change: Change::Modified, is_dir: Some(false) }) if path == "a.go")
        );
        assert!(matches!(
            translate(root, b"/nonexistent-root/d", ITEM_CREATED | ITEM_IS_DIR),
            Some(Raw::Change { change: Change::Removed, is_dir: Some(true), .. })
        ));
        assert!(matches!(translate(root, b"/x", KERNEL_DROPPED), Some(Raw::Rescan)));
        assert!(translate(root, b"/nonexistent-rootx/a", 0).is_none());
        assert!(translate(root, b"/nonexistent-root", 0).is_none());
    }
}
