use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::{Analysis, Direction, Lattice, Limits, solve};
use tx0_ir::{BlockId, Body, Call, Callee, Inst, Pooled, Span, Terminator, ValueId};
use tx0_java::kind::{IF_STMT, METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxTree};

use super::flow::{Flow, node_at};
use super::info;

/// ```java
/// lock.lock();
/// if (queue.isEmpty()) {
///     return null; // returns with the lock held
/// }
/// Task task = queue.poll();
/// lock.unlock();
/// return task;
/// ```
///
/// A lock that a method takes and releases on most paths, but not on one that returns,
/// stays held after that return: the next thread that asks for it waits forever.
///
/// The rule follows each method through the shared IR and tracks which locks may be held:
/// one is taken by `lock()` or `lockInterruptibly()` and released by `unlock()`; where a
/// branch tests `isHeldByCurrentThread()` or `isLocked()`, the lock is not held on its
/// false side. Locks are told apart by the text of the expression they are called on.
/// Reported is a lock that may still be held at one return of a method while another
/// return of the same method has released it. Left alone are a method that returns with
/// the lock held on every path or never releases it, which takes it for its caller; a
/// method that returns `boolean`, which usually tells its caller whether it took the lock;
/// locks taken by `tryLock`, whose outcome is often kept in a flag the analysis does not
/// follow; a lock taken under a condition, unless it leaks at a return inside that
/// condition, since the release is often guarded by the same test made again; and paths
/// that leave with an exception, which `unlock-outside-finally` covers.
pub(crate) struct LockHeldOnReturn(RuleInfo);

impl LockHeldOnReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-held-on-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-667"],
            "a lock the method releases on some paths is still held on a path that returns",
        ))
    }
}

impl Default for LockHeldOnReturn {
    fn default() -> Self {
        Self::new()
    }
}

/// What a call does to a lock, named by a number per body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Acquire(u32),
    /// `tryLock`: acquired where its result is true.
    Try(u32),
    Release(u32),
    /// `isHeldByCurrentThread` or `isLocked`: not held where its result is false.
    Held(u32),
}

/// The lock events of one body: by call, and by the value a call returns.
struct Events {
    /// For each call: its block, its instruction or `None` for a terminator, the event and
    /// the call's span.
    calls: Vec<(BlockId, Option<usize>, Event, Span)>,
    results: Vec<(ValueId, Event, Span)>,
}

/// The receiver text of a call, without whitespace, from its syntax.
fn receiver_key(tree: &SyntaxTree, span: Span) -> Option<String> {
    let node = node_at(tree, span)?;
    let call = crate::syntax::Call::of(node)?;
    let receiver = call.receiver?;
    Some(receiver.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect())
}

fn events(body: &Body, tree: &SyntaxTree) -> Option<Events> {
    let mut keys: Vec<String> = Vec::new();
    let mut out = Events { calls: Vec::new(), results: Vec::new() };
    let mut classify = |call: &Call<Pooled>, span: Span| -> Option<Event> {
        let Callee::Virtual { selector, .. } = call.callee else { return None };
        let name = body.symbol(selector);
        let kind: fn(u32) -> Event = match (name, call.args.len()) {
            ("lock" | "lockInterruptibly", 0) => Event::Acquire,
            ("tryLock", _) => Event::Try,
            ("unlock", 0) => Event::Release,
            ("isHeldByCurrentThread" | "isLocked", 0) => Event::Held,
            _ => return None,
        };
        let key = receiver_key(tree, span)?;
        let id = if let Some(i) = keys.iter().position(|k| *k == key) {
            i
        } else {
            keys.push(key);
            keys.len() - 1
        };
        Some(kind(u32::try_from(id).ok()?))
    };
    for id in body.block_ids() {
        let block = body.block(id);
        let spans = body.spans_of(id);
        for (i, inst) in body.insts_of(id).iter().enumerate() {
            if let Inst::Call(call) = inst
                && let Some(event) = classify(call, spans[i])
            {
                out.calls.push((id, Some(i), event, spans[i]));
                if let Some(&dst) = body.list(call.dsts).first() {
                    out.results.push((dst, event, spans[i]));
                }
            }
        }
        if let Terminator::Call { call, .. } = &block.term
            && let Some(event) = classify(call, block.term_span)
        {
            out.calls.push((id, None, event, block.term_span));
            if let Some(&dst) = body.list(call.dsts).first() {
                out.results.push((dst, event, block.term_span));
            }
        }
    }
    let acquires = out.calls.iter().any(|c| matches!(c.2, Event::Acquire(_)));
    let releases = out.calls.iter().any(|c| matches!(c.2, Event::Release(_)));
    (acquires && releases).then_some(out)
}

/// The locks that may be held: the spans of the calls that took them, with their locks.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Held(Vec<(Span, u32)>);

impl Lattice for Held {
    fn join(&mut self, other: &Self) -> bool {
        let before = self.0.len();
        for item in &other.0 {
            if let Err(i) = self.0.binary_search(item) {
                self.0.insert(i, *item);
            }
        }
        self.0.len() != before
    }
}

impl Held {
    fn apply(&mut self, event: Event, span: Span) {
        match event {
            Event::Acquire(lock) => {
                if let Err(i) = self.0.binary_search(&(span, lock)) {
                    self.0.insert(i, (span, lock));
                }
            }
            Event::Release(lock) => self.0.retain(|(_, l)| *l != lock),
            Event::Try(_) | Event::Held(_) => {}
        }
    }
}

struct Locks<'e>(&'e Events);

impl Analysis for Locks<'_> {
    type State = Held;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> Held {
        Held::default()
    }

    fn boundary(&self, _: &Body) -> Held {
        Held::default()
    }

    fn transfer_block(&self, _: &Body, block: BlockId, state: &mut Held) {
        for &(at, inst, event, span) in &self.0.calls {
            if at == block && inst.is_some() {
                state.apply(event, span);
            }
        }
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &Held) -> Option<Held> {
        let mut out = state.clone();
        match &body.block(from).term {
            Terminator::Call { .. } => {
                // Paths that throw are left to `unlock-outside-finally`.
                if edge != 0 {
                    return None;
                }
                for &(at, inst, event, span) in &self.0.calls {
                    if at == from && inst.is_none() {
                        out.apply(event, span);
                    }
                }
            }
            Terminator::Branch { cond, .. } => {
                for &(value, event, span) in &self.0.results {
                    if value != *cond {
                        continue;
                    }
                    if let Event::Held(lock) = event
                        && edge == 1
                    {
                        out.apply(Event::Release(lock), span);
                    }
                }
            }
            _ => {}
        }
        Some(out)
    }
}

impl Rule for LockHeldOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        // For each acquiring call: the spans of the returns it may reach still held.
        let mut leaks: BTreeMap<Span, Vec<Span>> = BTreeMap::new();
        for (node, body, _) in flow.bodies_with_nodes() {
            // A method that answers whether it took the lock, as `tryEnter`, returns
            // with it held by design.
            let decl = tree.node(node);
            let answers = decl.kind() == METHOD_DECL
                && crate::scope::type_child(decl).is_some_and(|t| t.text() == b"boolean");
            if answers {
                continue;
            }
            let Some(events) = events(body, tree) else { continue };
            let released: Vec<u32> = events
                .calls
                .iter()
                .filter_map(|c| if let Event::Release(l) = c.2 { Some(l) } else { None })
                .collect();
            let results = solve(&Locks(&events), body, Limits::default());
            if !results.complete {
                continue;
            }
            // The returns that are reached, with what may be held at each.
            let reachable = normal_reachable(body);
            let exits: Vec<(Span, &Held)> = body
                .block_ids()
                .filter(|id| matches!(body.block(*id).term, Terminator::Return(_)) && reachable[id.index()])
                .map(|id| (body.block(id).term_span, &results.end[id.index()]))
                .collect();
            for &(span, held) in &exits {
                for &(acquired, lock) in &held.0 {
                    // Some return must leave the lock released: a method that returns
                    // with it held on every path takes it for its caller.
                    let released_somewhere = exits.iter().any(|(_, h)| !h.0.iter().any(|(_, l)| *l == lock));
                    if released.contains(&lock) && released_somewhere {
                        leaks.entry(acquired).or_default().push(span);
                    }
                }
            }
        }
        let mut found = Vec::new();
        for (acquired, returns) in leaks {
            let Some(node) = node_at(tree, acquired) else { continue };
            let Some(lock) = crate::syntax::Call::of(node).and_then(|c| c.receiver) else { continue };
            // A lock taken under a condition is often released under the same condition
            // tested again, which the analysis does not tie together: only returns inside
            // every `if` around the lock count.
            let guards: Vec<SyntaxNode<'_>> =
                crate::syntax::enclosing(node).filter(|a| a.kind() == IF_STMT).collect();
            let exits: Vec<SyntaxNode<'_>> = returns
                .iter()
                .filter_map(|s| node_at(tree, *s))
                .filter(|n| n.kind() == RETURN_STMT)
                .filter(|n| guards.iter().all(|g| n.ancestors().any(|a| a == *g)))
                .collect();
            let falls_off =
                returns.iter().any(|s| node_at(tree, *s).is_some_and(|n| n.kind() != RETURN_STMT));
            if exits.is_empty() && !(falls_off && guards.is_empty()) {
                continue;
            }
            found.push((node, lock, exits.first().copied()));
        }
        for (node, lock, exit) in found {
            let text = crate::syntax::one_line(cx, lock);
            let mut report = cx
                .report(node, format!("`{text}` is still held on a path that returns"))
                .note("release it on every path, usually in a `finally` block right after taking it");
            if let Some(exit) = exit {
                report = report.label(exit, "returns with the lock held");
            }
            report.emit();
        }
    }
}

/// The blocks that control reaches without an exception.
fn normal_reachable(body: &Body) -> Vec<bool> {
    let mut seen = vec![false; body.blocks.len()];
    let mut work = vec![BlockId::ENTRY];
    seen[0] = true;
    while let Some(id) = work.pop() {
        for (edge, kind) in body.block(id).term.edges() {
            if kind == tx0_ir::EdgeKind::Normal && !seen[edge.block.index()] {
                seen[edge.block.index()] = true;
                work.push(edge.block);
            }
        }
    }
    seen
}
