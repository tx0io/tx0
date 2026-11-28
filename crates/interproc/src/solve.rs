//! Cold and incremental solving.

use std::collections::HashMap;

use tx0_fingerprint::Fingerprint;
use tx0_ir::FuncKey;
use tx0_summary::Component;

use crate::{Bodies, CallGraph, Domain};

/// One read of a callee output: which component, and its fingerprint at the time, or
/// `None` if the callee was not in the graph.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Dep {
    pub callee: FuncKey,
    pub component: Component,
    pub fp: Option<Fingerprint>,
}

/// The stored result of one function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry<S> {
    pub out: S,
    /// The component fingerprints of `out`, in the order of [`Component::ALL`].
    pub fps: [Fingerprint; 6],
    /// What the function read of callees outside its own cycle, sorted, without
    /// duplicates.
    pub deps: Vec<Dep>,
    /// The content address of `out`: body, targets and the reads above.
    pub key: Fingerprint,
}

/// Outputs per function, with what each one read.
#[derive(Clone, Debug)]
pub struct Store<S> {
    entries: HashMap<FuncKey, Entry<S>>,
}

impl<S> Default for Store<S> {
    fn default() -> Self {
        Self { entries: HashMap::new() }
    }
}

impl<S> Store<S> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The output of a function.
    #[must_use]
    pub fn get(&self, func: &FuncKey) -> Option<&S> {
        self.entries.get(func).map(|e| &e.out)
    }

    /// The stored entry of a function.
    #[must_use]
    pub fn entry(&self, func: &FuncKey) -> Option<&Entry<S>> {
        self.entries.get(func)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every entry, sorted by stable key.
    #[must_use]
    pub fn sorted(&self) -> Vec<(&FuncKey, &Entry<S>)> {
        let mut out: Vec<_> = self.entries.iter().collect();
        out.sort_unstable_by(|a, b| a.0.cmp(b.0));
        out
    }
}

/// What a cold solve did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ColdStats {
    pub funcs: usize,
    pub sccs: usize,
    /// Components with more than one function or a call to itself.
    pub cyclic: usize,
    pub largest: usize,
    /// Calls of [`Domain::analyze`].
    pub analyses: u64,
    /// Cycles set to [`Domain::top`] after [`crate::MAX_ITERATIONS`].
    pub topped: usize,
}

/// What an incremental update did.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Wave {
    /// Functions analysed again, sorted.
    pub recomputed: Vec<FuncKey>,
    /// Functions whose output changed in some component, sorted.
    pub changed: Vec<FuncKey>,
    /// Functions that left the graph, sorted.
    pub removed: Vec<FuncKey>,
    /// Components solved again.
    pub sccs: usize,
    /// Calls of [`Domain::analyze`].
    pub analyses: u64,
}

/// Solves every function of `graph` from scratch into `store`, with `threads` workers.
pub fn solve_cold<D: Domain>(
    _graph: &CallGraph,
    _domain: &D,
    _bodies: &dyn Bodies,
    _store: &mut Store<D::Out>,
    _threads: usize,
) -> ColdStats {
    todo!("lands in the next commit")
}

/// Brings `store` up to date after `changed` functions were added, removed, or got a new
/// body or new targets in `graph` (as [`CallGraph::set_file`] returns them). The store must
/// hold a solve of the graph before those changes.
pub fn update<D: Domain>(
    _graph: &CallGraph,
    _domain: &D,
    _bodies: &dyn Bodies,
    _store: &mut Store<D::Out>,
    _changed: &[FuncKey],
    _threads: usize,
) -> Wave {
    todo!("lands in the next commit")
}
