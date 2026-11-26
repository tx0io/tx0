//! Inputs, set from outside between revisions.

use std::any::Any;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use super::storage::Keyed;
use super::{NodeId, Part, Table, VALUE_DOMAIN};
use crate::run::Run;
use crate::sync::Mutex;
use crate::workspace::Stats;
use crate::{Durability, Input, Revision};

pub(crate) struct InputTable<I: Input> {
    keyed: Keyed<I::Key, Mutex<Slot<I::Value>>>,
}

struct Slot<V> {
    value: Option<Arc<V>>,
    fingerprint: Option<Fingerprint>,
    changed_at: Revision,
    durability: Durability,
}

impl<V> Default for Slot<V> {
    /// A key that was never set reads as missing, with the lowest durability, so that results
    /// reading it are verified when it appears.
    fn default() -> Self {
        Self { value: None, fingerprint: None, changed_at: Revision::NEVER, durability: Durability::Low }
    }
}

impl<V> Clone for Slot<V> {
    fn clone(&self) -> Self {
        Self { value: self.value.clone(), ..*self }
    }
}

impl<I: Input> InputTable<I> {
    pub(crate) fn new() -> Self {
        Self { keyed: Keyed::new() }
    }

    pub(crate) fn id(&self, key: &I::Key) -> u32 {
        self.keyed.id(key)
    }

    pub(crate) fn read(&self, id: u32) -> (Option<Arc<I::Value>>, Durability) {
        let slot = self.keyed.slot(id).lock();
        (slot.value.clone(), slot.durability)
    }

    /// Stores a new value, keeping the durability when `durability` is `None`. Returns the
    /// durability of the results that may be affected, or `None` if neither the fingerprint
    /// nor the durability changed.
    pub(crate) fn write(
        &self,
        id: u32,
        value: Option<I::Value>,
        durability: Option<Durability>,
        revision: Revision,
    ) -> Option<Durability> {
        let fingerprint = value.as_ref().map(|v| Fingerprint::of(VALUE_DOMAIN, v));
        let mut slot = self.keyed.slot(id).lock();
        let durability = durability.unwrap_or(slot.durability);
        if slot.fingerprint == fingerprint && slot.durability == durability {
            return None;
        }
        // Results that read the old value carry its durability, so a change has to reach them
        // even when the new value is less durable.
        let affected = slot.durability.max(durability);
        *slot = Slot { value: value.map(Arc::new), fingerprint, changed_at: revision, durability };
        Some(affected)
    }
}

impl<I: Input> Table for InputTable<I> {
    fn changed_at(&self, _: &Arc<Run>, node: NodeId, _: Part) -> (Revision, Durability) {
        let slot = self.keyed.slot(node.key).lock();
        (slot.changed_at, slot.durability)
    }

    fn describe(&self, key: u32) -> String {
        format!("{}({:?})", I::NAME, self.keyed.key(key))
    }

    fn stable_key(&self, key: u32) -> (&'static str, Fingerprint) {
        (I::NAME, Fingerprint::of(super::KEY_DOMAIN, self.keyed.key(key)))
    }

    fn freeze(&self) -> Box<dyn Table> {
        let copy = Self::new();
        for id in 0..self.keyed.len() {
            // Keys still being added by a reader are missing inputs, which need no copy.
            let Some(key) = self.keyed.try_key(id) else { continue };
            let copied = copy.keyed.id(key);
            *copy.keyed.slot(copied).lock() = self.keyed.slot(id).lock().clone();
        }
        Box::new(copy)
    }

    fn add_stats(&self, _: &mut Stats) {}

    fn reset_stats(&self) {}

    fn as_any(&self) -> &dyn Any {
        self
    }

    #[cfg(test)]
    fn running(&self) -> usize {
        0
    }
}
