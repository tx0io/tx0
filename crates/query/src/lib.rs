//! Incremental computation with early cutoff.
//!
//! A [`Db`] holds inputs, which are set from outside, and the memoized results of
//! queries, which are pure functions of inputs and other queries. While a query runs, every
//! input and query it reads is recorded. After inputs change, a stored result is reused if
//! none of the values it read changed since it was last verified. Otherwise it is computed
//! again, and if the new value has the same fingerprint as the old one, queries that read it
//! are not affected (early cutoff).
//!
//! The model is the red-green algorithm used by rustc and salsa:
//!
//! - Every change of an input starts a new [`Revision`].
//! - Every result records `verified_at`, the last revision in which it was known to be
//!   current, and `changed_at`, the revision in which its value last changed.
//! - A result is current if each dependency, brought up to date first, has
//!   `changed_at <= verified_at`. Dependencies are checked in the order they were read, so a
//!   query never evaluates a dependency that its new execution would not read.
//!
//! This engine runs on one thread. Results do not depend on the order in which queries are
//! requested. A panic inside a query leaves the database unusable.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::rc::Rc;

use tx0_fingerprint::{Fingerprint, StableHash};

const VALUE_DOMAIN: &str = "tx0 query value v1";

/// A point in the history of inputs. Starts at 1 and grows by one with each change.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Revision(u64);

impl Revision {
    const NEVER: Self = Self(0);
    const FIRST: Self = Self(1);

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A value set from outside the database, such as the content of a file.
pub trait Input: 'static {
    const NAME: &'static str;
    type Key: Clone + Eq + Hash + Debug + 'static;
    type Value: Clone + StableHash + 'static;
}

/// A pure function of inputs and other queries.
pub trait Query: 'static {
    const NAME: &'static str;
    type Key: Clone + Eq + Hash + Debug + 'static;
    type Value: Clone + StableHash + 'static;

    /// Computes the value. It must read inputs and queries only through `db`.
    fn compute(db: &Db, key: &Self::Key) -> Self::Value;
}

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

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct NodeId {
    table: u32,
    slot: u32,
}

struct Frame {
    node: NodeId,
    deps: Vec<NodeId>,
}

/// The database. See the crate documentation.
pub struct Db {
    revision: Cell<Revision>,
    tables: RefCell<Vec<Rc<dyn Table>>>,
    table_ids: RefCell<HashMap<TypeId, u32>>,
    stack: RefCell<Vec<Frame>>,
    stats: RefCell<Stats>,
}

impl Default for Db {
    fn default() -> Self {
        Self::new()
    }
}

impl Debug for Db {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Db")
            .field("revision", &self.revision.get())
            .field("tables", &self.tables.borrow().len())
            .finish_non_exhaustive()
    }
}

impl Db {
    #[must_use]
    pub fn new() -> Self {
        Self {
            revision: Cell::new(Revision::FIRST),
            tables: RefCell::new(Vec::new()),
            table_ids: RefCell::new(HashMap::new()),
            stack: RefCell::new(Vec::new()),
            stats: RefCell::new(Stats::default()),
        }
    }

    #[must_use]
    pub fn revision(&self) -> Revision {
        self.revision.get()
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.stats.borrow().clone()
    }

    pub fn reset_stats(&mut self) {
        *self.stats.borrow_mut() = Stats::default();
    }

    /// Sets an input. Setting a value with the same fingerprint as the current one is not a
    /// change and does not start a new revision.
    pub fn set<I: Input>(&mut self, key: I::Key, value: I::Value) {
        self.write_input::<I>(key, Some(value));
    }

    /// Removes an input. Queries that read it see `None`.
    pub fn remove<I: Input>(&mut self, key: I::Key) {
        self.write_input::<I>(key, None);
    }

    /// Reads an input and records the dependency.
    pub fn input<I: Input>(&self, key: &I::Key) -> Option<I::Value> {
        let (index, table) = self.table::<InputTable<I>>();
        let table = downcast::<InputTable<I>>(&*table);
        let slot = table.slot(key);
        self.record(NodeId { table: index, slot });
        table.slots.borrow().items[slot as usize].1.value.clone()
    }

    /// Returns the value of a query, computing it only if needed, and records the dependency.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn get<Q: Query>(&self, key: &Q::Key) -> Q::Value {
        let (index, table) = self.table::<QueryTable<Q>>();
        let table = downcast::<QueryTable<Q>>(&*table);
        let node = NodeId { table: index, slot: table.slot(key) };
        table.refresh(self, node);
        self.record(node);
        table.slots.borrow().items[node.slot as usize].1.value.clone().expect("refreshed query has a value")
    }

    fn write_input<I: Input>(&mut self, key: I::Key, value: Option<I::Value>) {
        let fingerprint = value.as_ref().map(|v| Fingerprint::of(VALUE_DOMAIN, v));
        let (_, table) = self.table::<InputTable<I>>();
        let table = downcast::<InputTable<I>>(&*table);
        let slot = table.slot_owned(key);
        let mut slots = table.slots.borrow_mut();
        let entry = &mut slots.items[slot as usize].1;
        if entry.fingerprint == fingerprint {
            return;
        }
        let next = Revision(self.revision.get().0 + 1);
        self.revision.set(next);
        entry.value = value;
        entry.fingerprint = fingerprint;
        entry.changed_at = next;
    }

    fn table<T: Table + Default + 'static>(&self) -> (u32, Rc<dyn Table>) {
        let type_id = TypeId::of::<T>();
        if let Some(&index) = self.table_ids.borrow().get(&type_id) {
            return (index, Rc::clone(&self.tables.borrow()[index as usize]));
        }
        let mut tables = self.tables.borrow_mut();
        let index = u32::try_from(tables.len()).expect("fewer than 2^32 tables");
        let table: Rc<dyn Table> = Rc::new(T::default());
        tables.push(Rc::clone(&table));
        self.table_ids.borrow_mut().insert(type_id, index);
        (index, table)
    }

    fn refresh(&self, node: NodeId) -> Revision {
        let table = Rc::clone(&self.tables.borrow()[node.table as usize]);
        table.refresh(self, node)
    }

    fn record(&self, node: NodeId) {
        if let Some(frame) = self.stack.borrow_mut().last_mut() {
            frame.deps.push(node);
        }
    }

    fn count(&self, name: &'static str, computed: bool) {
        let mut stats = self.stats.borrow_mut();
        let counts = if computed { &mut stats.computed } else { &mut stats.reused };
        *counts.entry(name).or_insert(0) += 1;
    }

    fn cycle(&self, node: NodeId) -> ! {
        let stack = self.stack.borrow();
        let start = stack.iter().position(|f| f.node == node).unwrap_or(0);
        let path: Vec<String> = stack[start..]
            .iter()
            .map(|f| f.node)
            .chain([node])
            .map(|n| self.tables.borrow()[n.table as usize].describe(n.slot))
            .collect();
        panic!("query cycle: {}", path.join(" -> "));
    }
}

fn downcast<T: 'static>(table: &dyn Table) -> &T {
    table.as_any().downcast_ref::<T>().expect("table type matches its id")
}

trait Table {
    /// Brings the node up to date and returns the revision in which its value last changed.
    fn refresh(&self, db: &Db, node: NodeId) -> Revision;
    fn describe(&self, slot: u32) -> String;
    fn as_any(&self) -> &dyn Any;
}

/// Keys and their slots. The map is used only for lookup, never iterated, so its order
/// cannot reach any result.
struct Slots<K, S> {
    index: HashMap<K, u32>,
    items: Vec<(K, S)>,
}

impl<K: Clone + Eq + Hash, S> Slots<K, S> {
    fn new() -> Self {
        Self { index: HashMap::new(), items: Vec::new() }
    }

    fn find_or_insert(&mut self, key: &K, make: impl FnOnce() -> S) -> u32 {
        match self.index.get(key) {
            Some(&slot) => slot,
            None => self.insert(key.clone(), make()),
        }
    }

    fn find_or_insert_owned(&mut self, key: K, make: impl FnOnce() -> S) -> u32 {
        match self.index.get(&key) {
            Some(&slot) => slot,
            None => self.insert(key, make()),
        }
    }

    fn insert(&mut self, key: K, slot: S) -> u32 {
        let index = u32::try_from(self.items.len()).expect("fewer than 2^32 keys per table");
        self.items.push((key.clone(), slot));
        self.index.insert(key, index);
        index
    }
}

struct InputSlot<V> {
    value: Option<V>,
    fingerprint: Option<Fingerprint>,
    changed_at: Revision,
}

struct InputTable<I: Input> {
    slots: RefCell<Slots<I::Key, InputSlot<I::Value>>>,
}

impl<I: Input> Default for InputTable<I> {
    fn default() -> Self {
        Self { slots: RefCell::new(Slots::new()) }
    }
}

impl<I: Input> InputTable<I> {
    const EMPTY: fn() -> InputSlot<I::Value> =
        || InputSlot { value: None, fingerprint: None, changed_at: Revision::NEVER };

    fn slot(&self, key: &I::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert(key, Self::EMPTY)
    }

    fn slot_owned(&self, key: I::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert_owned(key, Self::EMPTY)
    }
}

impl<I: Input> Table for InputTable<I> {
    fn refresh(&self, _: &Db, node: NodeId) -> Revision {
        self.slots.borrow().items[node.slot as usize].1.changed_at
    }

    fn describe(&self, slot: u32) -> String {
        format!("{}({:?})", I::NAME, self.slots.borrow().items[slot as usize].0)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct QuerySlot<V> {
    value: Option<V>,
    fingerprint: Fingerprint,
    verified_at: Revision,
    changed_at: Revision,
    deps: Rc<[NodeId]>,
    running: bool,
}

struct QueryTable<Q: Query> {
    slots: RefCell<Slots<Q::Key, QuerySlot<Q::Value>>>,
}

impl<Q: Query> Default for QueryTable<Q> {
    fn default() -> Self {
        Self { slots: RefCell::new(Slots::new()) }
    }
}

impl<Q: Query> QueryTable<Q> {
    fn slot(&self, key: &Q::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert(key, || QuerySlot {
            value: None,
            fingerprint: Fingerprint::from_bytes([0; 32]),
            verified_at: Revision::NEVER,
            changed_at: Revision::NEVER,
            deps: Rc::from([]),
            running: false,
        })
    }

    fn try_reuse(&self, db: &Db, node: NodeId) -> Result<Revision, Q::Key> {
        let current = db.revision.get();
        let (key, deps, verified_at, changed_at, computed) = {
            let slots = self.slots.borrow();
            let (key, slot) = &slots.items[node.slot as usize];
            if slot.running {
                drop(slots);
                db.cycle(node);
            }
            (key.clone(), Rc::clone(&slot.deps), slot.verified_at, slot.changed_at, slot.value.is_some())
        };
        if !computed {
            return Err(key);
        }
        if verified_at == current {
            return Ok(changed_at);
        }
        if deps.iter().all(|&dep| db.refresh(dep) <= verified_at) {
            self.slots.borrow_mut().items[node.slot as usize].1.verified_at = current;
            db.count(Q::NAME, false);
            return Ok(changed_at);
        }
        Err(key)
    }

    fn execute(&self, db: &Db, node: NodeId, key: &Q::Key) -> Revision {
        self.slots.borrow_mut().items[node.slot as usize].1.running = true;
        db.stack.borrow_mut().push(Frame { node, deps: Vec::new() });
        let value = Q::compute(db, key);
        let frame = db.stack.borrow_mut().pop().expect("frame pushed above");
        let fingerprint = Fingerprint::of(VALUE_DOMAIN, &value);
        let current = db.revision.get();
        db.count(Q::NAME, true);

        let mut slots = self.slots.borrow_mut();
        let slot = &mut slots.items[node.slot as usize].1;
        slot.running = false;
        if slot.value.is_none() || slot.fingerprint != fingerprint {
            slot.value = Some(value);
            slot.fingerprint = fingerprint;
            slot.changed_at = current;
        }
        slot.deps = dedup(frame.deps);
        slot.verified_at = current;
        slot.changed_at
    }
}

impl<Q: Query> Table for QueryTable<Q> {
    fn refresh(&self, db: &Db, node: NodeId) -> Revision {
        match self.try_reuse(db, node) {
            Ok(changed_at) => changed_at,
            Err(key) => self.execute(db, node, &key),
        }
    }

    fn describe(&self, slot: u32) -> String {
        format!("{}({:?})", Q::NAME, self.slots.borrow().items[slot as usize].0)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Removes repeated reads, keeping the order of first reads.
fn dedup(deps: Vec<NodeId>) -> Rc<[NodeId]> {
    let mut seen = HashSet::with_capacity(deps.len());
    deps.into_iter().filter(|dep| seen.insert(*dep)).collect()
}
