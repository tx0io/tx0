//! The reverse call index: from callee to callers, as the union of per-file contributions.

use std::collections::HashMap;

/// What one file adds to the reverse call index: `(callee, caller)` pairs of the
/// functions defined in it, sorted.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FileContribution {
    pairs: Vec<(u32, u32)>,
}

impl FileContribution {
    /// The contribution of callers with their callee ids.
    pub(crate) fn of<'a>(callers: impl Iterator<Item = (u32, &'a [u32])>) -> Self {
        let mut pairs: Vec<(u32, u32)> = callers
            .flat_map(|(caller, callees)| callees.iter().map(move |&callee| (callee, caller)))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        Self { pairs }
    }

    /// The number of pairs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }
}

/// Callers per callee. Replacing a file's contribution removes exactly its pairs and adds
/// the new ones; the index never needs a rebuild.
#[derive(Clone, Debug, Default)]
pub struct ReverseIndex {
    files: HashMap<u32, FileContribution>,
    callers: Vec<Vec<u32>>,
    edges: usize,
}

impl ReverseIndex {
    /// The callers of a callee id, sorted by id.
    pub(crate) fn callers(&self, callee: u32) -> &[u32] {
        self.callers.get(callee as usize).map_or(&[], Vec::as_slice)
    }

    /// The number of `(callee, caller)` pairs.
    #[must_use]
    pub fn edges(&self) -> usize {
        self.edges
    }

    pub(crate) fn set_file(&mut self, file: u32, contribution: FileContribution) {
        // Most edits leave the calls of a file alone; then nothing is relinked.
        if self.files.get(&file).map_or(contribution.is_empty(), |old| *old == contribution) {
            return;
        }
        if let Some(old) = self.files.remove(&file) {
            for &(callee, caller) in &old.pairs {
                self.unlink(callee, caller);
            }
        }
        for &(callee, caller) in &contribution.pairs {
            self.link(callee, caller);
        }
        if !contribution.is_empty() {
            self.files.insert(file, contribution);
        }
    }

    /// Removes the pairs of one caller from a file's contribution, when the caller moved to
    /// another file.
    pub(crate) fn remove_caller(&mut self, file: u32, caller: u32) {
        let Some(contribution) = self.files.get_mut(&file) else { return };
        let mut removed = Vec::new();
        contribution.pairs.retain(|&(callee, c)| {
            let keep = c != caller;
            if !keep {
                removed.push(callee);
            }
            keep
        });
        for callee in removed {
            self.unlink(callee, caller);
        }
    }

    fn link(&mut self, callee: u32, by: u32) {
        let i = callee as usize;
        if self.callers.len() <= i {
            self.callers.resize_with(i + 1, Vec::new);
        }
        let list = &mut self.callers[i];
        if let Err(at) = list.binary_search(&by) {
            list.insert(at, by);
            self.edges += 1;
        }
    }

    fn unlink(&mut self, callee: u32, by: u32) {
        if let Some(list) = self.callers.get_mut(callee as usize)
            && let Ok(at) = list.binary_search(&by)
        {
            list.remove(at);
            self.edges -= 1;
        }
    }
}
