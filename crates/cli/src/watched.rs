//! Keeping the index of a tree current through change notifications.
//!
//! Every surface that stays running (`tx0 watch`, `tx0 ui`, `tx0 mcp` and the daemon)
//! watches its tree the same way: the directories that belong to the tree are watched, a
//! batch that adds a directory or changes a `.gitignore` is structural and makes the scope
//! be read again, and other batches refresh only the paths they name.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use tx0_index::{Changes, Index, Scope};
use tx0_sys::watch::{Event, Watcher};

use crate::check::index_scope;

/// A watcher of a tree and the scope that says which of its directories are watched.
pub(crate) struct Watched {
    pub(crate) watcher: Watcher,
    pub(crate) scope: Scope,
}

impl Watched {
    /// Watches every directory of the tree at `root`.
    pub(crate) fn start(root: &Path) -> io::Result<Self> {
        let mut watched = Self { watcher: Watcher::new(root)?, scope: index_scope(root) };
        watch_below(&mut watched.watcher, &mut watched.scope, "")?;
        Ok(watched)
    }

    /// Reads the scope again and watches the directories that belong to the tree now, after
    /// a structural batch.
    pub(crate) fn rewatch(&mut self) -> io::Result<()> {
        self.scope = index_scope(self.scope.root());
        watch_below(&mut self.watcher, &mut self.scope, "")
    }

    /// Brings `index` up to date with a batch of change notifications.
    pub(crate) fn apply(
        &mut self,
        index: &mut Index,
        probe: &Path,
        events: Vec<Event>,
    ) -> io::Result<Changes> {
        let (paths, structural) = changed_paths(events);
        if structural {
            // New directories, moved trees or changed rules: look at everything again.
            self.rewatch()?;
            let root = self.scope.root().to_owned();
            let changes = index.refresh_with(&root, probe, self.scope.options());
            tx0_sys::heap::release_free_memory();
            return changes;
        }
        index.refresh_paths(&mut self.scope, &paths)
    }
}

/// The paths a batch of change notifications names, and whether the batch is structural: a
/// directory or a `.gitignore` changed, or the system lost track, so that what belongs to
/// the tree and what is watched have to be looked at again.
pub(crate) fn changed_paths(events: Vec<Event>) -> (Vec<String>, bool) {
    let mut structural = false;
    let mut paths = Vec::with_capacity(events.len());
    for event in events {
        match event {
            Event::Rescan => structural = true,
            Event::Changed { path, is_dir } => {
                structural |= is_dir || path.rsplit('/').next() == Some(".gitignore");
                paths.push(path);
            }
        }
    }
    (paths, structural)
}

/// Distinct paths gathered for one check at most; past that the batch is structural, and
/// the whole tree is looked at again rather than a list of every path kept.
pub(crate) const GATHERED_PATHS: usize = 10_000;

/// The changes a watcher saw that the engine has not taken yet, merged into one batch: the
/// paths once each, in the order they first came. Changes that come while a check runs
/// wait here rather than in a queue of batches, so a burst of any length takes the room of
/// its distinct paths, at most [`GATHERED_PATHS`].
#[derive(Debug, Default)]
pub(crate) struct Gathered {
    batch: Mutex<Batch>,
}

/// Changes merged by [`Gathered`].
#[derive(Debug, Default)]
pub(crate) struct Batch {
    pub(crate) paths: Vec<String>,
    seen: HashSet<String>,
    pub(crate) structural: bool,
    /// More than [`GATHERED_PATHS`] came: `paths` is empty and `structural` set, so what
    /// they named, such as a settings file, has to be looked at in another way.
    pub(crate) overflowed: bool,
}

impl Gathered {
    /// Adds what a batch of notifications names; true when nothing waited before, so that
    /// the engine is to be told.
    pub(crate) fn add(&self, paths: Vec<String>, structural: bool) -> bool {
        let mut batch = self.batch.lock().unwrap_or_else(PoisonError::into_inner);
        let was_empty = batch.paths.is_empty() && !batch.structural;
        batch.structural |= structural;
        if !batch.overflowed {
            for path in paths {
                if batch.seen.len() >= GATHERED_PATHS {
                    batch.overflowed = true;
                    batch.structural = true;
                    batch.paths = Vec::new();
                    batch.seen = HashSet::new();
                    break;
                }
                if batch.seen.insert(path.clone()) {
                    batch.paths.push(path);
                }
            }
        }
        was_empty
    }

    /// Takes what was gathered, leaving nothing.
    pub(crate) fn take(&self) -> Batch {
        std::mem::take(&mut *self.batch.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Watches `dir` and every directory below it that belongs to the tree.
fn watch_below(watcher: &mut Watcher, scope: &mut Scope, dir: &str) -> io::Result<()> {
    watcher.watch(dir)?;
    let full = if dir.is_empty() { scope.root().to_owned() } else { scope.root().join(dir) };
    let Ok(entries) = fs::read_dir(full) else { return Ok(()) };
    let mut subdirs: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            e.file_name().to_str().map(|name| format!("{dir}{}{name}", if dir.is_empty() { "" } else { "/" }))
        })
        .collect();
    subdirs.sort_unstable();
    for sub in subdirs {
        if scope.includes(&sub, true) {
            watch_below(watcher, scope, &sub)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{GATHERED_PATHS, Gathered};

    #[test]
    fn gathered_changes_keep_each_path_once_and_overflow_to_a_rescan() {
        let gathered = Gathered::default();
        assert!(gathered.add(vec!["b".into(), "a".into()], false), "the first batch tells the engine");
        assert!(!gathered.add(vec!["a".into(), "c".into(), "b".into()], false), "later ones join it");
        let batch = gathered.take();
        assert_eq!(batch.paths, ["b", "a", "c"]);
        assert!(!batch.structural && !batch.overflowed);
        assert!(gathered.add(Vec::new(), true), "taken: the next batch tells the engine again");
        assert!(gathered.take().structural);
        // A burst of any length holds its distinct paths, up to the limit.
        for round in 0..30 {
            let paths = (0..10_000).map(|i| format!("dir/{}", (round * 10_000 + i) % 25_000)).collect();
            gathered.add(paths, false);
        }
        let batch = gathered.take();
        assert!(batch.overflowed && batch.structural && batch.paths.is_empty());
        assert!(gathered.add((0..GATHERED_PATHS).map(|i| i.to_string()).collect(), false));
        let batch = gathered.take();
        assert_eq!(batch.paths.len(), GATHERED_PATHS);
        assert!(!batch.overflowed);
    }
}
