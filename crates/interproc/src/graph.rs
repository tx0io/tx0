//! The call graph, kept per file.

use std::collections::BTreeMap;

use tx0_fingerprint::{Domain, Fingerprint, StableHasher};
use tx0_ir::FuncKey;

use crate::hash::FxMap;
use crate::reverse::{FileContribution, ReverseIndex};

/// Call sites with more targets than this are [`Targets::Unknown`].
pub const MAX_TARGETS: usize = 8;

/// The functions a call site can go to.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Targets {
    /// Sorted, without duplicates, at most [`MAX_TARGETS`].
    Known(Vec<FuncKey>),
    /// Not known, or more than [`MAX_TARGETS`].
    Unknown,
}

impl Targets {
    /// Known targets in canonical form: sorted, deduplicated, unknown above
    /// [`MAX_TARGETS`].
    #[must_use]
    pub fn known(mut targets: Vec<FuncKey>) -> Self {
        targets.sort_unstable();
        targets.dedup();
        if targets.len() > MAX_TARGETS { Self::Unknown } else { Self::Known(targets) }
    }

    /// The known targets, empty if unknown.
    #[must_use]
    pub fn keys(&self) -> &[FuncKey] {
        match self {
            Self::Known(keys) => keys,
            Self::Unknown => &[],
        }
    }
}

/// The targets of one call site of a body.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct CallTargets {
    /// [`tx0_ir::Call::site`].
    pub site: u32,
    pub targets: Targets,
}

/// A function as the call graph sees it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FuncNode {
    pub key: FuncKey,
    /// [`tx0_ir::Body::fingerprint`] of its body.
    pub body: Fingerprint,
    /// Its call sites, sorted by site.
    pub sites: Vec<CallTargets>,
}

impl FuncNode {
    /// Fingerprint of the call targets: equal when every site goes to the same functions.
    #[must_use]
    pub fn targets_fingerprint(&self) -> Fingerprint {
        static DOMAIN: Domain = Domain::new("tx0 call targets v1");
        let mut h = DOMAIN.hasher();
        h.write(&self.sites.len());
        for site in &self.sites {
            h.write(&site.site);
            match &site.targets {
                Targets::Unknown => h.write(&0u8),
                Targets::Known(keys) => {
                    h.write(&1u8);
                    h.write(&keys.len());
                    for key in keys {
                        write_key(&mut h, key);
                    }
                }
            }
        }
        h.finish()
    }
}

pub(crate) fn write_key(h: &mut StableHasher, key: &FuncKey) {
    h.write(&*key.package);
    h.write(&*key.path);
}

/// One function of the graph, by dense id.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) func: FuncNode,
    pub(crate) file: u32,
    pub(crate) targets_fp: Fingerprint,
    /// Ids of every known target, sorted, without duplicates; may include ids of functions
    /// that are not in the graph.
    pub(crate) callees: Vec<u32>,
}

/// The call graph of a project, as the union of per-file contributions.
///
/// Functions are interned to dense ids inside the process. Ids depend on the order of
/// insertion and never appear in results: everything ordered is ordered by stable key.
#[derive(Clone, Debug, Default)]
pub struct CallGraph {
    keys: Vec<FuncKey>,
    ids: FxMap<FuncKey, u32>,
    nodes: Vec<Option<Node>>,
    files: Vec<Box<str>>,
    file_ids: FxMap<Box<str>, u32>,
    by_file: BTreeMap<u32, Vec<u32>>,
    reverse: ReverseIndex,
    generation: u64,
    live: usize,
}

impl CallGraph {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the functions of `file`. Returns the functions that were added, removed,
    /// or whose body or targets changed, sorted by stable key: the input of
    /// [`crate::update`].
    ///
    /// A function key belongs to one file; setting it in another file moves it.
    ///
    /// # Panics
    ///
    /// With 2^32 or more distinct functions or files.
    pub fn set_file(&mut self, file: &str, funcs: Vec<FuncNode>) -> Vec<FuncKey> {
        let file_id = self.file_id(file);
        let old: Vec<u32> = self.by_file.remove(&file_id).unwrap_or_default();
        let mut changed = Vec::new();
        let mut new_ids = Vec::with_capacity(funcs.len());
        let mut edges_changed = false;
        for mut func in funcs {
            func.sites.sort_by_key(|s| s.site);
            let id = self.intern(&func.key);
            // An unchanged function keeps its targets; comparing is cheaper than hashing.
            let reuse = self.nodes[id as usize]
                .as_ref()
                .filter(|prev| prev.func.sites == func.sites)
                .map(|prev| (prev.targets_fp, prev.callees.clone()));
            let (targets_fp, callees) = if let Some(known) = reuse {
                known
            } else {
                let mut callees: Vec<u32> = Vec::new();
                for site in &func.sites {
                    for key in site.targets.keys() {
                        callees.push(self.intern(key));
                    }
                }
                callees.sort_unstable();
                callees.dedup();
                (func.targets_fingerprint(), callees)
            };
            let slot = &mut self.nodes[id as usize];
            if let Some(prev) = slot {
                if prev.file != file_id {
                    let other = prev.file;
                    if let Some(list) = self.by_file.get_mut(&other) {
                        list.retain(|&x| x != id);
                    }
                    self.reverse.remove_caller(other, id);
                }
                if prev.targets_fp != targets_fp {
                    edges_changed = true;
                    changed.push(id);
                } else if prev.func.body != func.body {
                    changed.push(id);
                }
            } else {
                edges_changed = true;
                changed.push(id);
                self.live += 1;
            }
            self.nodes[id as usize] = Some(Node { func, file: file_id, targets_fp, callees });
            new_ids.push(id);
        }
        new_ids.sort_unstable();
        new_ids.dedup();
        for id in old {
            if new_ids.binary_search(&id).is_err()
                && self.nodes[id as usize].as_ref().is_some_and(|n| n.file == file_id)
            {
                self.nodes[id as usize] = None;
                self.live -= 1;
                edges_changed = true;
                changed.push(id);
            }
        }
        let contribution = FileContribution::of(new_ids.iter().map(|&id| {
            let node = self.nodes[id as usize].as_ref().expect("just inserted");
            (id, node.callees.as_slice())
        }));
        self.reverse.set_file(file_id, contribution);
        if new_ids.is_empty() {
            self.by_file.remove(&file_id);
        } else {
            self.by_file.insert(file_id, new_ids);
        }
        if edges_changed {
            self.generation += 1;
        }
        let mut keys: Vec<FuncKey> = changed.into_iter().map(|id| self.keys[id as usize].clone()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Removes the functions of `file`; returns them sorted.
    pub fn remove_file(&mut self, file: &str) -> Vec<FuncKey> {
        self.set_file(file, Vec::new())
    }

    /// The function with this key, if it is in the graph.
    #[must_use]
    pub fn get(&self, key: &FuncKey) -> Option<&FuncNode> {
        let id = *self.ids.get(key)?;
        self.nodes[id as usize].as_ref().map(|n| &n.func)
    }

    /// The functions that call `key`, sorted by stable key.
    #[must_use]
    pub fn callers(&self, key: &FuncKey) -> Vec<FuncKey> {
        let Some(&id) = self.ids.get(key) else { return Vec::new() };
        let mut out: Vec<FuncKey> =
            self.reverse.callers(id).iter().map(|&c| self.keys[c as usize].clone()).collect();
        out.sort_unstable();
        out
    }

    /// The reverse call index.
    #[must_use]
    pub fn reverse(&self) -> &ReverseIndex {
        &self.reverse
    }

    /// The number of functions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.live
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Every function, in no particular order.
    pub fn funcs(&self) -> impl Iterator<Item = &FuncNode> {
        self.nodes.iter().filter_map(|n| n.as_ref().map(|n| &n.func))
    }

    /// Counts changes of edges; the components of the graph are recomputed only when it
    /// moves.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn id(&self, key: &FuncKey) -> Option<u32> {
        self.ids.get(key).copied()
    }

    pub(crate) fn key(&self, id: u32) -> &FuncKey {
        &self.keys[id as usize]
    }

    pub(crate) fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).and_then(Option::as_ref)
    }

    /// The number of interned ids, live or not.
    pub(crate) fn capacity(&self) -> usize {
        self.keys.len()
    }

    pub(crate) fn reverse_callers(&self, id: u32) -> &[u32] {
        self.reverse.callers(id)
    }

    fn intern(&mut self, key: &FuncKey) -> u32 {
        if let Some(&id) = self.ids.get(key) {
            return id;
        }
        let id = u32::try_from(self.keys.len()).expect("fewer than 2^32 functions");
        self.keys.push(key.clone());
        self.ids.insert(key.clone(), id);
        self.nodes.push(None);
        id
    }

    fn file_id(&mut self, file: &str) -> u32 {
        if let Some(&id) = self.file_ids.get(file) {
            return id;
        }
        let id = u32::try_from(self.files.len()).expect("fewer than 2^32 files");
        self.files.push(file.into());
        self.file_ids.insert(file.into(), id);
        id
    }
}
