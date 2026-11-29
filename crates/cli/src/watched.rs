//! Keeping the index of a tree current through change notifications.
//!
//! Every surface that stays running (`tx0 watch`, `tx0 ui`, `tx0 mcp` and the daemon)
//! watches its tree the same way: the directories that belong to the tree are watched, a
//! batch that adds a directory or changes a `.gitignore` is structural and makes the scope
//! be read again, and other batches refresh only the paths they name.

use std::fs;
use std::io;
use std::path::Path;

use tx0_index::{Changes, Index, Scope};
use tx0_sys::watch::{Event, Watcher};

/// The scope of the tree at `root`, with the options of the index.
pub(crate) fn scope(root: &Path) -> Scope {
    Scope::new(root, crate::check::index_options())
}

/// A watcher of a tree and the scope that says which of its directories are watched.
pub(crate) struct Watched {
    pub(crate) watcher: Watcher,
    pub(crate) scope: Scope,
}

impl Watched {
    /// Watches every directory of the tree at `root`.
    pub(crate) fn start(root: &Path) -> io::Result<Self> {
        let mut watched = Self { watcher: Watcher::new(root)?, scope: scope(root) };
        watch_below(&mut watched.watcher, &mut watched.scope, "")?;
        Ok(watched)
    }

    /// Reads the scope again and watches the directories that belong to the tree now, after
    /// a structural batch.
    pub(crate) fn rewatch(&mut self) -> io::Result<()> {
        self.scope = scope(self.scope.root());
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
