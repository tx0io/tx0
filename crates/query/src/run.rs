//! One request on one revision of a workspace, as seen by the threads working on it.

use std::any::Any;
use std::panic;
use std::sync::Arc;
use std::thread::ThreadId;

use crate::pool::FanOut;
use crate::sync::AtomicBool;
use crate::table::{Dep, NodeId, Part};
use crate::wait::{self, Latch, Outcome, Target};
use crate::workspace::Shared;
use crate::{Durability, Priority, Revision};

/// The unwinding payload of a cancelled request. It is private to the engine, so query code
/// cannot catch it by name and turn a cancellation into a value.
pub(crate) struct Cancel;

pub(crate) struct Run {
    pub(crate) ws: Arc<Shared>,
    pub(crate) revision: Revision,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) priority: Priority,
}

impl Run {
    /// A cancellation point: unwinds if the revision has been cancelled.
    pub(crate) fn check(&self) {
        #[cfg(test)]
        crate::tests::cancellation::point(&self.cancelled);
        if self.cancelled.load() {
            panic::resume_unwind(Box::new(Cancel));
        }
    }

    /// Checks whether a memo verified at `verified_at` is still current: either nothing of
    /// its durability changed since, or every dependency, brought up to date in recorded
    /// order, is unchanged. Returns the durability of the memo if it is current, which is
    /// lower than before when a dependency became less durable without changing its value.
    pub(crate) fn verify(
        self: &Arc<Self>,
        durability: Durability,
        deps: &[Dep],
        verified_at: Revision,
    ) -> Option<Durability> {
        if self.ws.last_changed(durability) <= verified_at {
            return Some(durability);
        }
        let mut lowest = Durability::High;
        let mut unchanged = |(changed_at, durability): (Revision, Durability)| {
            lowest = lowest.min(durability);
            changed_at <= verified_at
        };
        let mut rest = deps;
        while let Some((&dep, tail)) = rest.split_first() {
            self.check();
            rest = tail;
            let current = match dep {
                Dep::Input(node) => unchanged(self.ws.table(node.table).changed_at(self, node, Part::Value)),
                Dep::Query(node, part) => unchanged(self.ws.table(node.table).changed_at(self, node, part)),
                Dep::Group(len) => {
                    let (group, tail) = rest.split_at(len as usize);
                    rest = tail;
                    let (nodes, part) = split_group(group);
                    let changes = self.parallel(nodes, move |run, node| {
                        run.ws.table(node.table).changed_at(run, node, part)
                    });
                    changes.into_iter().fold(true, |all, change| unchanged(change) & all)
                }
            };
            if !current {
                return None;
            }
        }
        Some(lowest)
    }

    /// Runs `item` for every node, with the help of idle workers, and returns the results in
    /// the order of `nodes`. The calling thread claims items itself. If items panic or are
    /// cancelled, the unwinding continues with the item of the lowest index, after every
    /// claimed item has finished.
    pub(crate) fn parallel<R, F>(self: &Arc<Self>, nodes: Vec<NodeId>, item: F) -> Vec<R>
    where
        R: Send + 'static,
        F: Fn(&Arc<Self>, NodeId) -> R + Send + Sync + 'static,
    {
        if nodes.len() <= 1 || self.ws.engine.pool.threads() == 1 {
            return nodes.into_iter().map(|node| item(self, node)).collect();
        }
        FanOut::run(self, nodes, item, true).unwrap_or_else(|payload| panic::resume_unwind(payload))
    }

    /// Runs a request on the pool, without working on it on the calling thread.
    pub(crate) fn request<R, F>(self: &Arc<Self>, node: NodeId, item: F) -> Result<R, Box<dyn Any + Send>>
    where
        R: Send + 'static,
        F: Fn(&Arc<Self>, NodeId) -> R + Send + Sync + 'static,
    {
        FanOut::run(self, vec![node], item, false).map(|mut results| results.pop().expect("one result"))
    }

    /// Blocks until the thread `owner` leaves the `Running` state of `node`.
    pub(crate) fn wait_for(&self, node: NodeId, owner: ThreadId, latch: &Arc<Latch>) {
        if owner == wait::me() {
            let path = wait::held_from(node).expect("a slot owned by this thread is held by it");
            self.cycle(path);
        }
        let (registered, cycle) =
            self.ws.engine.waits.block(Target::Slot { node, owner, latch: Arc::clone(latch) });
        if let Some(cycle) = cycle {
            drop(registered);
            self.cycle(cycle.nodes);
        }
        let blocking = self.ws.engine.pool.blocking();
        let outcome = latch.wait();
        drop(blocking);
        drop(registered);
        match outcome {
            Outcome::Ready | Outcome::Released => self.check(),
            Outcome::Panicked(message) => panic::resume_unwind(Box::new(message.to_string())),
        }
    }

    /// Panics with the report of a cycle through `path`.
    pub(crate) fn cycle(&self, path: Vec<NodeId>) -> ! {
        panic!("{}", self.cycle_report(path));
    }

    /// Describes a cycle starting at its node with the smallest stable key, so that the report
    /// does not depend on where the cycle was entered or which thread found it.
    pub(crate) fn cycle_report(&self, mut path: Vec<NodeId>) -> String {
        let stable_key = |node: &NodeId| self.ws.table(node.table).stable_key(node.key);
        let first = (0..path.len()).min_by_key(|&i| stable_key(&path[i])).unwrap_or(0);
        path.rotate_left(first);
        path.extend(path.first().copied());
        let names: Vec<String> = path.iter().map(|n| self.ws.table(n.table).describe(n.key)).collect();
        format!("query cycle: {}", names.join(" -> "))
    }
}

fn split_group(group: &[Dep]) -> (Vec<NodeId>, Part) {
    let mut part = Part::Value;
    let nodes = group
        .iter()
        .map(|dep| match *dep {
            Dep::Query(node, p) => {
                part = p;
                node
            }
            Dep::Input(_) | Dep::Group(_) => unreachable!("groups hold query reads"),
        })
        .collect();
    (nodes, part)
}
