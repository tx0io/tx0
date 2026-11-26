//! Waiting for other threads, and finding cycles among waiting threads.
//!
//! A thread blocks in two ways: on a slot another thread is computing, or at the end of a
//! fan-out whose items other threads are still running. Before it blocks, it records what it
//! waits for in the registry of the engine and searches the registry for a path of waiting
//! threads that leads back to itself. Such a path is a cycle of queries, which would otherwise
//! hang every thread on it.
//!
//! The search runs under the registry lock, so of the threads that close a cycle, the last
//! one to block finds it. Only blocked threads can be on a cycle, so a blocked thread also
//! records the fan-out items it is running, and a wait on a fan-out leads to the blocked
//! threads running its items. A wait on a slot counts only while the slot's latch is unset, so
//! a thread that has just finished what others wait for never appears to be part of a cycle.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread::{self, ThreadId};

use crate::sync::{Condvar, Mutex};
use crate::table::NodeId;

/// How a `Running` slot was left.
#[derive(Clone, Debug)]
pub(crate) enum Outcome {
    /// A memo was published.
    Ready,
    /// The owner was cancelled and returned the slot to its previous state.
    Released,
    /// The owner panicked with this message.
    Panicked(Arc<str>),
}

impl Outcome {
    /// The outcome for a slot whose owner unwinds with `payload`.
    pub(crate) fn of_unwind(payload: &(dyn Any + Send)) -> Self {
        if payload.is::<crate::run::Cancel>() {
            Self::Released
        } else {
            Self::Panicked(panic_message(payload).into())
        }
    }
}

pub(crate) fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else {
        "query panicked"
    }
}

/// Set once, when a `Running` slot is left. Waiters block until then.
#[derive(Debug, Default)]
pub(crate) struct Latch {
    outcome: Mutex<Option<Outcome>>,
    set: Condvar,
}

impl Latch {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Sets the outcome unless one is set already.
    pub(crate) fn set(&self, outcome: Outcome) {
        let mut current = self.outcome.lock();
        if current.is_none() {
            *current = Some(outcome);
            drop(current);
            self.set.notify_all();
        }
    }

    fn is_set(&self) -> bool {
        self.outcome.lock().is_some()
    }

    pub(crate) fn wait(&self) -> Outcome {
        let mut outcome = self.outcome.lock();
        loop {
            if let Some(outcome) = &*outcome {
                return outcome.clone();
            }
            outcome = self.set.wait(outcome);
        }
    }
}

thread_local! {
    static ME: ThreadId = thread::current().id();
    /// The slots this thread holds in `Running` state, outermost first.
    static HELD: RefCell<Vec<NodeId>> = const { RefCell::new(Vec::new()) };
    /// The fan-out items this thread runs, outermost first, by fan-out and node.
    static ITEMS: RefCell<Vec<(usize, NodeId)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn me() -> ThreadId {
    ME.with(|me| *me)
}

/// Records that the current thread holds `node`, until the guard is dropped.
pub(crate) fn hold(node: NodeId) -> Held {
    HELD.with(|held| held.borrow_mut().push(node));
    Held(())
}

#[derive(Debug)]
pub(crate) struct Held(());

impl Drop for Held {
    fn drop(&mut self) {
        HELD.with(|held| held.borrow_mut().pop());
    }
}

/// The nodes held by the current thread from `node` on, if it holds `node`.
pub(crate) fn held_from(node: NodeId) -> Option<Vec<NodeId>> {
    HELD.with(|held| {
        let held = held.borrow();
        let start = held.iter().position(|n| *n == node)?;
        Some(held[start..].to_vec())
    })
}

/// Records that the current thread runs the item `node` of the fan-out `fan_out`, until the
/// guard is dropped.
pub(crate) fn run_item(fan_out: usize, node: NodeId) -> RunningItem {
    ITEMS.with(|items| items.borrow_mut().push((fan_out, node)));
    RunningItem(())
}

#[derive(Debug)]
pub(crate) struct RunningItem(());

impl Drop for RunningItem {
    fn drop(&mut self) {
        ITEMS.with(|items| items.borrow_mut().pop());
    }
}

/// What a blocked thread waits for.
pub(crate) enum Target {
    Slot {
        node: NodeId,
        owner: ThreadId,
        latch: Arc<Latch>,
    },
    /// The end of a fan-out, identified as by [`run_item`].
    FanOut(usize),
}

struct Blocked {
    target: Target,
    held: Vec<NodeId>,
    items: Vec<(usize, NodeId)>,
}

/// A cycle of waiting threads.
pub(crate) struct Cycle {
    /// The nodes along the cycle, in dependency order.
    pub(crate) nodes: Vec<NodeId>,
    /// The latch of a slot that a thread on the cycle waits for. Every cycle has one, since
    /// waits for fan-outs alone only nest.
    pub(crate) latch: Arc<Latch>,
}

/// The threads of an engine that are blocked, and what on.
#[derive(Default)]
pub(crate) struct Waits {
    blocked: Mutex<HashMap<ThreadId, Blocked>>,
}

impl std::fmt::Debug for Waits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waits").finish_non_exhaustive()
    }
}

impl Waits {
    /// Registers the current thread as blocked on `target` until the guard is dropped.
    /// Returns the cycle that blocking would close, if there is one.
    pub(crate) fn block(&self, target: Target) -> (Registered<'_>, Option<Cycle>) {
        let me = me();
        let mut blocked = self.blocked.lock();
        let held = HELD.with(|held| held.borrow().clone());
        let items = ITEMS.with(|items| items.borrow().clone());
        blocked.insert(me, Blocked { target, held, items });
        let cycle = find_cycle(&blocked, me);
        (Registered { waits: self, me }, cycle)
    }
}

/// Removes the registration of a blocked thread when dropped.
pub(crate) struct Registered<'a> {
    waits: &'a Waits,
    me: ThreadId,
}

impl Drop for Registered<'_> {
    fn drop(&mut self) {
        self.waits.blocked.lock().remove(&self.me);
    }
}

/// The blocked threads `thread` waits for, each with the node through which it waits: a slot
/// the other thread holds, or the item of a fan-out the other thread runs. Threads that are
/// not blocked lead nowhere, so they are left out.
fn successors(blocked: &HashMap<ThreadId, Blocked>, thread: ThreadId) -> Vec<(ThreadId, NodeId)> {
    match blocked.get(&thread).map(|b| &b.target) {
        Some(Target::Slot { node, owner, latch }) if !latch.is_set() => vec![(*owner, *node)],
        Some(&Target::FanOut(fan_out)) => {
            let mut running: Vec<(ThreadId, NodeId)> = blocked
                .iter()
                .filter_map(|(other, b)| {
                    b.items.iter().find(|(f, _)| *f == fan_out).map(|(_, node)| (*other, *node))
                })
                .collect();
            // The map is unordered; the search must not be.
            running.sort_by_key(|(_, node)| (node.table, node.key));
            running
        }
        Some(Target::Slot { .. }) | None => Vec::new(),
    }
}

/// Depth-first search for a path of waits from `me` back to `me`.
fn find_cycle(blocked: &HashMap<ThreadId, Blocked>, me: ThreadId) -> Option<Cycle> {
    let mut path: Vec<(ThreadId, NodeId)> = Vec::new();
    let mut pending = vec![successors(blocked, me).into_iter()];
    let mut visited = HashSet::new();
    while let Some(next) = pending.last_mut() {
        let Some((thread, node)) = next.next() else {
            pending.pop();
            path.pop();
            continue;
        };
        if thread == me {
            path.push((thread, node));
            let latch = path
                .iter()
                .find_map(|(thread, _)| match &blocked[thread].target {
                    Target::Slot { latch, .. } => Some(Arc::clone(latch)),
                    Target::FanOut(_) => None,
                })
                .expect("a cycle waits for a slot");
            return Some(Cycle { nodes: nodes_along(blocked, &path), latch });
        }
        if visited.insert(thread) {
            path.push((thread, node));
            pending.push(successors(blocked, thread).into_iter());
        }
    }
    None
}

/// Each thread on the path contributes the nodes it holds from the one through which it is
/// waited for to its innermost one, which is waiting for the next thread.
fn nodes_along(blocked: &HashMap<ThreadId, Blocked>, path: &[(ThreadId, NodeId)]) -> Vec<NodeId> {
    let mut nodes = Vec::new();
    for (thread, entry) in path {
        let held = &blocked[thread].held;
        if let Some(start) = held.iter().position(|n| n == entry) {
            nodes.extend_from_slice(&held[start..]);
        }
    }
    nodes
}
