//! Memoized query results and the states of their slots.

use std::any::Any;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::thread::ThreadId;

use tx0_fingerprint::Fingerprint;

use super::storage::Keyed;
use super::{Dep, EMITTED_DOMAIN, KEY_DOMAIN, NodeId, Part, Table, VALUE_DOMAIN};
use crate::cx::{Cx, Frame};
use crate::run::Run;
use crate::sync::Mutex;
use crate::wait::{self, Latch, Outcome};
use crate::workspace::Stats;
use crate::{Durability, Query, Revision};

pub(crate) struct QueryTable<Q: Query> {
    keyed: Keyed<Q::Key, Mutex<State<Q>>>,
    computed: AtomicU64,
    reused: AtomicU64,
}

/// The state of one slot. A slot is `Running` while one thread computes or verifies it; the
/// slot lock is held only for transitions, never while a query runs.
#[derive(Default)]
enum State<Q: Query> {
    /// Never computed in this workspace.
    #[default]
    Empty,
    /// Being computed or verified by `owner`. Other threads that need it wait on `latch`.
    Running { owner: ThreadId, latch: Arc<Latch> },
    /// Computed, and known to be current in revision `verified_at`.
    Ready { memo: Arc<Memo<Q>>, verified_at: Revision },
}

/// The result of one execution of a query. Immutable; verification moves only the
/// `verified_at` of the slot that holds it.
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

impl<Q: Query> QueryTable<Q> {
    pub(crate) fn new() -> Self {
        Self { keyed: Keyed::new(), computed: AtomicU64::new(0), reused: AtomicU64::new(0) }
    }

    pub(crate) fn id(&self, key: &Q::Key) -> u32 {
        self.keyed.id(key)
    }

    /// The memo of the slot if it is current in `revision`.
    pub(crate) fn current(&self, id: u32, revision: Revision) -> Option<Arc<Memo<Q>>> {
        match &*self.keyed.slot(id).lock() {
            State::Ready { memo, verified_at } if *verified_at == revision => Some(Arc::clone(memo)),
            _ => None,
        }
    }

    /// Brings the slot up to date for `run` and returns its memo.
    ///
    /// The first thread to find the slot stale claims it by moving it to `Running`. Others
    /// wait until the owner publishes the memo, or until it unwinds and returns the slot to
    /// its previous state, in which case one of them claims it next.
    pub(crate) fn fetch(&self, run: &Arc<Run>, node: NodeId) -> Arc<Memo<Q>> {
        let slot = self.keyed.slot(node.key);
        let (previous, latch) = loop {
            let mut state = slot.lock();
            match &*state {
                State::Ready { memo, verified_at } if *verified_at == run.revision => {
                    return Arc::clone(memo);
                }
                State::Running { owner, latch } => {
                    let (owner, latch) = (*owner, Arc::clone(latch));
                    drop(state);
                    run.wait_for(node, owner, &latch);
                }
                State::Empty | State::Ready { .. } => {
                    let latch = Arc::new(Latch::new());
                    let running = State::Running { owner: wait::me(), latch: Arc::clone(&latch) };
                    break (mem::replace(&mut *state, running), latch);
                }
            }
        };
        let old = match previous {
            State::Ready { memo, verified_at } => Some((memo, verified_at)),
            State::Empty | State::Running { .. } => None,
        };

        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            let _held = wait::hold(node, &latch);
            self.refresh(run, node, old.as_ref())
        }));

        let mut state = slot.lock();
        match result {
            Ok(memo) => {
                *state = State::Ready { memo: Arc::clone(&memo), verified_at: run.revision };
                drop(state);
                latch.set(Outcome::Ready);
                memo
            }
            Err(payload) => {
                *state = match old {
                    Some((memo, verified_at)) => State::Ready { memo, verified_at },
                    None => State::Empty,
                };
                drop(state);
                latch.set(Outcome::of_unwind(payload.as_ref()));
                panic::resume_unwind(payload)
            }
        }
    }

    fn refresh(&self, run: &Arc<Run>, node: NodeId, old: Option<&(Arc<Memo<Q>>, Revision)>) -> Arc<Memo<Q>> {
        if let Some((memo, verified_at)) = old
            && let Some(durability) = run.verify(memo.durability, &memo.deps, *verified_at)
        {
            self.reused.fetch_add(1, Relaxed);
            return if durability == memo.durability {
                Arc::clone(memo)
            } else {
                Arc::new(memo.with_durability(durability))
            };
        }
        self.execute(run, node, old.map(|(memo, _)| memo))
    }

    fn execute(&self, run: &Arc<Run>, node: NodeId, old: Option<&Arc<Memo<Q>>>) -> Arc<Memo<Q>> {
        let frame = Frame::new::<Q>(run);
        let value = Q::compute(&Cx::new(run, &frame), self.keyed.key(node.key));
        let (deps, durability, emitted) = frame.finish::<Q::Emit>();
        self.computed.fetch_add(1, Relaxed);

        let value_fp = Fingerprint::of(VALUE_DOMAIN, &value);
        let emitted_fp = Fingerprint::of(EMITTED_DOMAIN, &emitted[..]);
        let (value, value_changed_at) = match old {
            Some(old) if old.value_fp == value_fp => (Arc::clone(&old.value), old.value_changed_at),
            _ => (Arc::new(value), run.revision),
        };
        let (emitted, emitted_changed_at) = match old {
            Some(old) if old.emitted_fp == emitted_fp => (Arc::clone(&old.emitted), old.emitted_changed_at),
            _ => (Arc::from(emitted), run.revision),
        };
        Arc::new(Memo {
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
    fn changed_at(&self, run: &Arc<Run>, node: NodeId, part: Part) -> (Revision, Durability) {
        let memo = self.fetch(run, node);
        (memo.changed_at(part), memo.durability)
    }

    fn describe(&self, key: u32) -> String {
        format!("{}({:?})", Q::NAME, self.keyed.key(key))
    }

    fn stable_key(&self, key: u32) -> (&'static str, Fingerprint) {
        (Q::NAME, Fingerprint::of(KEY_DOMAIN, self.keyed.key(key)))
    }

    fn freeze(&self) -> Box<dyn Table> {
        Box::new(Self::new())
    }

    fn add_stats(&self, stats: &mut Stats) {
        for (counts, counter) in [(&mut stats.computed, &self.computed), (&mut stats.reused, &self.reused)] {
            let count = counter.load(Relaxed);
            if count > 0 {
                *counts.entry(Q::NAME).or_insert(0) += count;
            }
        }
    }

    fn reset_stats(&self) {
        self.computed.store(0, Relaxed);
        self.reused.store(0, Relaxed);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    #[cfg(test)]
    fn running(&self) -> usize {
        (0..self.keyed.len())
            .filter(|&id| matches!(*self.keyed.slot(id).lock(), State::Running { .. }))
            .count()
    }
}
