//! The state tx0 keeps per tree in the cache (`roots/<key>`: the index, the last run, kept
//! reports and the sessions of agents), and how it is kept from growing without bound.
//!
//! Every process that uses the state of a tree writes its version to the tree's `used` file,
//! whose time then says when the tree was last used, and holds a shared lock on the tree's
//! `lock` file for as long as it runs. Removing a tree takes the lock exclusively, so the
//! state of a tree that a running tx0 uses is never removed. The lock file stays empty and is
//! neither read nor written: on Windows a lock keeps other handles from reading or writing
//! the file, and from setting its times. Trees without a lock file were last used by a
//! version from before the lock; they are removed only when nothing touched them for a day.
//!
//! Once a day a command looks at all trees and removes those not used for
//! [`UNUSED`], those last used by another version and not for [`OTHER_VERSION`], and then the
//! least recently used, other versions first, until the trees take at most a quarter of the
//! cache's budget. A tree used within the last hour stays whatever its size. Files of an
//! interrupted write (`.NAME.PID.N.tx0-new`, see [`crate::atomic`]) are removed when no
//! writer holds them and they have not changed for an hour.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Trees not used for this long are removed.
const UNUSED: Duration = Duration::from_hours(30 * 24);

/// Trees last used by another version and not for this long are removed.
const OTHER_VERSION: Duration = Duration::from_hours(7 * 24);

/// Trees used more recently than this stay, whatever their size.
const RECENT: Duration = Duration::from_hours(1);

/// Trees of versions without the lock stay this long after their last change.
const UNLOCKED: Duration = Duration::from_hours(24);

/// How often a command looks at the trees.
const EVERY: Duration = Duration::from_hours(24);

/// Unfinished writes this old, with no writer holding them, are left over from a crash.
const ORPHANED: Duration = Duration::from_hours(1);

/// The name of the lock file in the directory of a tree.
const LOCK: &str = "lock";

/// The name of the file in the directory of a tree that holds the version that used it last,
/// and whose time says when.
const USED: &str = "used";

/// The file whose time says when the trees were last looked at.
const MARKER: &str = "roots-pruned";

/// The trees this process holds, with their lock files, for as long as it runs.
static HELD: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Holds the state of a tree in `dir` (which exists) for the rest of the process, after
/// noting the version and the time of use. Failing to lock only means the tree is not
/// protected.
pub(crate) fn hold(dir: &Path) {
    let mut held = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if held.iter().any(|(d, _)| d == dir) {
        return;
    }
    // Written whole each time, which also sets the time of the file.
    let _ = fs::write(dir.join(USED), format!("{}\n", version()));
    if let Some(file) = lock_shared(dir) {
        held.push((dir.to_owned(), file));
    }
}

/// The lock file of `dir`, locked shared. A removal holds it exclusively for a moment; this
/// waits for it and opens the file again if the removal took it away meanwhile.
fn lock_shared(dir: &Path) -> Option<File> {
    let path = dir.join(LOCK);
    for _ in 0..200 {
        fs::create_dir_all(dir).ok()?;
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path).ok()?;
        match file.try_lock_shared() {
            Ok(()) if same_file(&file, &path) => return Some(file),
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::Error(_)) => return None,
        }
    }
    None
}

/// Whether `file` is still the file at `path`, and not one a removal took away.
#[cfg(unix)]
fn same_file(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), fs::metadata(path)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(_: &File, path: &Path) -> bool {
    path.is_file()
}

/// The version that used the tree in `dir` last and when, from its `used` file; for a tree
/// from a build that kept them in the lock file, from that, through `lock`, the handle that
/// holds its lock and so may read it on every system.
fn last_use(dir: &Path, lock: &File) -> Option<(String, SystemTime)> {
    let read = |file: &File| -> Option<(String, SystemTime)> {
        let mut text = String::new();
        file.take(64).read_to_string(&mut text).ok()?;
        let time = file.metadata().and_then(|m| m.modified()).ok()?;
        Some((text.trim().to_owned(), time))
    };
    match File::open(dir.join(USED)) {
        Ok(used) => read(&used),
        Err(_) => read(lock),
    }
}

/// What a pass over the trees removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Removed {
    pub(crate) trees: usize,
    pub(crate) temporary: usize,
    pub(crate) bytes: u64,
}

/// The trees in the cache and their size, for `tx0 cache stats`.
pub(crate) fn size(cache: &Path) -> (usize, u64) {
    let Ok(entries) = fs::read_dir(cache.join("roots")) else { return (0, 0) };
    let dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    (dirs.len(), dirs.iter().map(|d| bytes_in(d)).sum())
}

/// The trees' share of a cache of `budget` bytes.
pub(crate) const fn budget_of(cache_budget: u64) -> u64 {
    cache_budget / 4
}

/// Looks at the trees if no command did for a day. A cache without trees is left alone.
pub(crate) fn prune_now_and_then(cache: &Path, cache_budget: u64) {
    let roots = cache.join("roots");
    if !roots.is_dir() {
        return;
    }
    let marker = cache.join(MARKER);
    let recent = fs::metadata(&marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < EVERY);
    if recent {
        return;
    }
    // Noted first, so that commands starting meanwhile do not do the same work.
    if File::create(&marker).is_err() {
        return;
    }
    prune(cache, budget_of(cache_budget), SystemTime::now());
}

/// A tree found in the cache.
struct Tree {
    dir: PathBuf,
    /// The lock taken exclusively: nobody uses the tree. `None` for a tree without a lock
    /// file.
    lock: Option<File>,
    used: SystemTime,
    same_version: bool,
    bytes: u64,
}

/// Removes trees as the module says, so that those kept take at most `budget` bytes, and
/// the files of interrupted writes in every tree and in the cache itself.
pub(crate) fn prune(cache: &Path, budget: u64, now: SystemTime) -> Removed {
    let mut removed = Removed::default();
    remove_orphans(cache, now, &mut removed);
    let Ok(entries) = fs::read_dir(cache.join("roots")) else { return removed };
    let mut trees: Vec<Tree> = Vec::new();
    let mut kept = 0u64;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        remove_orphans(&dir, now, &mut removed);
        remove_orphans(&dir.join("reports"), now, &mut removed);
        let bytes = bytes_in(&dir);
        let lock_path = dir.join(LOCK);
        let tree = if lock_path.is_file() {
            let Ok(file) = OpenOptions::new().read(true).write(true).open(&lock_path) else {
                kept += bytes;
                continue;
            };
            // In use: kept, whatever it holds.
            if file.try_lock().is_err() {
                kept += bytes;
                continue;
            }
            let (version_used, used) = last_use(&dir, &file).unwrap_or_else(|| (String::new(), now));
            Tree { dir, lock: Some(file), used, same_version: version_used == version(), bytes }
        } else {
            Tree { used: last_change(&dir).unwrap_or(now), dir, lock: None, same_version: false, bytes }
        };
        trees.push(tree);
    }
    let age = |tree: &Tree| now.duration_since(tree.used).unwrap_or_default();
    let removable = |tree: &Tree, least: Duration| {
        let least = if tree.lock.is_none() { least.max(UNLOCKED) } else { least };
        age(tree) > least
    };
    // Other versions first, then the least recently used.
    trees.sort_by_key(|tree| (tree.same_version, tree.used));
    let mut total = kept + trees.iter().map(|t| t.bytes).sum::<u64>();
    for tree in trees {
        let limit = if tree.same_version { UNUSED } else { OTHER_VERSION };
        let stale = removable(&tree, limit);
        if stale || (total > budget && removable(&tree, RECENT)) {
            total -= tree.bytes;
            remove_tree(&tree);
            removed.trees += 1;
            removed.bytes += tree.bytes;
        }
    }
    removed
}

/// Removes a tree while its lock is held: everything but the lock file, then the lock file
/// and the directory. The lock file goes while its handle is open, which Windows allows
/// since the standard library opens files to be deleted by others, and its name is free at
/// once (see [`tx0_sys::fs::remove_file`]). A process that opened the lock file before finds
/// it gone once it has the lock, and opens a new one.
fn remove_tree(tree: &Tree) {
    if let Ok(entries) = fs::read_dir(&tree.dir) {
        for entry in entries.flatten() {
            if entry.file_name() == LOCK {
                continue;
            }
            let path = entry.path();
            let _ = if path.is_dir() { fs::remove_dir_all(&path) } else { tx0_sys::fs::remove_file(&path) };
        }
    }
    let _ = tx0_sys::fs::remove_file(&tree.dir.join(LOCK));
    let _ = fs::remove_dir(&tree.dir);
}

/// Removes the files of interrupted writes in `dir`: no writer holds them, and they did not
/// change for [`ORPHANED`]. Writers of versions without the lock are covered by the time.
fn remove_orphans(dir: &Path, now: SystemTime, removed: &mut Removed) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with('.') && name.ends_with(".tx0-new")) {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::metadata(&path) else { continue };
        let old = metadata
            .modified()
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > ORPHANED);
        if !old || !metadata.is_file() {
            continue;
        }
        let free =
            OpenOptions::new().read(true).write(true).open(&path).is_ok_and(|file| file.try_lock().is_ok());
        if free && fs::remove_file(&path).is_ok() {
            removed.temporary += 1;
            removed.bytes += metadata.len();
        }
    }
}

/// The bytes of the files in `dir` and below.
fn bytes_in(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_owned()];
    let mut seen = HashSet::new();
    while let Some(dir) = stack.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata().map_or(0, |m| m.len());
            }
        }
    }
    total
}

/// The time of the latest change in `dir` and the directories in it, for trees without a
/// lock file.
fn last_change(dir: &Path) -> Option<SystemTime> {
    let mut latest = fs::metadata(dir).and_then(|m| m.modified()).ok();
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let mut times = vec![entry.metadata().and_then(|m| m.modified()).ok()];
        if entry.file_type().is_ok_and(|k| k.is_dir())
            && let Ok(inner) = fs::read_dir(entry.path())
        {
            times.extend(inner.flatten().map(|e| e.metadata().and_then(|m| m.modified()).ok()));
        }
        latest = times.into_iter().flatten().chain(latest).max();
    }
    latest
}

/// Locks the new file of an atomic write while it is written, so that a pass over the cache
/// can tell it from one left over by a crash. The writer writes through the handle that
/// holds the lock, which every system allows; nothing else reads the file before the lock
/// is gone.
pub(crate) fn lock_new(file: &File) {
    let _ = file.try_lock();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(cache: &Path, name: &str, bytes: usize) -> PathBuf {
        let dir = cache.join("roots").join(name);
        fs::create_dir_all(dir.join("reports")).unwrap();
        fs::write(dir.join("last"), vec![b'x'; bytes]).unwrap();
        dir
    }

    fn age(path: &Path, ago: Duration) {
        let file = handle_for_times(path);
        file.set_modified(SystemTime::now() - ago).unwrap();
    }

    /// A handle that may set the times of a file or a directory: Windows wants the right to
    /// write attributes, which a plain open does not ask for.
    #[cfg(windows)]
    fn handle_for_times(path: &Path) -> File {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        // needed to open a directory at all, and harmless for a file
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .unwrap()
    }

    #[cfg(not(windows))]
    fn handle_for_times(path: &Path) -> File {
        File::open(path).unwrap()
    }

    fn mark(dir: &Path, version: &str, ago: Duration) {
        fs::write(dir.join(LOCK), "").unwrap();
        fs::write(dir.join(USED), format!("{version}\n")).unwrap();
        age(&dir.join(USED), ago);
    }

    const DAY: Duration = Duration::from_hours(24);

    #[test]
    fn trees_go_by_age_and_version_and_then_by_size() {
        let dir = tx0_testkit::TempDir::new();
        let cache = dir.path();
        let fresh = tree(cache, "fresh", 10);
        mark(&fresh, version(), Duration::from_mins(5));
        let month = tree(cache, "month", 10);
        mark(&month, version(), 31 * DAY);
        let other = tree(cache, "other", 10);
        mark(&other, "0.0.1", 8 * DAY);
        let other_recent = tree(cache, "other-recent", 1000);
        mark(&other_recent, "0.0.1", 2 * DAY);
        let same_old = tree(cache, "same-old", 1000);
        mark(&same_old, version(), 3 * DAY);
        // From before the lock: another version, by the time of its files, and never
        // within a day.
        let unlocked = tree(cache, "unlocked", 10);
        for path in [unlocked.join("last"), unlocked.join("reports"), unlocked.clone()] {
            age(&path, 8 * DAY);
        }
        let unlocked_recent = tree(cache, "unlocked-recent", 10);
        let removed = prune(cache, 1500, SystemTime::now());
        let left: Vec<bool> = [&fresh, &month, &other, &other_recent, &same_old, &unlocked, &unlocked_recent]
            .iter()
            .map(|d| d.exists())
            .collect();
        // The month-old, the old other version, the old unlocked tree; then for the budget
        // the other version comes before the same version.
        assert_eq!(left, [true, false, false, false, true, false, true], "{removed:?}");
        assert_eq!(removed.trees, 4);
    }

    #[test]
    fn a_tree_in_use_and_a_write_in_progress_are_kept() {
        let dir = tx0_testkit::TempDir::new();
        let cache = dir.path();
        let used = tree(cache, "used", 100);
        mark(&used, "0.0.1", 60 * DAY);
        let holder = OpenOptions::new().read(true).write(true).open(used.join(LOCK)).unwrap();
        holder.try_lock_shared().unwrap();
        let orphan = used.join(".last.1.0.tx0-new");
        fs::write(&orphan, "half").unwrap();
        age(&orphan, 2 * Duration::from_hours(1));
        let writing = used.join(".index.2.0.tx0-new");
        fs::write(&writing, "half").unwrap();
        age(&writing, 2 * Duration::from_hours(1));
        let writer = OpenOptions::new().read(true).write(true).open(&writing).unwrap();
        lock_new(&writer);
        let young = used.join(".index.3.0.tx0-new");
        fs::write(&young, "half").unwrap();
        let removed = prune(cache, 0, SystemTime::now());
        assert!(used.join("last").exists(), "a tree a process holds stays");
        assert!(!orphan.exists() && writing.exists() && young.exists(), "{removed:?}");
        assert_eq!(removed.temporary, 1);
        drop(holder);
        let removed = prune(cache, 0, SystemTime::now());
        assert!(!used.exists(), "{removed:?}");
    }

    #[test]
    fn holding_a_tree_notes_the_version_and_keeps_it() {
        let dir = tx0_testkit::TempDir::new();
        let cache = dir.path();
        let held = tree(cache, "held", 10);
        mark(&held, "0.0.1", 60 * DAY);
        hold(&held);
        assert_eq!(fs::read_to_string(held.join(USED)).unwrap(), format!("{}\n", version()));
        assert_eq!(fs::metadata(held.join(LOCK)).unwrap().len(), 0, "the lock file is only locked");
        let removed = prune(cache, 0, SystemTime::now());
        assert_eq!(removed.trees, 0);
        assert!(held.join("last").exists());
    }

    #[test]
    fn a_tree_of_a_build_that_kept_the_version_in_the_lock_file_is_read() {
        let dir = tx0_testkit::TempDir::new();
        let cache = dir.path();
        let old = tree(cache, "old", 10);
        fs::write(old.join(LOCK), "0.0.1\n").unwrap();
        age(&old.join(LOCK), 8 * DAY);
        let removed = prune(cache, u64::MAX, SystemTime::now());
        assert_eq!(removed.trees, 1, "another version, unused for a week");
        assert!(!old.exists());
    }
}
