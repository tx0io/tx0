//! What a running query sees: its reads, its emitted items and its step budget.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use crate::run::Run;
use crate::table::{Dep, Memo, NodeId, Part};
use crate::{Durability, Input, Query, Value};

/// The context of one executing query. Every read goes through it and is recorded.
///
/// A `Cx` belongs to the thread running the query and cannot be sent to another one.
pub struct Cx<'a> {
    run: &'a Arc<Run>,
    frame: &'a Frame,
}

impl fmt::Debug for Cx<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cx").field("revision", &self.run.revision).finish_non_exhaustive()
    }
}

impl<'a> Cx<'a> {
    pub(crate) fn new(run: &'a Arc<Run>, frame: &'a Frame) -> Self {
        Self { run, frame }
    }

    /// Returns the value of a query, computing it only if needed.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn get<Q: Query>(&self, key: &Q::Key) -> Arc<Q::Value> {
        let (node, memo) = self.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Value), memo.durability);
        Arc::clone(&memo.value)
    }

    /// Returns the values of a query for all `keys`, in the order of `keys`. Idle workers
    /// compute them in parallel.
    ///
    /// # Panics
    ///
    /// If one of the queries depends on the caller.
    pub fn get_all<Q: Query>(&self, keys: &[Q::Key]) -> Vec<Arc<Q::Value>> {
        self.run.check();
        let (index, table) = self.run.ws.query_table::<Q>();
        let nodes: Vec<NodeId> = keys.iter().map(|key| NodeId { table: index, key: table.id(key) }).collect();
        let memos = self
            .run
            .parallel(nodes.clone(), |run, node| run.ws.query_table_at::<Q>(node.table).fetch(run, node));
        self.frame.read_group(nodes.into_iter().zip(memos.iter().map(|memo| memo.durability)));
        memos.into_iter().map(|memo| Arc::clone(&memo.value)).collect()
    }

    /// Returns the fingerprint of a query's value. A reader that needs only the fingerprint
    /// depends on the same thing as a reader of the value.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn fingerprint<Q: Query>(&self, key: &Q::Key) -> Fingerprint {
        let (node, memo) = self.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Value), memo.durability);
        memo.value_fp
    }

    /// Reads an input. Missing inputs read as `None`.
    pub fn input<I: Input>(&self, key: &I::Key) -> Option<Arc<I::Value>> {
        self.run.check();
        let (index, table) = self.run.ws.input_table::<I>();
        let id = table.id(key);
        let (value, durability) = table.read(id);
        self.frame.read(Dep::Input(NodeId { table: index, key: id }), durability);
        value
    }

    /// Emits an item, such as a diagnostic, alongside the value.
    ///
    /// # Panics
    ///
    /// If `E` is not the running query's `Emit` type.
    pub fn emit<E: Value>(&self, item: E) {
        let mut emitted = self.frame.emitted.borrow_mut();
        let Some(items) = emitted.downcast_mut::<Vec<E>>() else {
            panic!("emitted item is not of the query's Emit type");
        };
        items.push(item);
    }

    /// Returns the items a query emitted. A reader of the items is not affected by changes
    /// of the value alone.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn emitted<Q: Query>(&self, key: &Q::Key) -> Arc<[Q::Emit]> {
        let (node, memo) = self.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Emitted), memo.durability);
        Arc::clone(&memo.emitted)
    }

    /// The step budget of this execution.
    #[must_use]
    pub fn steps(&self) -> &Steps {
        &self.frame.steps
    }

    fn fetch<Q: Query>(&self, key: &Q::Key) -> (NodeId, Arc<Memo<Q>>) {
        self.run.check();
        let (index, table) = self.run.ws.query_table::<Q>();
        let node = NodeId { table: index, key: table.id(key) };
        (node, table.fetch(self.run, node))
    }
}

/// The budget of one query execution, counted in steps so that it never depends on the
/// speed of the machine. Charging is also a cancellation point, so a query that charges
/// steps in its loops stops soon after an edit.
pub struct Steps {
    used: Cell<u64>,
    limit: u64,
    run: Arc<Run>,
}

impl fmt::Debug for Steps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Steps")
            .field("used", &self.used.get())
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

impl Steps {
    /// Charges `n` steps.
    ///
    /// # Errors
    ///
    /// Once the budget of the query is used up. The query is expected to turn this into a
    /// widened or unknown result.
    pub fn charge(&self, n: u64) -> Result<(), Exhausted> {
        self.run.check();
        let used = self.used.get().saturating_add(n);
        self.used.set(used);
        if used > self.limit { Err(Exhausted) } else { Ok(()) }
    }

    /// Steps charged so far.
    #[must_use]
    pub fn used(&self) -> u64 {
        self.used.get()
    }
}

/// The step budget of a query is used up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Exhausted;

impl fmt::Display for Exhausted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("step budget exhausted")
    }
}

impl std::error::Error for Exhausted {}

/// What one execution has read and emitted so far. It lives on the thread running the query,
/// so recording a read touches no shared state.
pub(crate) struct Frame {
    deps: RefCell<Vec<Dep>>,
    seen: RefCell<HashSet<Dep>>,
    durability: Cell<Durability>,
    emitted: RefCell<Box<dyn Any>>,
    steps: Steps,
}

impl Frame {
    pub(crate) fn new<Q: Query>(run: &Arc<Run>) -> Self {
        Self {
            deps: RefCell::new(Vec::new()),
            seen: RefCell::new(HashSet::new()),
            durability: Cell::new(Durability::High),
            emitted: RefCell::new(Box::new(Vec::<Q::Emit>::new())),
            steps: Steps { used: Cell::new(0), limit: Q::STEP_LIMIT, run: Arc::clone(run) },
        }
    }

    /// Records a read. Repeated reads are recorded once, at their first position.
    fn read(&self, dep: Dep, durability: Durability) {
        self.lower(durability);
        if self.seen.borrow_mut().insert(dep) {
            self.deps.borrow_mut().push(dep);
        }
    }

    /// Records the reads of one `get_all` call as a group, in the order of its keys.
    fn read_group(&self, nodes: impl ExactSizeIterator<Item = (NodeId, Durability)>) {
        let len = u32::try_from(nodes.len()).expect("fewer than 2^32 keys in one call");
        let mut deps = self.deps.borrow_mut();
        let mut seen = self.seen.borrow_mut();
        deps.push(Dep::Group(len));
        for (node, durability) in nodes {
            self.lower(durability);
            let dep = Dep::Query(node, Part::Value);
            seen.insert(dep);
            deps.push(dep);
        }
    }

    fn lower(&self, durability: Durability) {
        self.durability.set(self.durability.get().min(durability));
    }

    pub(crate) fn finish<E: 'static>(self) -> (Vec<Dep>, Durability, Vec<E>) {
        let emitted = self.emitted.into_inner().downcast::<Vec<E>>().expect("frame created for this query");
        (self.deps.into_inner(), self.durability.get(), *emitted)
    }
}
