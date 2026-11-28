//! inotify: one kernel watch per directory, reporting changes to its direct entries.

use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int};
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use super::Event;

/// Watches directories below a root.
#[derive(Debug)]
pub(super) struct Watcher {
    root: std::path::PathBuf,
    inner: Inotify,
    /// Watch descriptor to the directory it belongs to, relative to the root, with a
    /// trailing `/` unless it is the root.
    dirs: HashMap<i32, String>,
    buffer: Vec<u8>,
}

impl Watcher {
    /// # Errors
    ///
    /// If the system offers no watching, or the watcher cannot be created.
    pub(super) fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: root.to_owned(),
            inner: Inotify::new()?,
            dirs: HashMap::new(),
            buffer: vec![0; 64 * 1024],
        })
    }

    /// Starts watching a directory, given relative to the root (`""` for the root itself).
    /// Watching a directory twice is harmless.
    ///
    /// # Errors
    ///
    /// If the directory does not exist, or the system limit of watches is reached.
    pub(super) fn watch(&mut self, dir: &str) -> io::Result<()> {
        let path = if dir.is_empty() { self.root.clone() } else { self.root.join(dir) };
        let descriptor = self.inner.add(&path)?;
        let prefix = if dir.is_empty() { String::new() } else { format!("{}/", dir.trim_end_matches('/')) };
        self.dirs.insert(descriptor, prefix);
        Ok(())
    }

    /// Number of watched directories.
    #[must_use]
    pub(super) fn len(&self) -> usize {
        self.dirs.len()
    }

    /// Blocks until something changes and returns what changed. Events that arrived
    /// together are returned together, so a burst of writes is one batch.
    ///
    /// # Errors
    ///
    /// If reading from the system fails.
    pub(super) fn wait(&mut self) -> io::Result<Vec<Event>> {
        let len = self.inner.read(&mut self.buffer)?;
        let mut events = Vec::new();
        self.decode(len, &mut events);
        Ok(events)
    }

    pub(super) fn pending(&mut self) -> io::Result<Vec<Event>> {
        let mut events = Vec::new();
        while self.inner.readable_within(Duration::ZERO)? {
            let len = self.inner.read(&mut self.buffer)?;
            self.decode(len, &mut events);
        }
        Ok(events)
    }

    pub(super) fn wait_for(&mut self, timeout: Duration) -> io::Result<Vec<Event>> {
        if !self.inner.readable_within(timeout)? {
            return Ok(Vec::new());
        }
        self.wait()
    }

    pub(super) fn descriptor(&self) -> i32 {
        self.inner.fd
    }

    fn decode(&mut self, len: usize, events: &mut Vec<Event>) {
        for raw in parse(&self.buffer[..len]) {
            if raw.overflow {
                events.push(Event::Rescan);
                continue;
            }
            if raw.removed_watch {
                self.dirs.remove(&raw.descriptor);
                continue;
            }
            let Some(prefix) = self.dirs.get(&raw.descriptor) else { continue };
            let Ok(name) = std::str::from_utf8(raw.name) else {
                // A name we cannot index; whatever it is, the tree must be looked at again.
                events.push(Event::Rescan);
                continue;
            };
            if !name.is_empty() {
                events.push(Event::Changed { path: format!("{prefix}{name}"), is_dir: raw.is_dir });
            }
        }
    }
}

const IN_CLOEXEC: c_int = 0o2_000_000;
const IN_MODIFY: u32 = 0x2;
const IN_ATTRIB: u32 = 0x4;
const IN_CLOSE_WRITE: u32 = 0x8;
const IN_MOVED_FROM: u32 = 0x40;
const IN_MOVED_TO: u32 = 0x80;
const IN_CREATE: u32 = 0x100;
const IN_DELETE: u32 = 0x200;
const IN_Q_OVERFLOW: u32 = 0x4000;
const IN_IGNORED: u32 = 0x8000;
const IN_ONLYDIR: u32 = 0x0100_0000;
const IN_DONT_FOLLOW: u32 = 0x0200_0000;
const IN_EXCL_UNLINK: u32 = 0x0400_0000;
const IN_ISDIR: u32 = 0x4000_0000;

const MASK: u32 = IN_MODIFY
    | IN_ATTRIB
    | IN_CLOSE_WRITE
    | IN_MOVED_FROM
    | IN_MOVED_TO
    | IN_CREATE
    | IN_DELETE
    | IN_ONLYDIR
    | IN_DONT_FOLLOW
    | IN_EXCL_UNLINK;

unsafe extern "C" {
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, pathname: *const c_char, mask: u32) -> c_int;
}

#[derive(Debug)]
struct Inotify {
    file: File,
    fd: c_int,
}

impl Inotify {
    fn new() -> io::Result<Self> {
        // SAFETY: `inotify_init1` takes no pointers; a negative result reports an error.
        let fd = unsafe { inotify_init1(IN_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `fd` is a fresh descriptor that nothing else owns; the `File` closes it.
        let file = unsafe { File::from_raw_fd(fd) };
        Ok(Self { file, fd })
    }

    fn add(&self, path: &Path) -> io::Result<i32> {
        let path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains a NUL byte"))?;
        // SAFETY: `self.fd` stays open as long as `self.file` lives, and `path` is a valid
        // NUL-terminated string for the duration of the call.
        let descriptor = unsafe { inotify_add_watch(self.fd, path.as_ptr(), MASK) };
        if descriptor < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(descriptor)
    }

    /// Whether events wait to be read, or arrive within `timeout`.
    fn readable_within(&self, timeout: Duration) -> io::Result<bool> {
        Ok(crate::unix::wait_readable(&[self.fd], Some(timeout))?[0])
    }

    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.file.read(buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }
}

struct Raw<'a> {
    descriptor: i32,
    name: &'a [u8],
    is_dir: bool,
    overflow: bool,
    removed_watch: bool,
}

/// Splits a buffer of `struct inotify_event` records: descriptor, mask, cookie and name
/// length as native-endian 32-bit fields, then the NUL-padded name.
fn parse(mut bytes: &[u8]) -> Vec<Raw<'_>> {
    let mut out = Vec::new();
    while bytes.len() >= 16 {
        let field = |i: usize| u32::from_ne_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let (descriptor, mask, len) = (field(0).cast_signed(), field(4), field(12) as usize);
        let Some(name) = bytes.get(16..16 + len) else { break };
        let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(len)];
        out.push(Raw {
            descriptor,
            name,
            is_dir: mask & IN_ISDIR != 0,
            overflow: mask & IN_Q_OVERFLOW != 0,
            removed_watch: mask & IN_IGNORED != 0,
        });
        bytes = &bytes[16 + len..];
    }
    out
}
