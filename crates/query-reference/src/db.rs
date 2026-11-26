//! The database: inputs, tables and the revision history.

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use crate::table::{Dep, InputTable, Memo, NodeId, Part, QueryTable, Table, downcast};
use crate::{Durability, Input, Query, Revision};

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

/// The database. See the crate documentation.
pub struct Db {
    revision: Cell<Revision>,
    /// For each durability, the last revision in which an input of that durability or a
    /// higher one changed.
    last_changed: Cell<[Revision; 3]>,
    tables: RefCell<Vec<Rc<dyn Table>>>,
    table_ids: RefCell<HashMap<TypeId, u32>>,
    stack: RefCell<Vec<NodeId>>,
    stats: RefCell<Stats>,
}

impl Default for Db {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Db {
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
            last_changed: Cell::new([Revision::FIRST; 3]),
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

    /// Sets an input. Setting a value with the same fingerprint and durability as the current
    /// one is not a change and does not start a new revision.
    pub fn set<I: Input>(&mut self, key: I::Key, value: I::Value, durability: Durability) {
        self.write::<I>(key, Some(value), Some(durability));
    }

    /// Removes an input. Queries that read it see `None`.
    pub fn remove<I: Input>(&mut self, key: &I::Key) {
        self.write::<I>(key.clone(), None, None);
    }

    /// Returns the value of a query, computing it only if needed.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn get<Q: Query>(&self, key: &Q::Key) -> Arc<Q::Value> {
        Arc::clone(&self.fetch::<Q>(key).1.value)
    }

    /// Returns the items a query emitted.
    ///
    /// # Panics
    ///
    /// If the query depends on itself.
    pub fn emitted<Q: Query>(&self, key: &Q::Key) -> Arc<[Q::Emit]> {
        Arc::clone(&self.fetch::<Q>(key).1.emitted)
    }

    fn write<I: Input>(&mut self, key: I::Key, value: Option<I::Value>, durability: Option<Durability>) {
        let (_, table) = self.table::<InputTable<I>>();
        let table = downcast::<InputTable<I>>(&*table);
        let slot = table.slot_owned(key);
        let durability = durability.unwrap_or_else(|| table.read(slot, |entry| entry.durability));
        let next = self.revision.get().next();
        if let Some(affected) = table.write(slot, value, durability, next) {
            self.revision.set(next);
            let mut last_changed = self.last_changed.get();
            for level in Durability::ALL.into_iter().filter(|level| *level <= affected) {
                last_changed[level.index()] = next;
            }
            self.last_changed.set(last_changed);
        }
    }

    pub(crate) fn fetch<Q: Query>(&self, key: &Q::Key) -> (NodeId, Rc<Memo<Q>>) {
        let (index, table) = self.table::<QueryTable<Q>>();
        let table = downcast::<QueryTable<Q>>(&*table);
        let node = NodeId { table: index, slot: table.slot(key) };
        (node, table.refresh(self, node))
    }

    /// The table of type `T` and its index, created on first use.
    pub(crate) fn table<T: Table + Default + 'static>(&self) -> (u32, Rc<dyn Table>) {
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

    /// Checks whether a memo verified at `verified_at` is still current: either nothing of
    /// its durability changed since, or every dependency, brought up to date in recorded
    /// order, is unchanged. Returns the durability of the memo if it is current, which is
    /// lower than before when a dependency became less durable without changing its value.
    pub(crate) fn verify(
        &self,
        durability: Durability,
        deps: &[Dep],
        verified_at: Revision,
    ) -> Option<Durability> {
        if self.last_changed.get()[durability.index()] <= verified_at {
            return Some(durability);
        }
        let mut lowest = Durability::High;
        let mut check = |(changed_at, durability): (Revision, Durability)| {
            lowest = lowest.min(durability);
            changed_at <= verified_at
        };
        let mut rest = deps;
        while let Some((&dep, tail)) = rest.split_first() {
            rest = tail;
            let unchanged = match dep {
                Dep::Input(node) => check(self.changed_at(node, Part::Value)),
                Dep::Query(node, part) => check(self.changed_at(node, part)),
                Dep::Group(len) => {
                    let (group, tail) = rest.split_at(len as usize);
                    rest = tail;
                    let changes: Vec<_> = group
                        .iter()
                        .map(|dep| match *dep {
                            Dep::Query(node, part) => self.changed_at(node, part),
                            _ => unreachable!("groups hold query reads"),
                        })
                        .collect();
                    let mut unchanged = true;
                    for change in changes {
                        unchanged &= check(change);
                    }
                    unchanged
                }
            };
            if !unchanged {
                return None;
            }
        }
        Some(lowest)
    }

    fn changed_at(&self, node: NodeId, part: Part) -> (Revision, Durability) {
        let table = Rc::clone(&self.tables.borrow()[node.table as usize]);
        table.changed_at(self, node, part)
    }

    pub(crate) fn push(&self, node: NodeId) {
        self.stack.borrow_mut().push(node);
    }

    pub(crate) fn pop(&self) {
        self.stack.borrow_mut().pop();
    }

    pub(crate) fn count(&self, name: &'static str, computed: bool) {
        let mut stats = self.stats.borrow_mut();
        let counts = if computed { &mut stats.computed } else { &mut stats.reused };
        *counts.entry(name).or_insert(0) += 1;
    }

    /// Reports the cycle that closes at `node`. The path starts at its node with the
    /// smallest stable key, so it does not depend on where the cycle was entered.
    pub(crate) fn cycle(&self, node: NodeId) -> ! {
        let mut path: Vec<NodeId> = {
            let stack = self.stack.borrow();
            let start = stack.iter().position(|n| *n == node).unwrap_or(0);
            stack[start..].to_vec()
        };
        let tables = self.tables.borrow();
        let first = (0..path.len())
            .min_by_key(|&i| tables[path[i].table as usize].stable_key(path[i].slot))
            .unwrap_or(0);
        path.rotate_left(first);
        path.push(path[0]);
        let names: Vec<String> = path.iter().map(|n| tables[n.table as usize].describe(n.slot)).collect();
        panic!("query cycle: {}", names.join(" -> "));
    }
}
