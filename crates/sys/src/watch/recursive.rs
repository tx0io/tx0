//! Watching with one stream for the whole tree, as macOS and Windows offer it.
//!
//! The system reports every change below the root on a thread of its own (`FSEvents` calls
//! back on a dispatch queue; on Windows a thread blocks in `ReadDirectoryChangesW`). Those
//! reports land in a queue, and [`Watcher::wait`] takes everything that has arrived. Only
//! changes to the direct entries of watched directories are passed on, as inotify does.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::Event;

#[cfg(target_os = "macos")]
#[path = "fsevents.rs"]
mod stream;

#[cfg(windows)]
#[path = "windows.rs"]
mod stream;

/// What happened to an entry, as far as the system says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Added,
    Removed,
    Modified,
}

/// One report from the system's thread.
#[derive(Debug)]
pub(super) enum Raw {
    /// `path` is relative to the root and separated by `/`. `is_dir` is `None` when the
    /// system does not say.
    Change {
        path: String,
        change: Change,
        is_dir: Option<bool>,
    },
    Rescan,
    #[cfg_attr(not(windows), expect(dead_code, reason = "only the Windows thread can fail"))]
    Failed(io::Error),
}

/// Reports waiting to be taken, shared with the system's thread.
#[derive(Debug, Default)]
pub(super) struct Shared {
    queue: Mutex<Vec<Raw>>,
    ready: Condvar,
}

impl Shared {
    pub(super) fn push(&self, raws: impl IntoIterator<Item = Raw>) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let before = queue.len();
        queue.extend(raws);
        if queue.len() > before {
            self.ready.notify_all();
        }
    }

    fn take(&self) -> Vec<Raw> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        while queue.is_empty() {
            queue = self.ready.wait(queue).unwrap_or_else(PoisonError::into_inner);
        }
        std::mem::take(&mut *queue)
    }

    /// What is queued, waiting at most `timeout` for something to arrive.
    fn take_within(&self, timeout: Duration) -> Vec<Raw> {
        let deadline = Instant::now() + timeout;
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        while queue.is_empty() {
            let Some(left) = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else {
                break;
            };
            queue = self.ready.wait_timeout(queue, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        std::mem::take(&mut *queue)
    }
}

#[derive(Debug)]
pub(super) struct Watcher {
    root: PathBuf,
    shared: Arc<Shared>,
    /// Watched directories relative to the root, with a trailing `/` unless it is the root.
    watched: HashSet<String>,
    /// Watches while it lives; on macOS also asked for what it holds back.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code, reason = "only kept for its drop"))]
    stream: stream::Stream,
}

impl Watcher {
    pub(super) fn new(root: &Path) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let stream = stream::Stream::start(root, Arc::clone(&shared))?;
        Ok(Self { root: root.to_owned(), shared, watched: HashSet::new(), stream })
    }

    pub(super) fn watch(&mut self, dir: &str) -> io::Result<()> {
        let dir = dir.trim_end_matches('/');
        let path = if dir.is_empty() { self.root.clone() } else { self.root.join(dir) };
        if !std::fs::metadata(&path)?.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a directory"));
        }
        self.watched.insert(if dir.is_empty() { String::new() } else { format!("{dir}/") });
        Ok(())
    }

    pub(super) fn len(&self) -> usize {
        self.watched.len()
    }

    pub(super) fn wait(&mut self) -> io::Result<Vec<Event>> {
        loop {
            let raws = self.shared.take();
            let events = self.events(raws)?;
            // Changes outside the watched directories are no news; keep waiting.
            if !events.is_empty() {
                return Ok(events);
            }
        }
    }

    pub(super) fn pending(&mut self) -> io::Result<Vec<Event>> {
        // What happened before this call is reported by it, also what the system has not
        // delivered yet.
        #[cfg(target_os = "macos")]
        self.stream.flush();
        let raws = self.shared.take_within(Duration::ZERO);
        self.events(raws)
    }

    pub(super) fn wait_for(&mut self, timeout: Duration) -> io::Result<Vec<Event>> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let raws = self.shared.take_within(left);
            let events = self.events(raws)?;
            if !events.is_empty() || Instant::now() >= deadline {
                return Ok(events);
            }
        }
    }

    #[allow(clippy::unused_self)]
    pub(super) fn descriptor(&self) -> i32 {
        -1
    }

    fn events(&mut self, raws: Vec<Raw>) -> io::Result<Vec<Event>> {
        let mut events = Vec::new();
        for raw in raws {
            match raw {
                Raw::Failed(error) => return Err(error),
                Raw::Rescan => events.push(Event::Rescan),
                Raw::Change { path, change, is_dir } => {
                    if let Some(event) = self.filter(path, change, is_dir) {
                        events.push(event);
                    }
                }
            }
        }
        Ok(events)
    }

    /// The event for a change, if its directory is watched. Changes of a directory's own
    /// times only say that its entries changed, which is reported for each entry, so they
    /// are dropped. A removed directory stops being watched, with everything below it.
    fn filter(&mut self, path: String, change: Change, is_dir: Option<bool>) -> Option<Event> {
        let parent = path.rfind('/').map_or("", |i| &path[..=i]);
        if path.is_empty() || !self.watched.contains(parent) {
            return None;
        }
        let key = format!("{path}/");
        let is_dir = match change {
            Change::Modified => {
                if is_dir == Some(true) || self.watched.contains(&key) {
                    return None;
                }
                false
            }
            Change::Removed => {
                let was_watched = self.watched.contains(&key);
                if was_watched {
                    self.watched.retain(|dir| !dir.starts_with(&key));
                }
                was_watched || is_dir == Some(true)
            }
            Change::Added => is_dir.unwrap_or_else(|| {
                std::fs::symlink_metadata(self.root.join(&path)).is_ok_and(|meta| meta.is_dir())
            }),
        };
        Some(Event::Changed { path, is_dir })
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Event};

    #[test]
    fn only_direct_entries_of_watched_directories_pass() {
        let dir = tx0_testkit::TempDir::new();
        std::fs::create_dir_all(dir.path().join("src/deep")).unwrap();
        let mut watcher = super::Watcher::new(dir.path()).unwrap();
        watcher.watch("").unwrap();
        watcher.watch("src/").unwrap();
        watcher.watch("src/deep").unwrap();
        let changed = |path: &str, is_dir| Some(Event::Changed { path: path.into(), is_dir });

        assert_eq!(watcher.filter("src/a.go".into(), Change::Modified, None), changed("src/a.go", false));
        assert_eq!(watcher.filter("target/x.o".into(), Change::Added, Some(false)), None);
        assert_eq!(watcher.filter("src".into(), Change::Modified, None), None, "a directory's own times");
        assert_eq!(watcher.filter("other".into(), Change::Modified, Some(true)), None);
        assert_eq!(watcher.filter("src/deep".into(), Change::Added, None), changed("src/deep", true));
        assert_eq!(watcher.filter("new".into(), Change::Added, None), changed("new", false), "gone already");

        assert_eq!(watcher.filter("src".into(), Change::Removed, None), changed("src", true));
        assert_eq!(watcher.len(), 1, "everything below a removed directory is dropped");
        assert_eq!(watcher.filter("src/a.go".into(), Change::Removed, Some(false)), None);
        assert_eq!(watcher.filter("x".into(), Change::Removed, Some(true)), changed("x", true));
    }
}
