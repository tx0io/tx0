//! Notification about changes in directories.
//!
//! Each watched directory reports changes to its direct entries; callers watch every
//! directory they care about and add new ones as they appear. When the system loses events,
//! [`Event::Rescan`] tells the caller to look at everything again.
//!
//! Linux uses inotify, with one kernel watch per directory. macOS (`FSEvents`) and Windows
//! (`ReadDirectoryChangesW`) watch a whole tree with one stream from the root; events are
//! then filtered to the directories that were asked for, so that every system reports the
//! same changes and churn in ignored directories such as build output costs no refresh. On
//! other systems [`Watcher::new`] returns [`std::io::ErrorKind::Unsupported`], and callers
//! fall back to scanning.

use std::io;
use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "linux")]
#[path = "watch/inotify.rs"]
mod imp;

#[cfg(any(target_os = "macos", windows))]
#[path = "watch/recursive.rs"]
mod imp;

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use std::io;
    use std::path::Path;

    #[derive(Debug)]
    pub(super) struct Watcher;

    impl Watcher {
        pub(super) fn new(_: &Path) -> io::Result<Self> {
            Err(io::Error::new(io::ErrorKind::Unsupported, "this system offers no change notifications"))
        }

        pub(super) fn watch(&mut self, _: &str) -> io::Result<()> {
            unreachable!("no watcher can be created on this system")
        }

        pub(super) fn len(&self) -> usize {
            0
        }

        pub(super) fn wait(&mut self) -> io::Result<Vec<super::Event>> {
            unreachable!("no watcher can be created on this system")
        }

        pub(super) fn wait_for(&mut self, _: std::time::Duration) -> io::Result<Vec<super::Event>> {
            unreachable!("no watcher can be created on this system")
        }

        pub(super) fn pending(&mut self) -> io::Result<Vec<super::Event>> {
            unreachable!("no watcher can be created on this system")
        }

        pub(super) fn descriptor(&self) -> i32 {
            -1
        }
    }
}

/// Something changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An entry was created, written, removed or moved. The path is relative to the root
    /// and separated by `/`.
    Changed { path: String, is_dir: bool },
    /// Events were lost; everything must be looked at again.
    Rescan,
}

/// Watches directories below a root.
#[derive(Debug)]
pub struct Watcher {
    inner: imp::Watcher,
}

impl Watcher {
    /// # Errors
    ///
    /// If the system offers no watching, or the watcher cannot be created.
    pub fn new(root: &Path) -> io::Result<Self> {
        Ok(Self { inner: imp::Watcher::new(root)? })
    }

    /// Starts watching a directory, given relative to the root (`""` for the root itself).
    /// Watching a directory twice is harmless.
    ///
    /// # Errors
    ///
    /// If the directory does not exist, or the system limit of watches is reached.
    pub fn watch(&mut self, dir: &str) -> io::Result<()> {
        if dir.contains('\0') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "path contains a NUL byte"));
        }
        self.inner.watch(dir)
    }

    /// Number of watched directories.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Blocks until something changes and returns what changed. Events that arrived
    /// together are returned together, so a burst of writes is one batch.
    ///
    /// # Errors
    ///
    /// If reading from the system fails.
    pub fn wait(&mut self) -> io::Result<Vec<Event>> {
        self.inner.wait()
    }

    /// What changed since the last call, without waiting; empty when nothing did. A change
    /// made before this call is always among the events, so a caller that changed a file
    /// and then asks sees its own change.
    ///
    /// # Errors
    ///
    /// If reading from the system fails.
    pub fn pending(&mut self) -> io::Result<Vec<Event>> {
        self.inner.pending()
    }

    /// Like [`Watcher::wait`], but returns no events once `timeout` passes without any.
    ///
    /// # Errors
    ///
    /// If reading from the system fails.
    pub fn wait_for(&mut self, timeout: Duration) -> io::Result<Vec<Event>> {
        self.inner.wait_for(timeout)
    }

    /// The descriptor that becomes readable when changes are waiting, for waiting on it
    /// together with others (see [`crate::process::wait_readable`]); -1 on systems whose
    /// watching has no such descriptor.
    #[must_use]
    pub fn descriptor(&self) -> i32 {
        self.inner.descriptor()
    }
}
