//! Workspaces: inputs, memo tables and the revision history, with one writer and many readers.

use std::collections::BTreeMap;
use std::fmt;
use std::panic;
use std::sync::Arc;

use crate::engine::{self, Engine};
use crate::run::{Cancel, Run};
use crate::sync::{AtomicBool, AtomicU64, Condvar, Mutex, chaos};
use crate::table::{InputTable, Memo, NodeId, QueryTable, Table};
use crate::{Durability, Input, Priority, Query, Revision};

/// How often each query was computed or reused since the last reset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub computed: BTreeMap<&'static str, u64>,
    pub reused: BTreeMap<&'static str, u64>,
}

impl Stats {
    #[must_use]
    pub fn computed(&self, name: &str) -> u64 {
        self.computed.get(name).copied().unwrap_or(0)
    }

    #[must_use]
    pub fn reused(&self, name: &str) -> u64 {
        self.reused.get(name).copied().unwrap_or(0)
    }
}

/// A request ended early because an edit replaced the revision it ran on. Running it again on
/// a new snapshot gives the result for the new revision.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cancelled by an edit")
    }
}

impl std::error::Error for Cancelled {}

/// Inputs and memoized results for one worktree, with its own revision history.
///
/// A workspace has one writer and many readers. An edit cancels the requests of the current
/// revision, waits until they have unwound and then changes the inputs, so a request always
/// sees one consistent revision.
pub struct Workspace {
    engine: Arc<Engine>,
    shared: Arc<Shared>,
}

impl fmt::Debug for Workspace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workspace").field("revision", &self.revision()).finish_non_exhaustive()
    }
}

/// The part of a workspace that running work refers to.
pub(crate) struct Shared {
    pub(crate) engine: Arc<engine::Shared>,
    tables: Box<[Box<dyn Table>]>,
    gate: Mutex<Gate>,
    gate_changed: Condvar,
    /// For each durability, the last revision in which an input of that durability or a
    /// higher one changed.
    last_changed: [AtomicU64; 3],
    frozen: bool,
}

/// Who is reading and writing the workspace.
struct Gate {
    revision: Revision,
    /// Set when the revision is about to be replaced. Every request on it shares the flag.
    cancelled: Arc<AtomicBool>,
    readers: usize,
    writer: bool,
}

impl Workspace {
    pub(crate) fn new(engine: Arc<Engine>, shared: Arc<engine::Shared>) -> Self {
        let tables = shared.registry.tables();
        Self {
            engine,
            shared: Arc::new(Shared::new(shared, tables, Revision::FIRST, [Revision::FIRST; 3], false)),
        }
    }

    #[must_use]
    pub fn revision(&self) -> Revision {
        self.shared.gate.lock().revision
    }

    /// Starts an edit. Requests on the current revision are cancelled right away; new
    /// snapshots wait until the edit is committed or dropped.
    ///
    /// # Panics
    ///
    /// If the workspace is frozen.
    #[must_use]
    pub fn edit(&self) -> Edit<'_> {
        assert!(!self.shared.frozen, "a frozen workspace cannot be edited");
        let mut gate = self.shared.gate.lock();
        while gate.writer {
            gate = self.shared.gate_changed.wait(gate);
        }
        gate.writer = true;
        gate.cancelled.store(true);
        Edit { workspace: self, changes: Vec::new() }
    }

    /// A reader of the current revision.
    #[must_use]
    pub fn snapshot(&self, priority: Priority) -> Snapshot {
        let mut gate = self.shared.gate.lock();
        while gate.writer {
            gate = self.shared.gate_changed.wait(gate);
        }
        Snapshot {
            _engine: Arc::clone(&self.engine),
            shared: Arc::clone(&self.shared),
            revision: gate.revision,
            cancelled: Arc::clone(&gate.cancelled),
            priority,
        }
    }

    /// A new workspace with a copy of the current inputs and no memoized results. It cannot be
    /// edited, so its requests are never cancelled, and it never blocks this one.
    #[must_use]
    pub fn freeze(&self) -> Arc<Self> {
        let gate = self.shared.gate.lock();
        let tables = self.shared.tables.iter().map(|table| table.freeze()).collect();
        let last_changed = Durability::ALL.map(|d| self.shared.last_changed(d));
        let shared = Shared::new(Arc::clone(&self.shared.engine), tables, gate.revision, last_changed, true);
        drop(gate);
        Arc::new(Self { engine: Arc::clone(&self.engine), shared: Arc::new(shared) })
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        let mut stats = Stats::default();
        for table in &self.shared.tables {
            table.add_stats(&mut stats);
        }
        stats
    }

    pub fn reset_stats(&self) {
        for table in &self.shared.tables {
            table.reset_stats();
        }
    }

    /// The number of slots left `Running`, which is zero whenever no request runs.
    #[cfg(test)]
    pub(crate) fn running(&self) -> usize {
        self.shared.tables.iter().map(|table| table.running()).sum()
    }
}

impl Shared {
    fn new(
        engine: Arc<engine::Shared>,
        tables: Box<[Box<dyn Table>]>,
        revision: Revision,
        last_changed: [Revision; 3],
        frozen: bool,
    ) -> Self {
        Self {
            engine,
            tables,
            gate: Mutex::new(Gate {
                revision,
                cancelled: Arc::new(AtomicBool::new(false)),
                readers: 0,
                writer: false,
            }),
            gate_changed: Condvar::new(),
            last_changed: last_changed.map(|r| AtomicU64::new(r.get())),
            frozen,
        }
    }

    pub(crate) fn table(&self, index: u32) -> &dyn Table {
        &*self.tables[index as usize]
    }

    pub(crate) fn query_table<Q: Query>(&self) -> (u32, &QueryTable<Q>) {
        let index = self.engine.registry.index::<QueryTable<Q>>(Q::NAME);
        (index, self.query_table_at(index))
    }

    pub(crate) fn query_table_at<Q: Query>(&self, index: u32) -> &QueryTable<Q> {
        self.table(index).as_any().downcast_ref().expect("table type matches its index")
    }

    pub(crate) fn input_table<I: Input>(&self) -> (u32, &InputTable<I>) {
        let index = self.engine.registry.index::<InputTable<I>>(I::NAME);
        (index, self.table(index).as_any().downcast_ref().expect("table type matches its index"))
    }

    pub(crate) fn last_changed(&self, durability: Durability) -> Revision {
        Revision(self.last_changed[durability.index()].load())
    }
}

type Change<'a> = Box<dyn FnOnce(&Shared, Revision) -> Option<Durability> + Send + 'a>;

/// Changes to the inputs of a workspace, applied together by [`Edit::commit`]. Dropping an
/// edit without committing discards the changes.
pub struct Edit<'a> {
    workspace: &'a Workspace,
    changes: Vec<Change<'a>>,
}

impl fmt::Debug for Edit<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Edit").field("changes", &self.changes.len()).finish_non_exhaustive()
    }
}

impl Edit<'_> {
    /// Sets an input. Setting a value with the same fingerprint and durability as the current
    /// one is not a change.
    pub fn set<I: Input>(&mut self, key: I::Key, value: I::Value, durability: Durability) {
        self.changes.push(Box::new(move |shared, revision| {
            let (_, table) = shared.input_table::<I>();
            table.write(table.id(&key), Some(value), Some(durability), revision)
        }));
    }

    /// Removes an input. Queries that read it see `None`.
    pub fn remove<I: Input>(&mut self, key: &I::Key) {
        let key = key.clone();
        self.changes.push(Box::new(move |shared, revision| {
            let (_, table) = shared.input_table::<I>();
            table.write(table.id(&key), None, None, revision)
        }));
    }

    /// Waits until no request runs on the current revision, then applies the changes. Starts
    /// a new revision if any input changed, and returns the current revision.
    #[allow(clippy::must_use_candidate, reason = "committing is the point, the revision is extra")]
    pub fn commit(mut self) -> Revision {
        let shared = &self.workspace.shared;
        let mut gate = shared.gate.lock();
        while gate.readers > 0 {
            gate = shared.gate_changed.wait(gate);
        }
        let next = gate.revision.next();
        let mut affected = None;
        for change in self.changes.drain(..) {
            affected = affected.max(change(shared, next));
        }
        if let Some(affected) = affected {
            gate.revision = next;
            for durability in Durability::ALL.into_iter().filter(|d| *d <= affected) {
                shared.last_changed[durability.index()].store(next.get());
            }
        }
        gate.revision
    }
}

impl Drop for Edit<'_> {
    /// Ends the edit: later snapshots read a fresh revision, whether or not anything changed.
    fn drop(&mut self) {
        let shared = &self.workspace.shared;
        let mut gate = shared.gate.lock();
        gate.cancelled = Arc::new(AtomicBool::new(false));
        gate.writer = false;
        drop(gate);
        shared.gate_changed.notify_all();
    }
}

/// A reader of one revision. Requests on a snapshot are cancelled by the next edit.
pub struct Snapshot {
    /// Keeps the workers running while the snapshot exists.
    _engine: Arc<Engine>,
    shared: Arc<Shared>,
    revision: Revision,
    pub(crate) cancelled: Arc<AtomicBool>,
    priority: Priority,
}

impl fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snapshot")
            .field("revision", &self.revision)
            .field("priority", &self.priority)
            .finish_non_exhaustive()
    }
}

impl Snapshot {
    #[must_use]
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Returns the value of a query, computing it on the workers if needed.
    ///
    /// # Errors
    ///
    /// If an edit cancels the revision of the snapshot before the value is known.
    ///
    /// # Panics
    ///
    /// If a query panics, with its message, or if queries depend on each other in a cycle.
    pub fn run<Q: Query>(&self, key: &Q::Key) -> Result<Arc<Q::Value>, Cancelled> {
        Ok(Arc::clone(&self.fetch::<Q>(key)?.value))
    }

    /// Returns the items a query emitted, computing it on the workers if needed.
    ///
    /// # Errors
    ///
    /// If an edit cancels the revision of the snapshot before the items are known.
    ///
    /// # Panics
    ///
    /// As [`Snapshot::run`].
    pub fn emitted<Q: Query>(&self, key: &Q::Key) -> Result<Arc<[Q::Emit]>, Cancelled> {
        Ok(Arc::clone(&self.fetch::<Q>(key)?.emitted))
    }

    fn fetch<Q: Query>(&self, key: &Q::Key) -> Result<Arc<Memo<Q>>, Cancelled> {
        let _reader = self.enter()?;
        let (index, table) = self.shared.query_table::<Q>();
        let node = NodeId { table: index, key: table.id(key) };
        // Most requests find a current result; they need no worker.
        if let Some(memo) = table.current(node.key, self.revision) {
            return Ok(memo);
        }
        let _chaos = self.shared.engine.chaos.map(|seed| chaos::enable(chaos::derive(seed, u64::MAX)));
        let run = Arc::new(Run {
            ws: Arc::clone(&self.shared),
            revision: self.revision,
            cancelled: Arc::clone(&self.cancelled),
            priority: self.priority,
        });
        match run.request(node, |run, node| run.ws.query_table_at::<Q>(node.table).fetch(run, node)) {
            Ok(memo) => Ok(memo),
            Err(payload) if payload.is::<Cancel>() => Err(Cancelled),
            Err(payload) => panic::resume_unwind(payload),
        }
    }

    fn enter(&self) -> Result<Reader<'_>, Cancelled> {
        let mut gate = self.shared.gate.lock();
        if self.cancelled.load() {
            return Err(Cancelled);
        }
        gate.readers += 1;
        Ok(Reader(&self.shared))
    }
}

/// A request in progress on a snapshot. Edits wait until there are none.
struct Reader<'a>(&'a Shared);

impl Drop for Reader<'_> {
    fn drop(&mut self) {
        let mut gate = self.0.gate.lock();
        gate.readers -= 1;
        if gate.readers == 0 {
            drop(gate);
            self.0.gate_changed.notify_all();
        }
    }
}
