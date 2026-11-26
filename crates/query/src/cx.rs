//! What a running query sees: its reads, its emitted items and its step budget.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use crate::db::Db;
use crate::table::{Dep, InputTable, NodeId, Part, downcast};
use crate::{Durability, Input, Query, Value};

/// The context of one executing query. Every read goes through it and is recorded.
pub struct Cx<'a> {
    db: &'a Db,
    frame: &'a Frame,
}

impl fmt::Debug for Cx<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cx").field("steps", &self.frame.steps).finish_non_exhaustive()
    }
}

impl<'a> Cx<'a> {
    pub(crate) fn new(db: &'a Db, frame: &'a Frame) -> Self {
        Self { db, frame }
    }

    /// Returns the value of a query, computing it only if needed.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn get<Q: Query>(&self, key: &Q::Key) -> Arc<Q::Value> {
        let (node, memo) = self.db.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Value), memo.durability);
        Arc::clone(&memo.value)
    }

    /// Returns the values of a query for all `keys`, in the order of `keys`.
    ///
    /// # Panics
    ///
    /// If one of the queries depends on the caller.
    pub fn get_all<Q: Query>(&self, keys: &[Q::Key]) -> Vec<Arc<Q::Value>> {
        let fetched: Vec<_> = keys.iter().map(|key| self.db.fetch::<Q>(key)).collect();
        self.frame.read_group(fetched.iter().map(|(node, memo)| (*node, memo.durability)));
        fetched.into_iter().map(|(_, memo)| Arc::clone(&memo.value)).collect()
    }

    /// Returns the fingerprint of a query's value. A reader that needs only the fingerprint
    /// depends on the same thing as a reader of the value.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn fingerprint<Q: Query>(&self, key: &Q::Key) -> Fingerprint {
        let (node, memo) = self.db.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Value), memo.durability);
        memo.value_fp
    }

    /// Reads an input. Missing inputs read as `None`.
    pub fn input<I: Input>(&self, key: &I::Key) -> Option<Arc<I::Value>> {
        let (index, table) = self.db.table::<InputTable<I>>();
        let table = downcast::<InputTable<I>>(&*table);
        let slot = table.slot(key);
        let (value, durability) = table.read(slot, |entry| (entry.value.clone(), entry.durability));
        self.frame.read(Dep::Input(NodeId { table: index, slot }), durability);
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
        let (node, memo) = self.db.fetch::<Q>(key);
        self.frame.read(Dep::Query(node, Part::Emitted), memo.durability);
        Arc::clone(&memo.emitted)
    }

    /// The step budget of this execution.
    #[must_use]
    pub fn steps(&self) -> &Steps {
        &self.frame.steps
    }
}

/// The budget of one query execution, counted in steps so that it never depends on the
/// speed of the machine.
#[derive(Debug)]
pub struct Steps {
    used: Cell<u64>,
    limit: u64,
}

impl Steps {
    /// Charges `n` steps.
    ///
    /// # Errors
    ///
    /// Once the budget of the query is used up. The query is expected to turn this into a
    /// widened or unknown result.
    pub fn charge(&self, n: u64) -> Result<(), Exhausted> {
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

/// What one execution has read and emitted so far.
pub(crate) struct Frame {
    deps: RefCell<Vec<Dep>>,
    seen: RefCell<HashSet<Dep>>,
    durability: Cell<Durability>,
    emitted: RefCell<Box<dyn Any>>,
    steps: Steps,
}

impl Frame {
    pub(crate) fn new<Q: Query>() -> Self {
        Self {
            deps: RefCell::new(Vec::new()),
            seen: RefCell::new(HashSet::new()),
            durability: Cell::new(Durability::High),
            emitted: RefCell::new(Box::new(Vec::<Q::Emit>::new())),
            steps: Steps { used: Cell::new(0), limit: Q::STEP_LIMIT },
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
