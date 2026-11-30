//! The solver's state and its decision procedure.
//!
//! Nodes stand for the terms the atoms mention, plus two nodes for true and false. A
//! union-find over nodes forms equivalence classes; each class root owns a [`Dom`].
//! Propagation runs a worklist of nodes to a fixpoint: a visited node computes its value
//! from its arguments (forward), refines its arguments from its value (backward), reacts
//! when it is a boolean whose value is known (an equality merges or separates its sides, a
//! comparison adds a difference edge), and moves bounds along the difference edges at it.
//! Every change is recorded on a trail and undone exactly by `undo_to`.

// Node indices fit in `u32`: registration stops at `u32::MAX` nodes.
#![allow(clippy::cast_possible_truncation)]

use std::collections::{HashMap, VecDeque};

use super::dom::{Dom, backward, disjoint, transfer};
use super::{Atom, Budget, Check, Model};
use crate::intern::FastBuild;
use crate::term::{Op, Sort, TermId, Terms, apply, signed};

pub(super) const NONE: u32 = u32::MAX;
pub(super) const TRUE: u32 = 0;
pub(super) const FALSE: u32 = 1;

/// Signed and unsigned reading of the difference graph.
pub(super) const UNSIGNED: usize = 0;
pub(super) const SIGNED: usize = 1;

const FLAG_COMPARISON: u8 = 1;

/// The unsigned value of a signed number of width `w`.
#[allow(clippy::cast_sign_loss)]
fn to_unsigned(v: i64, w: u8) -> u64 {
    (v as u64) & crate::term::mask(u32::from(w))
}
const FLAG_LINK_UNSIGNED: u8 = 2;
const FLAG_LINK_SIGNED: u8 = 4;

#[derive(Clone, Copy, Debug)]
pub(super) struct Node {
    /// The term, or `NONE` for the true and false nodes.
    pub(super) term: u32,
    pub(super) op: Op,
    pub(super) sort: Sort,
    pub(super) args_start: u32,
    pub(super) args_len: u32,
    pub(super) parent: u32,
    pub(super) size: u32,
    /// The next member of the class, a circular list.
    pub(super) next: u32,
    /// Head of the list of nodes that have this node as an argument.
    pub(super) use_head: u32,
    pub(super) out_head: [u32; 2],
    pub(super) in_head: [u32; 2],
    pub(super) flags: u8,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Edge {
    /// `value(to) - value(from) <= c` in the reading of the graph.
    pub(super) from: u32,
    pub(super) to: u32,
    pub(super) c: i128,
    pub(super) graph: u8,
    pub(super) next_out: u32,
    pub(super) next_in: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct SigKey {
    op: Op,
    args: [u32; 3],
}

#[derive(Clone, Copy, Debug)]
enum Undo {
    Register(u32),
    Alias(u32),
    Union { child: u32 },
    Dom { node: u32, old: Dom },
    Sig { key: SigKey, old: Option<u32> },
    Value { key: (u8, u64), old: Option<u32> },
    Diseq,
    Edge,
    Flag { node: u32, flag: u8 },
}

/// Why propagation stopped early.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stop {
    Conflict,
    Budget,
}

type Step = Result<(), Stop>;

#[derive(Debug, Default)]
pub(super) struct Engine {
    atoms: Vec<Atom>,
    /// Atoms below this index are asserted into the state.
    processed: usize,
    /// Trail length before each processed atom was asserted.
    marks: Vec<usize>,
    /// The processed atom whose assertion led to a contradiction.
    conflict: Option<usize>,

    node_of: Vec<u32>,
    pub(super) nodes: Vec<Node>,
    pub(super) doms: Vec<Dom>,
    pub(super) args: Vec<u32>,
    uses: Vec<(u32, u32)>,
    pub(super) edges: Vec<Edge>,
    pub(super) diseqs: Vec<(u32, u32)>,
    /// Nodes of `Or`, `And` and equalities of booleans, in registration order.
    connectives: Vec<u32>,
    sigs: HashMap<SigKey, u32, FastBuild>,
    values: HashMap<(u8, u64), u32, FastBuild>,
    trail: Vec<Undo>,

    pending: Vec<(u32, u32)>,
    queue: Vec<u32>,
    queued: Vec<bool>,
    scratch: Vec<u32>,
    // Shortest paths.
    dist: Vec<i128>,
    spfa: VecDeque<u32>,
    in_spfa: Vec<bool>,
    touched: Vec<u32>,

    /// Whether a check looks for a model; without, it only tries to refute.
    witness: bool,
    /// The node the last model attempt failed at, or `NONE`.
    pub(super) blame: u32,
    steps: u32,
    limit: u32,
    last_steps: u32,
    total_steps: u64,
}

fn sort_code(sort: Sort) -> u8 {
    match sort {
        Sort::Bool => 0,
        Sort::Int(w) => w,
        Sort::Ref => 255,
    }
}

fn width(sort: Sort) -> u8 {
    match sort {
        Sort::Bool => 1,
        Sort::Int(w) => w,
        Sort::Ref => 64,
    }
}

impl Engine {
    pub(super) fn push(&mut self, atom: Atom) {
        self.atoms.push(atom);
    }

    pub(super) fn pop(&mut self) {
        let i = self.atoms.len().checked_sub(1).expect("pop needs an atom on the stack");
        self.atoms.pop();
        if i < self.processed {
            self.undo_to(self.marks[i]);
            self.marks.truncate(i);
            self.processed = i;
            self.clear_work();
            if self.conflict.is_some_and(|k| k >= i) {
                self.conflict = None;
            }
        }
    }

    pub(super) fn depth(&self) -> usize {
        self.atoms.len()
    }

    pub(super) fn atoms(&self) -> &[Atom] {
        &self.atoms
    }

    pub(super) fn last_steps(&self) -> u32 {
        self.last_steps
    }

    pub(super) fn total_steps(&self) -> u64 {
        self.total_steps
    }

    pub(super) fn clear(&mut self) {
        self.atoms.clear();
        self.processed = 0;
        self.marks.clear();
        self.conflict = None;
        self.node_of.clear();
        self.nodes.clear();
        self.doms.clear();
        self.args.clear();
        self.uses.clear();
        self.edges.clear();
        self.diseqs.clear();
        self.connectives.clear();
        self.sigs.clear();
        self.values.clear();
        self.trail.clear();
        self.clear_work();
        self.total_steps = 0;
    }

    pub(super) fn reserved_bytes(&self) -> usize {
        self.atoms.capacity() * size_of::<Atom>()
            + self.node_of.capacity() * 4
            + self.nodes.capacity() * size_of::<Node>()
            + self.doms.capacity() * size_of::<Dom>()
            + self.args.capacity() * 4
            + self.uses.capacity() * 8
            + self.edges.capacity() * size_of::<Edge>()
            + self.diseqs.capacity() * 8
            + self.sigs.capacity() * (size_of::<SigKey>() + 4)
            + self.values.capacity() * 20
            + self.trail.capacity() * size_of::<Undo>()
            + self.dist.capacity() * 16
    }

    fn clear_work(&mut self) {
        self.pending.clear();
        for &n in &self.queue {
            if let Some(q) = self.queued.get_mut(n as usize) {
                *q = false;
            }
        }
        self.queue.clear();
    }

    fn init(&mut self) {
        if !self.nodes.is_empty() {
            return;
        }
        for v in [1u64, 0] {
            let n = u32::try_from(self.nodes.len()).unwrap_or(NONE);
            self.nodes.push(Node {
                term: NONE,
                op: Op::Const(Sort::Bool, v),
                sort: Sort::Bool,
                args_start: 0,
                args_len: 0,
                parent: n,
                size: 1,
                next: n,
                use_head: NONE,
                out_head: [NONE; 2],
                in_head: [NONE; 2],
                flags: 0,
            });
            self.doms.push(Dom::konst(1, v));
            self.queued.push(false);
            self.values.insert((0, v), n);
        }
    }

    // Steps and the budget.

    fn step(&mut self) -> Step {
        self.steps += 1;
        if self.steps > self.limit { Err(Stop::Budget) } else { Ok(()) }
    }

    // The query.

    pub(super) fn check(&mut self, terms: &Terms, budget: Budget, witness: bool) -> Check {
        self.witness = witness;
        self.init();
        self.steps = 0;
        self.limit = budget.steps;
        if self.node_of.len() < terms.len() {
            self.node_of.resize(terms.len(), NONE);
        }
        let answer = self.decide(terms);
        self.last_steps = self.steps.min(self.limit);
        self.total_steps += u64::from(self.last_steps);
        answer
    }

    fn decide(&mut self, terms: &Terms) -> Check {
        if self.conflict.is_some() {
            return Check::Unsat;
        }
        // Finish what an earlier check left when its budget ran out.
        if self.processed > 0 {
            match self.propagate() {
                Ok(()) => {}
                Err(Stop::Conflict) => {
                    self.conflict = Some(self.processed - 1);
                    return Check::Unsat;
                }
                Err(Stop::Budget) => return Check::Unknown,
            }
        }
        while self.processed < self.atoms.len() {
            let i = self.processed;
            self.marks.push(self.trail.len());
            self.processed += 1;
            let atom = self.atoms[i];
            let n = self.register(terms, atom);
            self.pending.push((n, TRUE));
            match self.propagate() {
                Ok(()) => {}
                Err(Stop::Conflict) => {
                    self.conflict = Some(i);
                    return Check::Unsat;
                }
                Err(Stop::Budget) => return Check::Unknown,
            }
        }
        let mark = self.trail.len();
        let answer = match self.search() {
            Ok(answer) => answer,
            Err(_) => Check::Unknown,
        };
        self.undo_to(mark);
        self.clear_work();
        answer
    }

    /// Case splits on boolean structure propagation left open, then a model.
    fn search(&mut self) -> Result<Check, Stop> {
        match self.propagate() {
            Ok(()) => {}
            Err(Stop::Conflict) => return Ok(Check::Unsat),
            Err(Stop::Budget) => return Err(Stop::Budget),
        }
        if let Some(x) = self.open_decision() {
            let mut unknown = false;
            for side in [TRUE, FALSE] {
                let mark = self.trail.len();
                self.pending.push((x, side));
                let r = self.search();
                self.undo_to(mark);
                self.clear_work();
                match r {
                    Ok(Check::Sat(m)) => return Ok(Check::Sat(m)),
                    Ok(Check::Unsat) => {}
                    Ok(Check::Unknown) => unknown = true,
                    Err(stop) => return Err(stop),
                }
            }
            return Ok(if unknown { Check::Unknown } else { Check::Unsat });
        }
        if !self.witness {
            return Ok(Check::Unknown);
        }
        if let Some(model) = self.build_model()? {
            return Ok(Check::Sat(Some(model)));
        }
        // No model at hand: take the free class with the fewest values, try the values at
        // the ends of its domain one by one with propagation, then split the domain in two
        // halves, which together decide the query.
        let Some(n) = self.split_class() else { return Ok(Check::Unknown) };
        let d = self.doms[n as usize];
        let w = d.w;
        let mut values: Vec<u64> = Vec::with_capacity(5);
        let few = d.umax - d.umin < 4;
        if few {
            values.extend((d.umin..=d.umax).filter(|&v| d.contains(v)));
        } else {
            let ends = [d.umin, d.umax, to_unsigned(d.smax, w), to_unsigned(d.smin, w), 0];
            for v in ends {
                if d.contains(v) && !values.contains(&v) {
                    values.push(v);
                }
            }
        }
        let mut unknown = false;
        let mid = d.umin + (d.umax - d.umin) / 2;
        let halves = [Dom::unsigned(w, d.umin, mid), Dom::unsigned(w, mid + 1, d.umax)];
        let branches = values.iter().map(|&v| Dom::konst(w, v)).chain(halves.into_iter().filter(|_| !few));
        for branch in branches.collect::<Vec<_>>() {
            let mark = self.trail.len();
            let r = match self.refine(n, &branch) {
                Err(Stop::Conflict) => Ok(Check::Unsat),
                Err(Stop::Budget) => Err(Stop::Budget),
                Ok(()) => self.search(),
            };
            self.undo_to(mark);
            self.clear_work();
            match r {
                Ok(Check::Sat(m)) => return Ok(Check::Sat(m)),
                Ok(Check::Unsat) => {}
                // Single values only try; the halves decide.
                Ok(Check::Unknown) => unknown |= few || branch.singleton().is_none(),
                Err(stop) => return Err(stop),
            }
        }
        Ok(if unknown { Check::Unknown } else { Check::Unsat })
    }

    /// The class to branch on: the free class (no interpreted member) with the fewest
    /// values, else any open class with the fewest.
    fn split_class(&self) -> Option<u32> {
        if self.blame != NONE
            && (self.blame as usize) < self.nodes.len()
            && let Some(n) = self.open_free_below(self.blame)
        {
            return Some(n);
        }
        let mut best: Option<(bool, u64, u32)> = None;
        // A scan of every class for each split is work outside the solver's own steps,
        // which only the budget of the file bounds.
        tx0_budget::step(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        for i in 0..self.nodes.len() as u32 {
            if self.find(i) != i {
                continue;
            }
            let d = self.doms[i as usize];
            if d.singleton().is_some() {
                continue;
            }
            let mut computed = false;
            let mut m = i;
            loop {
                let node = &self.nodes[m as usize];
                computed |= node.op.is_interpreted();
                m = node.next;
                if m == i {
                    break;
                }
            }
            let key = (computed, d.umax - d.umin, i);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        best.map(|(_, _, n)| n)
    }

    /// Whether no member of class `r` is interpreted, so its value is free to choose.
    pub(super) fn is_free(&self, r: u32) -> bool {
        let mut m = r;
        loop {
            let node = &self.nodes[m as usize];
            if node.op.is_interpreted() {
                return false;
            }
            m = node.next;
            if m == r {
                return true;
            }
        }
    }

    /// The open free class with the fewest values among the arguments of `n`, transitively,
    /// and `n`'s own class.
    fn open_free_below(&self, n: u32) -> Option<u32> {
        let mut stack = vec![n];
        let mut seen = 0;
        let mut best: Option<(u64, u32)> = None;
        while let Some(m) = stack.pop() {
            seen += 1;
            if seen > 256 {
                break;
            }
            let r = self.find(m);
            let d = self.doms[r as usize];
            if d.singleton().is_none() && self.is_free(r) {
                let key = (d.umax - d.umin, r);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
            stack.extend_from_slice(self.arg_list(m));
        }
        best.map(|(_, r)| r)
    }

    /// A boolean argument whose value would settle a connective that propagation left
    /// open: a true `Or`, a false `And`, or an equality of booleans.
    fn open_decision(&self) -> Option<u32> {
        for &i in &self.connectives {
            let node = &self.nodes[i as usize];
            let Some(v) = self.dom_of(i).singleton() else { continue };
            let [a, b] = [self.arg(i, 0), self.arg(i, 1)];
            let known = |x: u32| self.dom_of(x).singleton().is_some();
            let unsettled = match node.op {
                Op::Or => v == 1 && !known(a) && !known(b),
                Op::And => v == 0 && !known(a) && !known(b),
                _ => !known(a) && !known(b),
            };
            if unsettled {
                return Some(a);
            }
        }
        None
    }

    // Nodes and classes.

    pub(super) fn find(&self, mut n: u32) -> u32 {
        loop {
            let p = self.nodes[n as usize].parent;
            if p == n {
                return n;
            }
            n = p;
        }
    }

    pub(super) fn dom_of(&self, n: u32) -> Dom {
        self.doms[self.find(n) as usize]
    }

    pub(super) fn arg(&self, n: u32, i: usize) -> u32 {
        self.args[self.nodes[n as usize].args_start as usize + i]
    }

    pub(super) fn arg_list(&self, n: u32) -> &[u32] {
        let node = &self.nodes[n as usize];
        &self.args[node.args_start as usize..(node.args_start + node.args_len) as usize]
    }

    fn register(&mut self, terms: &Terms, t: TermId) -> u32 {
        let ti = t.index();
        if self.node_of[ti] != NONE {
            return self.node_of[ti];
        }
        let op = terms.op(t);
        if let Op::Const(Sort::Bool, v) = op {
            let n = if v == 1 { TRUE } else { FALSE };
            self.node_of[ti] = n;
            self.trail.push(Undo::Alias(t.as_u32()));
            return n;
        }
        let targs = terms.args(t);
        // Arguments first, without recursion: deep terms must not exhaust the stack.
        if targs.iter().any(|a| self.node_of[a.index()] == NONE) {
            let mut stack = vec![(t, false)];
            while let Some((u, expanded)) = stack.pop() {
                if self.node_of[u.index()] != NONE {
                    continue;
                }
                let args = terms.args(u);
                if expanded || args.iter().all(|a| self.node_of[a.index()] != NONE) {
                    if u != t {
                        self.register(terms, u);
                    }
                } else {
                    stack.push((u, true));
                    stack.extend(args.iter().map(|&a| (a, false)));
                }
            }
        }
        let args_start = u32::try_from(self.args.len()).unwrap_or(NONE);
        let n = u32::try_from(self.nodes.len()).unwrap_or(NONE);
        for &a in targs {
            let an = self.node_of[a.index()];
            self.args.push(an);
            let head = self.nodes[an as usize].use_head;
            self.uses.push((n, head));
            self.nodes[an as usize].use_head = u32::try_from(self.uses.len() - 1).unwrap_or(NONE);
        }
        let sort = terms.sort(t);
        let w = width(sort);
        let dom = match op {
            Op::Const(_, v) => Dom::konst(w, v),
            Op::Len(_) => Dom { smin: 0, ..Dom::full(w) },
            _ => Dom::full(w),
        };
        self.nodes.push(Node {
            term: t.as_u32(),
            op,
            sort,
            args_start,
            args_len: u32::try_from(targs.len()).unwrap_or(0),
            parent: n,
            size: 1,
            next: n,
            use_head: NONE,
            out_head: [NONE; 2],
            in_head: [NONE; 2],
            flags: 0,
        });
        self.doms.push(dom);
        if self.queued.len() < self.nodes.len() {
            self.queued.push(false);
        }
        self.node_of[ti] = n;
        self.trail.push(Undo::Register(t.as_u32()));
        let boolean_args = targs.len() == 2 && terms.sort(targs[0]) == Sort::Bool;
        if matches!(op, Op::Or | Op::And) || op == Op::Eq && boolean_args {
            self.connectives.push(n);
        }
        if !targs.is_empty() {
            self.rehash(n);
        }
        if dom.singleton().is_some() {
            self.note_value(n);
        }
        self.enqueue(n);
        n
    }

    fn signature(&self, n: u32) -> Option<SigKey> {
        let node = &self.nodes[n as usize];
        if node.args_len > 3 {
            return None;
        }
        let mut args = [NONE; 3];
        for (i, &a) in self.arg_list(n).iter().enumerate() {
            args[i] = self.find(a);
        }
        Some(SigKey { op: node.op, args })
    }

    /// Looks `n` up by its current signature: a congruent node in another class is merged.
    fn rehash(&mut self, n: u32) {
        let Some(key) = self.signature(n) else { return };
        let found = self.sigs.get(&key).copied();
        if let Some(o) = found
            && o != n
            && self.signature(o) == Some(key)
        {
            if self.find(o) != self.find(n) {
                self.pending.push((n, o));
            }
            return;
        }
        if found == Some(n) {
            return;
        }
        self.trail.push(Undo::Sig { key, old: found });
        self.sigs.insert(key, n);
    }

    /// A class whose domain became one value joins the class of the same constant.
    fn note_value(&mut self, n: u32) {
        let r = self.find(n);
        let Some(v) = self.doms[r as usize].singleton() else { return };
        let key = (sort_code(self.nodes[n as usize].sort), v);
        let found = self.values.get(&key).copied();
        match found {
            Some(o) if self.find(o) == r => {}
            Some(o) if (o as usize) < self.nodes.len() => self.pending.push((r, o)),
            _ => {
                self.trail.push(Undo::Value { key, old: found });
                self.values.insert(key, r);
            }
        }
    }

    fn enqueue(&mut self, n: u32) {
        let i = n as usize;
        if !self.queued[i] {
            self.queued[i] = true;
            self.queue.push(n);
        }
    }

    fn members(&mut self, r: u32) -> Vec<u32> {
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        let mut m = r;
        loop {
            out.push(m);
            m = self.nodes[m as usize].next;
            if m == r {
                break;
            }
        }
        out
    }

    fn enqueue_class(&mut self, r: u32) {
        let members = self.members(r);
        for &m in &members {
            self.enqueue(m);
            let mut u = self.nodes[m as usize].use_head;
            while u != NONE {
                let (user, next) = self.uses[u as usize];
                self.enqueue(user);
                u = next;
            }
        }
        self.scratch = members;
    }

    /// Intersects the domain of `n`'s class with `d`.
    fn refine(&mut self, n: u32, d: &Dom) -> Step {
        let r = self.find(n);
        let old = self.doms[r as usize];
        let new = old.meet(d).ok_or(Stop::Conflict)?;
        if new != old {
            self.trail.push(Undo::Dom { node: r, old });
            self.doms[r as usize] = new;
            self.enqueue_class(r);
            if new.singleton().is_some() && old.singleton().is_none() {
                self.note_value(r);
            }
        }
        Ok(())
    }

    fn propagate(&mut self) -> Step {
        loop {
            // Steps are taken before work is removed, so that work stopped by the budget
            // stays for the next check.
            if !self.pending.is_empty() {
                self.step()?;
                if let Some((a, b)) = self.pending.pop()
                    && let Err(stop) = self.union(a, b)
                {
                    if stop == Stop::Budget {
                        self.pending.push((a, b));
                    }
                    return Err(stop);
                }
                continue;
            }
            if !self.queue.is_empty() {
                self.step()?;
                if let Some(n) = self.queue.pop() {
                    self.queued[n as usize] = false;
                    if (n as usize) < self.nodes.len()
                        && let Err(stop) = self.visit(n)
                    {
                        if stop == Stop::Budget {
                            self.enqueue(n);
                        }
                        return Err(stop);
                    }
                }
                continue;
            }
            return Ok(());
        }
    }

    fn has_diseq(&self, a: u32, b: u32) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        self.diseqs.iter().any(|&(x, y)| {
            let (fx, fy) = (self.find(x), self.find(y));
            (fx == ra && fy == rb) || (fx == rb && fy == ra)
        })
    }

    fn union(&mut self, a: u32, b: u32) -> Step {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return Ok(());
        }
        if self.has_diseq(ra, rb) {
            return Err(Stop::Conflict);
        }
        let meet = self.doms[ra as usize].meet(&self.doms[rb as usize]).ok_or(Stop::Conflict)?;
        let (child, parent) =
            if self.nodes[ra as usize].size < self.nodes[rb as usize].size { (ra, rb) } else { (rb, ra) };
        // Equal values: link the two vertices of the difference graphs, while they are
        // still apart, so that a cycle through the equality is seen.
        for g in [UNSIGNED, SIGNED] {
            if self.has_edges(child, g) || self.has_edges(parent, g) {
                self.add_edge(g, child, parent, 0)?;
                self.add_edge(g, parent, child, 0)?;
            }
        }
        let members = self.members(child);
        let parent_changed = self.doms[parent as usize] != meet;
        self.trail.push(Undo::Union { child });
        self.trail.push(Undo::Dom { node: parent, old: self.doms[parent as usize] });
        self.nodes[child as usize].parent = parent;
        self.nodes[parent as usize].size += self.nodes[child as usize].size;
        let (cn, pn) = (self.nodes[child as usize].next, self.nodes[parent as usize].next);
        self.nodes[child as usize].next = pn;
        self.nodes[parent as usize].next = cn;
        self.doms[parent as usize] = meet;
        // Congruence: users of the smaller class may now meet a congruent node.
        for &m in &members {
            let mut u = self.nodes[m as usize].use_head;
            while u != NONE {
                let (user, next) = self.uses[u as usize];
                self.rehash(user);
                u = next;
            }
        }
        // The members of the smaller class and their users see a new class; the larger
        // class's members only need a visit when its domain changed.
        for &m in &members {
            self.enqueue(m);
            let mut u = self.nodes[m as usize].use_head;
            while u != NONE {
                let (user, next) = self.uses[u as usize];
                self.enqueue(user);
                u = next;
            }
        }
        self.scratch = members;
        if meet.singleton().is_some() {
            self.note_value(parent);
        }
        if parent_changed {
            self.enqueue_class(parent);
        }
        Ok(())
    }

    fn has_edges(&self, n: u32, g: usize) -> bool {
        let node = &self.nodes[n as usize];
        node.out_head[g] != NONE || node.in_head[g] != NONE
    }

    fn set_flag(&mut self, n: u32, flag: u8) -> bool {
        let node = &mut self.nodes[n as usize];
        if node.flags & flag != 0 {
            return false;
        }
        node.flags |= flag;
        self.trail.push(Undo::Flag { node: n, flag });
        true
    }

    fn add_diseq(&mut self, a: u32, b: u32) -> Step {
        if self.find(a) == self.find(b) {
            return Err(Stop::Conflict);
        }
        if self.has_diseq(a, b) {
            return Ok(());
        }
        self.diseqs.push((a, b));
        self.trail.push(Undo::Diseq);
        let (ra, rb) = (self.find(a), self.find(b));
        self.enqueue_class(ra);
        self.enqueue_class(rb);
        Ok(())
    }

    /// Adds `value(v) - value(u) <= c` to graph `g`, after checking that it closes no
    /// negative cycle. The check always runs to the end, so that the graph never holds an
    /// undetected negative cycle; its relaxations are charged to the budget afterwards.
    fn add_edge(&mut self, g: usize, u: u32, v: u32, c: i128) -> Step {
        let (u, v) = (self.find(u), self.find(v));
        if u == v {
            return if c < 0 { Err(Stop::Conflict) } else { Ok(()) };
        }
        let (shortest, relaxations) = self.shortest(g, v, u);
        if let Some(d) = shortest
            && d + c < 0
        {
            return Err(Stop::Conflict);
        }
        let e = u32::try_from(self.edges.len()).unwrap_or(NONE);
        let next_out = self.nodes[u as usize].out_head[g];
        let next_in = self.nodes[v as usize].in_head[g];
        #[allow(clippy::cast_possible_truncation)]
        self.edges.push(Edge { from: u, to: v, c, graph: g as u8, next_out, next_in });
        self.nodes[u as usize].out_head[g] = e;
        self.nodes[v as usize].in_head[g] = e;
        self.trail.push(Undo::Edge);
        self.enqueue_class(u);
        self.enqueue_class(v);
        self.charge(relaxations)
    }

    /// The length of a shortest path from `src` to `dst` in graph `g`, which has no
    /// negative cycle, and the number of relaxations spent.
    fn shortest(&mut self, g: usize, src: u32, dst: u32) -> (Option<i128>, u32) {
        let n = self.nodes.len();
        if self.dist.len() < n {
            self.dist.resize(n, i128::MAX);
            self.in_spfa.resize(n, false);
        }
        self.dist[src as usize] = 0;
        self.touched.push(src);
        self.spfa.push_back(src);
        self.in_spfa[src as usize] = true;
        let mut relaxations = 0u32;
        while let Some(x) = self.spfa.pop_front() {
            self.in_spfa[x as usize] = false;
            let dx = self.dist[x as usize];
            let mut e = self.nodes[x as usize].out_head[g];
            while e != NONE {
                relaxations = relaxations.saturating_add(1);
                let edge = self.edges[e as usize];
                let y = edge.to as usize;
                let dy = dx + edge.c;
                if dy < self.dist[y] {
                    if self.dist[y] == i128::MAX {
                        self.touched.push(edge.to);
                    }
                    self.dist[y] = dy;
                    if !self.in_spfa[y] {
                        self.in_spfa[y] = true;
                        self.spfa.push_back(edge.to);
                    }
                }
                e = edge.next_out;
            }
        }
        let d = self.dist[dst as usize];
        for &t in &self.touched {
            self.dist[t as usize] = i128::MAX;
            self.in_spfa[t as usize] = false;
        }
        self.touched.clear();
        ((d != i128::MAX).then_some(d), relaxations)
    }

    // Visiting a node.

    fn visit(&mut self, n: u32) -> Step {
        let node = self.nodes[n as usize];
        let op = node.op;
        let nargs = node.args_len as usize;
        let mut arg_doms = [Dom::full(1); 2];
        if nargs > 0 && nargs <= 2 {
            for (i, d) in arg_doms.iter_mut().enumerate().take(nargs) {
                *d = self.dom_of(self.arg(n, i));
            }
        }
        if op.is_interpreted() && (1..=2).contains(&nargs) {
            self.forward(n, &arg_doms[..nargs])?;
        }
        let d = self.dom_of(n);
        // Backward and reactions of booleans.
        match op {
            Op::Eq => {
                if let Some(v) = d.singleton() {
                    let [a, b] = [self.arg(n, 0), self.arg(n, 1)];
                    if v == 1 {
                        self.pending.push((a, b));
                    } else {
                        self.add_diseq(a, b)?;
                    }
                }
            }
            Op::Ult | Op::Ule | Op::Slt | Op::Sle => {
                if let Some(v) = d.singleton() {
                    for i in 0..2 {
                        if let Some(x) = backward(op, &d, &arg_doms, i) {
                            self.refine(self.arg(n, i), &x)?;
                        }
                    }
                    if self.set_flag(n, FLAG_COMPARISON) {
                        let [a, b] = [self.arg(n, 0), self.arg(n, 1)];
                        let g = if matches!(op, Op::Ult | Op::Ule) { UNSIGNED } else { SIGNED };
                        let strict = matches!(op, Op::Ult | Op::Slt);
                        if v == 1 {
                            // a - b <= 0 or -1: an edge from b to a.
                            self.add_edge(g, b, a, -i128::from(strict))?;
                        } else {
                            // b <= a, or b < a.
                            self.add_edge(g, a, b, -i128::from(!strict))?;
                        }
                    }
                }
            }
            Op::Not => {
                if let Some(v) = d.singleton() {
                    self.refine(self.arg(n, 0), &Dom::konst(1, 1 - v))?;
                }
            }
            Op::And | Op::Or => {
                if let Some(v) = d.singleton() {
                    // The value that settles the connective: false for And, true for Or.
                    let settling = u64::from(op == Op::Or);
                    let [a, b] = [self.arg(n, 0), self.arg(n, 1)];
                    if v == settling {
                        let other = 1 - settling;
                        if self.dom_of(a).singleton() == Some(other) {
                            self.refine(b, &Dom::konst(1, settling))?;
                        } else if self.dom_of(b).singleton() == Some(other) {
                            self.refine(a, &Dom::konst(1, settling))?;
                        }
                    } else {
                        self.refine(a, &Dom::konst(1, v))?;
                        self.refine(b, &Dom::konst(1, v))?;
                    }
                }
            }
            Op::Add
            | Op::Sub
            | Op::Neg
            | Op::BitNot
            | Op::BitXor
            | Op::BitAnd
            | Op::BitOr
            | Op::ZExt(_)
            | Op::SExt(_)
            | Op::Trunc(_) => {
                for i in 0..nargs.min(2) {
                    if let Some(x) = backward(op, &d, &arg_doms[..nargs], i) {
                        self.refine(self.arg(n, i), &x)?;
                    }
                }
                if op == Op::Add {
                    self.link(n)?;
                }
            }
            _ => {}
        }
        self.separate(n)?;
        self.move_bounds(n)
    }

    /// The value of an interpreted node from its arguments' domains.
    fn forward(&mut self, n: u32, arg_doms: &[Dom]) -> Step {
        let node = self.nodes[n as usize];
        let op = node.op;
        let w = width(node.sort);
        if op == Op::Eq {
            let [a, b] = [self.arg(n, 0), self.arg(n, 1)];
            if self.find(a) == self.find(b) {
                self.refine(n, &Dom::konst(1, 1))?;
            } else if disjoint(&arg_doms[0], &arg_doms[1]) || self.has_diseq(a, b) {
                self.refine(n, &Dom::konst(1, 0))?;
            }
            return Ok(());
        }
        // Known arguments give the exact value; otherwise the transfer function.
        let known: Option<Vec<u64>> = arg_doms.iter().map(Dom::singleton).collect();
        let d = match known {
            Some(values) => {
                let arg_sort = self.nodes[self.arg(n, 0) as usize].sort;
                let y = values.get(1).copied().unwrap_or(0);
                Dom::konst(w, apply(op, node.sort, arg_sort, values[0], y))
            }
            None => transfer(op, w, arg_doms),
        };
        self.refine(n, &d)
    }

    /// Links `x + k` to `x` in the difference graphs where the sum cannot wrap.
    fn link(&mut self, n: u32) -> Step {
        let [x, k] = [self.arg(n, 0), self.arg(n, 1)];
        let Op::Const(sort, kv) = self.nodes[k as usize].op else { return Ok(()) };
        let w = width(sort);
        let ks = i128::from(signed(kv, u32::from(w)));
        let dx = self.dom_of(x);
        let wm = i128::from(crate::term::mask(u32::from(w)));
        let h = 1i128 << (w - 1);
        let no_wrap = [
            if ks >= 0 { i128::from(dx.umax) + ks <= wm } else { i128::from(dx.umin) + ks >= 0 },
            i128::from(dx.smin) + ks >= -h && i128::from(dx.smax) + ks < h,
        ];
        for (g, flag) in [(UNSIGNED, FLAG_LINK_UNSIGNED), (SIGNED, FLAG_LINK_SIGNED)] {
            if no_wrap[g]
                && (self.has_edges(self.find(x), g) || self.has_edges(self.find(n), g))
                && self.set_flag(n, flag)
            {
                self.add_edge(g, x, n, ks)?;
                self.add_edge(g, n, x, -ks)?;
            }
        }
        Ok(())
    }

    /// A known value is not the value of a class it must differ from.
    fn separate(&mut self, n: u32) -> Step {
        let r = self.find(n);
        let Some(c) = self.doms[r as usize].singleton() else { return Ok(()) };
        tx0_budget::step(u32::try_from(self.diseqs.len()).unwrap_or(u32::MAX));
        for i in 0..self.diseqs.len() {
            let (x, y) = self.diseqs[i];
            let other = if self.find(x) == r {
                y
            } else if self.find(y) == r {
                x
            } else {
                continue;
            };
            let d = self.dom_of(other);
            let w = d.w;
            let cs = signed(c, u32::from(w));
            if d.singleton() == Some(c) {
                return Err(Stop::Conflict);
            }
            if d.umin == c {
                self.refine(other, &Dom::unsigned(w, c + 1, d.umax))?;
            } else if d.umax == c {
                self.refine(other, &Dom::unsigned(w, d.umin, c - 1))?;
            }
            let d = self.dom_of(other);
            if d.smin == cs {
                self.refine(other, &Dom::signed_range(w, cs + 1, d.smax))?;
            } else if d.smax == cs {
                self.refine(other, &Dom::signed_range(w, d.smin, cs - 1))?;
            }
        }
        Ok(())
    }

    /// Moves bounds along the difference edges at `n`.
    fn move_bounds(&mut self, n: u32) -> Step {
        for g in [UNSIGNED, SIGNED] {
            let mut e = self.nodes[n as usize].out_head[g];
            while e != NONE {
                self.step()?;
                let edge = self.edges[e as usize];
                // value(to) <= value(n) + c.
                let d = self.dom_of(n);
                let upper = if g == UNSIGNED { i128::from(d.umax) } else { i128::from(d.smax) };
                self.bound(edge.to, g, None, Some(upper + edge.c))?;
                e = edge.next_out;
            }
            let mut e = self.nodes[n as usize].in_head[g];
            while e != NONE {
                self.step()?;
                let edge = self.edges[e as usize];
                // value(n) <= value(from) + c, so value(from) >= value(n) - c.
                let d = self.dom_of(n);
                let lower = if g == UNSIGNED { i128::from(d.umin) } else { i128::from(d.smin) };
                self.bound(edge.from, g, Some(lower - edge.c), None)?;
                e = edge.next_in;
            }
        }
        Ok(())
    }

    /// Refines `n` to values between `lo` and `hi` in reading `g`.
    fn bound(&mut self, n: u32, g: usize, lo: Option<i128>, hi: Option<i128>) -> Step {
        let d = self.dom_of(n);
        let w = d.w;
        let (min, max) = if g == UNSIGNED {
            (0, i128::from(crate::term::mask(u32::from(w))))
        } else {
            let h = 1i128 << (w - 1);
            (-h, h - 1)
        };
        let lo = lo.unwrap_or(min).max(min);
        let hi = hi.unwrap_or(max).min(max);
        if lo > hi {
            return Err(Stop::Conflict);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let r = if g == UNSIGNED {
            Dom::unsigned(w, lo as u64, hi as u64)
        } else {
            Dom::signed_range(w, lo as i64, hi as i64)
        };
        self.refine(n, &r)
    }

    // Undo.

    fn undo_to(&mut self, mark: usize) {
        while self.trail.len() > mark {
            let Some(u) = self.trail.pop() else { break };
            match u {
                Undo::Register(t) => {
                    let node = self.nodes.pop().expect("registered node");
                    let n = self.nodes.len() as u32;
                    if self.connectives.last() == Some(&n) {
                        self.connectives.pop();
                    }
                    self.doms.pop();
                    for i in (0..node.args_len as usize).rev() {
                        let a = self.args[node.args_start as usize + i];
                        let (_, next) = self.uses.pop().expect("use entry");
                        self.nodes[a as usize].use_head = next;
                    }
                    self.args.truncate(node.args_start as usize);
                    self.node_of[t as usize] = NONE;
                }
                Undo::Alias(t) => self.node_of[t as usize] = NONE,
                Undo::Union { child } => {
                    let parent = self.nodes[child as usize].parent;
                    self.nodes[parent as usize].size -= self.nodes[child as usize].size;
                    self.nodes[child as usize].parent = child;
                    let (cn, pn) = (self.nodes[child as usize].next, self.nodes[parent as usize].next);
                    self.nodes[child as usize].next = pn;
                    self.nodes[parent as usize].next = cn;
                }
                Undo::Dom { node, old } => self.doms[node as usize] = old,
                Undo::Sig { key, old } => match old {
                    Some(o) => {
                        self.sigs.insert(key, o);
                    }
                    None => {
                        self.sigs.remove(&key);
                    }
                },
                Undo::Value { key, old } => match old {
                    Some(o) => {
                        self.values.insert(key, o);
                    }
                    None => {
                        self.values.remove(&key);
                    }
                },
                Undo::Diseq => {
                    self.diseqs.pop();
                }
                Undo::Edge => {
                    let edge = self.edges.pop().expect("edge");
                    let g = edge.graph as usize;
                    self.nodes[edge.from as usize].out_head[g] = edge.next_out;
                    self.nodes[edge.to as usize].in_head[g] = edge.next_in;
                }
                Undo::Flag { node, flag } => self.nodes[node as usize].flags &= !flag,
            }
        }
    }

    // Model.

    pub(super) fn charge(&mut self, n: u32) -> Step {
        self.steps = self.steps.saturating_add(n);
        if self.steps > self.limit { Err(Stop::Budget) } else { Ok(()) }
    }

    pub(super) fn model_from(&self, values: &[u64]) -> Model {
        let mut out: Vec<(TermId, u64)> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.term != NONE)
            .map(|(i, node)| (TermId::from_raw(node.term), values[self.find(i as u32) as usize]))
            .collect();
        out.sort_unstable_by_key(|&(t, _)| t);
        Model { values: out }
    }
}
