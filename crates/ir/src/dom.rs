//! Orders of blocks and the dominator tree.

use crate::body::{BlockId, Body};
use crate::builder::index_u32;

/// The blocks reachable from the entry, in reverse postorder of a depth-first search that
/// visits successors in the order of [`Terminator::edges`](crate::Terminator::edges).
/// For a finished body this is `b0, b1, ...` in order.
#[must_use]
pub fn reverse_postorder(body: &Body) -> Vec<BlockId> {
    let mut visited = vec![false; body.blocks.len()];
    let mut post = Vec::with_capacity(body.blocks.len());
    if body.blocks.is_empty() {
        return post;
    }
    let succs = |b: BlockId| -> Vec<BlockId> {
        let mut succs: Vec<BlockId> = body.block(b).term.successors().collect();
        succs.reverse();
        succs
    };
    visited[0] = true;
    let mut stack = vec![(BlockId::ENTRY, succs(BlockId::ENTRY))];
    while let Some((block, pending)) = stack.last_mut() {
        if let Some(next) = pending.pop() {
            if !visited[next.index()] {
                visited[next.index()] = true;
                stack.push((next, succs(next)));
            }
        } else {
            post.push(*block);
            stack.pop();
        }
    }
    post.reverse();
    post
}

/// The dominator tree, computed as Cooper, Harvey and Kennedy describe in "A Simple, Fast
/// Dominance Algorithm" (2001). Block `a` dominates `b` if every path from the entry to
/// `b` passes through `a`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dominators {
    /// The immediate dominator of each reachable block; the entry's is itself.
    idom: Vec<Option<BlockId>>,
    /// Preorder and postorder numbers in the dominator tree, for constant-time queries.
    pre: Vec<u32>,
    post: Vec<u32>,
}

impl Dominators {
    #[must_use]
    pub fn new(body: &Body) -> Self {
        let n = body.blocks.len();
        let order = reverse_postorder(body);
        let mut rank = vec![u32::MAX; n];
        for (i, &b) in order.iter().enumerate() {
            rank[b.index()] = index_u32(i);
        }
        let preds = body.predecessors();
        let mut idom: Vec<Option<BlockId>> = vec![None; n];
        if n > 0 {
            idom[0] = Some(BlockId::ENTRY);
        }
        let intersect = |idom: &[Option<BlockId>], mut a: BlockId, mut b: BlockId| {
            while a != b {
                // Blocks processed so far all have a dominator.
                while rank[a.index()] > rank[b.index()] {
                    let Some(up) = idom[a.index()] else { return a };
                    a = up;
                }
                while rank[b.index()] > rank[a.index()] {
                    let Some(up) = idom[b.index()] else { return b };
                    b = up;
                }
            }
            a
        };
        let mut changed = true;
        while changed {
            changed = false;
            for &b in order.iter().skip(1) {
                let mut new = None;
                for &p in &preds[b.index()] {
                    if idom[p.index()].is_none() {
                        continue;
                    }
                    new = Some(match new {
                        None => p,
                        Some(current) => intersect(&idom, p, current),
                    });
                }
                if new.is_some() && idom[b.index()] != new {
                    idom[b.index()] = new;
                    changed = true;
                }
            }
        }
        let mut children: Vec<Vec<BlockId>> = vec![Vec::new(); n];
        for &b in order.iter().skip(1) {
            if let Some(parent) = idom[b.index()] {
                children[parent.index()].push(b);
            }
        }
        let (mut pre, mut post) = (vec![u32::MAX; n], vec![u32::MAX; n]);
        let (mut pre_clock, mut post_clock) = (0, 0);
        if n > 0 {
            let mut stack = vec![(BlockId::ENTRY, 0usize)];
            pre[0] = 0;
            pre_clock = 1;
            while let Some((block, next)) = stack.last_mut() {
                if let Some(&child) = children[block.index()].get(*next) {
                    *next += 1;
                    pre[child.index()] = pre_clock;
                    pre_clock += 1;
                    stack.push((child, 0));
                } else {
                    post[block.index()] = post_clock;
                    post_clock += 1;
                    stack.pop();
                }
            }
        }
        let _ = pre_clock;
        Self { idom, pre, post }
    }

    /// The immediate dominator, or `None` for the entry and for unreachable blocks.
    #[must_use]
    pub fn idom(&self, block: BlockId) -> Option<BlockId> {
        self.idom[block.index()].filter(|&d| d != block)
    }

    #[must_use]
    pub fn is_reachable(&self, block: BlockId) -> bool {
        self.idom[block.index()].is_some()
    }

    /// Whether `a` dominates `b`. Every reachable block dominates itself; unreachable
    /// blocks dominate nothing and are dominated by nothing.
    #[must_use]
    pub fn dominates(&self, a: BlockId, b: BlockId) -> bool {
        self.is_reachable(a)
            && self.is_reachable(b)
            && self.pre[a.index()] <= self.pre[b.index()]
            && self.post[b.index()] <= self.post[a.index()]
    }
}
