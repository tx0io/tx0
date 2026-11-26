//! Tables of inputs and memoized query results.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use crate::cx::Frame;
use crate::db::Db;
use crate::{Cx, Durability, Input, Query, Revision};

const KEY_DOMAIN: &str = "tx0 query key v1";
const VALUE_DOMAIN: &str = "tx0 query value v1";
const EMITTED_DOMAIN: &str = "tx0 query emitted v1";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct NodeId {
    pub(crate) table: u32,
    pub(crate) slot: u32,
}

/// Which part of a query result was read.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Part {
    Value,
    Emitted,
}

/// One recorded read. A `Group` header is followed by the reads of one `get_all` call.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Dep {
    Input(NodeId),
    Query(NodeId, Part),
    Group(u32),
}

pub(crate) trait Table {
    /// Brings the node up to date and returns the revision in which `part` last changed,
    /// with the durability of the node.
    fn changed_at(&self, db: &Db, node: NodeId, part: Part) -> (Revision, Durability);
    fn describe(&self, slot: u32) -> String;
    /// Orders nodes independently of the order in which keys were first seen.
    fn stable_key(&self, slot: u32) -> (&'static str, Fingerprint);
    fn as_any(&self) -> &dyn Any;
}

pub(crate) fn downcast<T: 'static>(table: &dyn Table) -> &T {
    table.as_any().downcast_ref::<T>().expect("table type matches its id")
}

/// Keys and their slots. The map is used only for lookup, never iterated, so its order
/// cannot reach any result.
struct Slots<K, S> {
    index: HashMap<K, u32>,
    items: Vec<(K, S)>,
}

impl<K: crate::Key, S> Slots<K, S> {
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

    fn stable_key(&self, name: &'static str, slot: u32) -> (&'static str, Fingerprint) {
        (name, Fingerprint::of(KEY_DOMAIN, &self.items[slot as usize].0))
    }
}

pub(crate) struct InputSlot<V> {
    pub(crate) value: Option<Arc<V>>,
    fingerprint: Option<Fingerprint>,
    pub(crate) changed_at: Revision,
    pub(crate) durability: Durability,
}

pub(crate) struct InputTable<I: Input> {
    slots: RefCell<Slots<I::Key, InputSlot<I::Value>>>,
}

impl<I: Input> Default for InputTable<I> {
    fn default() -> Self {
        Self { slots: RefCell::new(Slots::new()) }
    }
}

impl<I: Input> InputTable<I> {
    const EMPTY: fn() -> InputSlot<I::Value> = || InputSlot {
        value: None,
        fingerprint: None,
        changed_at: Revision::NEVER,
        durability: Durability::Low,
    };

    pub(crate) fn slot(&self, key: &I::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert(key, Self::EMPTY)
    }

    pub(crate) fn slot_owned(&self, key: I::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert_owned(key, Self::EMPTY)
    }

    pub(crate) fn read<R>(&self, slot: u32, read: impl FnOnce(&InputSlot<I::Value>) -> R) -> R {
        read(&self.slots.borrow().items[slot as usize].1)
    }

    /// Stores a new value. Returns the durability whose results may be affected, or `None` if
    /// neither the fingerprint nor the durability changed.
    pub(crate) fn write(
        &self,
        slot: u32,
        value: Option<I::Value>,
        durability: Durability,
        revision: Revision,
    ) -> Option<Durability> {
        let fingerprint = value.as_ref().map(|v| Fingerprint::of(VALUE_DOMAIN, v));
        let mut slots = self.slots.borrow_mut();
        let entry = &mut slots.items[slot as usize].1;
        if entry.fingerprint == fingerprint && entry.durability == durability {
            return None;
        }
        let affected = entry.durability.max(durability);
        *entry = InputSlot { value: value.map(Arc::new), fingerprint, changed_at: revision, durability };
        Some(affected)
    }
}

impl<I: Input> Table for InputTable<I> {
    fn changed_at(&self, _: &Db, node: NodeId, _: Part) -> (Revision, Durability) {
        self.read(node.slot, |entry| (entry.changed_at, entry.durability))
    }

    fn describe(&self, slot: u32) -> String {
        format!("{}({:?})", I::NAME, self.slots.borrow().items[slot as usize].0)
    }

    fn stable_key(&self, slot: u32) -> (&'static str, Fingerprint) {
        self.slots.borrow().stable_key(I::NAME, slot)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The result of one execution of a query. Immutable once stored; verification only moves
/// the `verified_at` of the slot that holds it.
pub(crate) struct Memo<Q: Query> {
    pub(crate) value: Arc<Q::Value>,
    pub(crate) value_fp: Fingerprint,
    value_changed_at: Revision,
    pub(crate) emitted: Arc<[Q::Emit]>,
    emitted_fp: Fingerprint,
    emitted_changed_at: Revision,
    pub(crate) durability: Durability,
    deps: Box<[Dep]>,
}

impl<Q: Query> Memo<Q> {
    fn changed_at(&self, part: Part) -> Revision {
        match part {
            Part::Value => self.value_changed_at,
            Part::Emitted => self.emitted_changed_at,
        }
    }

    fn with_durability(&self, durability: Durability) -> Self {
        Self {
            value: Arc::clone(&self.value),
            emitted: Arc::clone(&self.emitted),
            deps: self.deps.clone(),
            durability,
            ..*self
        }
    }
}

struct QuerySlot<Q: Query> {
    memo: Option<Rc<Memo<Q>>>,
    verified_at: Revision,
    running: bool,
}

pub(crate) struct QueryTable<Q: Query> {
    slots: RefCell<Slots<Q::Key, QuerySlot<Q>>>,
}

impl<Q: Query> Default for QueryTable<Q> {
    fn default() -> Self {
        Self { slots: RefCell::new(Slots::new()) }
    }
}

impl<Q: Query> QueryTable<Q> {
    pub(crate) fn slot(&self, key: &Q::Key) -> u32 {
        self.slots.borrow_mut().find_or_insert(key, || QuerySlot {
            memo: None,
            verified_at: Revision::NEVER,
            running: false,
        })
    }

    /// Brings the node up to date and returns its memo.
    pub(crate) fn refresh(&self, db: &Db, node: NodeId) -> Rc<Memo<Q>> {
        let current = db.revision();
        let (key, old) = {
            let mut slots = self.slots.borrow_mut();
            let (key, entry) = &mut slots.items[node.slot as usize];
            if entry.running {
                drop(slots);
                db.cycle(node);
            }
            match &entry.memo {
                Some(memo) if entry.verified_at == current => return Rc::clone(memo),
                memo => {
                    entry.running = true;
                    (key.clone(), memo.as_ref().map(|memo| (Rc::clone(memo), entry.verified_at)))
                }
            }
        };

        db.push(node);
        let verified = old.as_ref().and_then(|(memo, verified_at)| {
            Some((memo, db.verify(memo.durability, &memo.deps, *verified_at)?))
        });
        let memo = match verified {
            Some((memo, durability)) => {
                db.count(Q::NAME, false);
                if durability == memo.durability {
                    Rc::clone(memo)
                } else {
                    Rc::new(memo.with_durability(durability))
                }
            }
            None => Self::execute(db, &key, old.as_ref().map(|(memo, _)| memo)),
        };
        db.pop();

        let mut slots = self.slots.borrow_mut();
        let entry = &mut slots.items[node.slot as usize].1;
        entry.memo = Some(Rc::clone(&memo));
        entry.verified_at = current;
        entry.running = false;
        memo
    }

    fn execute(db: &Db, key: &Q::Key, old: Option<&Rc<Memo<Q>>>) -> Rc<Memo<Q>> {
        let frame = Frame::new::<Q>();
        let value = Q::compute(&Cx::new(db, &frame), key);
        let (deps, durability, emitted) = frame.finish::<Q::Emit>();
        db.count(Q::NAME, true);

        let current = db.revision();
        let value_fp = Fingerprint::of(VALUE_DOMAIN, &value);
        let emitted_fp = Fingerprint::of(EMITTED_DOMAIN, &emitted[..]);
        let (value, value_changed_at) = match old {
            Some(old) if old.value_fp == value_fp => (Arc::clone(&old.value), old.value_changed_at),
            _ => (Arc::new(value), current),
        };
        let (emitted, emitted_changed_at) = match old {
            Some(old) if old.emitted_fp == emitted_fp => (Arc::clone(&old.emitted), old.emitted_changed_at),
            _ => (Arc::from(emitted), current),
        };
        Rc::new(Memo {
            value,
            value_fp,
            value_changed_at,
            emitted,
            emitted_fp,
            emitted_changed_at,
            durability,
            deps: deps.into_boxed_slice(),
        })
    }
}

impl<Q: Query> Table for QueryTable<Q> {
    fn changed_at(&self, db: &Db, node: NodeId, part: Part) -> (Revision, Durability) {
        let memo = self.refresh(db, node);
        (memo.changed_at(part), memo.durability)
    }

    fn describe(&self, slot: u32) -> String {
        format!("{}({:?})", Q::NAME, self.slots.borrow().items[slot as usize].0)
    }

    fn stable_key(&self, slot: u32) -> (&'static str, Fingerprint) {
        self.slots.borrow().stable_key(Q::NAME, slot)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
