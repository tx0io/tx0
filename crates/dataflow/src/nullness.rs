//! Nullness, path-sensitive up to a few paths.
//!
//! A state is a set of at most [`MAX_DISJUNCTS`] disjuncts, each the facts that hold on
//! some of the paths to a point: that a value is null or not, or that a condition is true
//! or false. Facts come from definitions (a null constant, an allocation), from branch
//! conditions (`p == nil`), from dereferences (after `p.f` succeeds, `p` is not null) and
//! from the arguments that edges pass to block parameters. Keeping paths apart is what
//! tells `if c { p = nil }; ...; if !c { use(p) }` from a real problem. When paths meet
//! and there are more disjuncts than allowed, they are merged in a fixed order, keeping
//! the facts they share; a block visited too often keeps a single disjunct.
//!
//! A value without a fact is unknown, and unknown is never a reason to report anything.

use tx0_ir::{BlockId, Body, Constant, EdgeKind, Inst, OpKind, Place, Terminator, ValueId};

use crate::solver::{Analysis, Direction, Lattice, Limits, Results, solve};

/// The most disjuncts a state keeps.
pub const MAX_DISJUNCTS: usize = 4;

/// How deep conditions are looked through, as in `!(p == nil)`.
const MAX_CONDITION_DEPTH: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fact {
    Null,
    NonNull,
    True,
    False,
}

/// The facts that hold together on some paths, sorted by value.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Disjunct(Vec<(ValueId, Fact)>);

impl Disjunct {
    #[must_use]
    pub fn get(&self, value: ValueId) -> Option<Fact> {
        self.0.binary_search_by_key(&value, |&(v, _)| v).ok().map(|i| self.0[i].1)
    }

    fn set(&mut self, value: ValueId, fact: Fact) {
        match self.0.binary_search_by_key(&value, |&(v, _)| v) {
            Ok(i) => self.0[i].1 = fact,
            Err(i) => self.0.insert(i, (value, fact)),
        }
    }

    fn remove(&mut self, value: ValueId) {
        if let Ok(i) = self.0.binary_search_by_key(&value, |&(v, _)| v) {
            self.0.remove(i);
        }
    }

    /// The facts both disjuncts have.
    fn common(&self, other: &Self) -> Self {
        Self(self.0.iter().filter(|(v, f)| other.get(*v) == Some(*f)).copied().collect())
    }

    /// Whether every fact of `self` is in `other`, so that `self` covers more paths.
    fn subsumes(&self, other: &Self) -> bool {
        self.0.iter().all(|(v, f)| other.get(*v) == Some(*f))
    }
}

/// The disjuncts at a point; none means the point is not reached.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct NullState {
    disjuncts: Vec<Disjunct>,
}

impl NullState {
    #[must_use]
    pub fn disjuncts(&self) -> &[Disjunct] {
        &self.disjuncts
    }

    #[must_use]
    pub fn is_reached(&self) -> bool {
        !self.disjuncts.is_empty()
    }

    /// Sorts, removes disjuncts covered by others, and merges down to the limit.
    fn normalize(&mut self) {
        let d = &mut self.disjuncts;
        d.sort();
        d.dedup();
        let mut i = 0;
        while i < d.len() {
            if (0..d.len()).any(|j| j != i && d[j].subsumes(&d[i])) {
                d.remove(i);
            } else {
                i += 1;
            }
        }
        if d.len() > MAX_DISJUNCTS {
            let last = d.pop().unwrap_or_default();
            let merged = d.pop().unwrap_or_default().common(&last);
            d.push(merged);
            self.normalize();
        }
    }
}

impl Lattice for NullState {
    fn join(&mut self, other: &Self) -> bool {
        let before = self.clone();
        self.disjuncts.extend(other.disjuncts.iter().cloned());
        self.normalize();
        *self != before
    }

    fn widen(&mut self, other: &Self) -> bool {
        let before = self.clone();
        let mut all = self.disjuncts.iter().chain(&other.disjuncts);
        if let Some(first) = all.next() {
            let merged = all.fold(first.clone(), |acc, d| acc.common(d));
            self.disjuncts = vec![merged];
        }
        *self != before
    }
}

/// What is known of a value at a point, over all disjuncts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Nullness {
    /// Null on every path.
    Null,
    NonNull,
    /// Null on some paths, not null on others.
    MaybeNull,
    Unknown,
}

/// The nullness analysis.
#[derive(Debug, Default)]
pub struct NullAnalysis;

/// What a value is by its definition alone.
fn defined(body: &Body, value: ValueId) -> Option<Fact> {
    match body.def_inst(value)? {
        Inst::Const { value: constant, .. } => match constant {
            Constant::Null => Some(Fact::Null),
            Constant::Bool(true) => Some(Fact::True),
            Constant::Bool(false) => Some(Fact::False),
            Constant::Undef | Constant::Zero => None,
            Constant::Int(_) | Constant::Number(_) | Constant::Str(_) | Constant::Func(_) => {
                Some(Fact::NonNull)
            }
        },
        Inst::Alloc { .. } | Inst::MakeClosure { .. } => Some(Fact::NonNull),
        _ => None,
    }
}

/// The fact about a value in a disjunct: recorded, implied by its definition, or
/// computed from a comparison with null.
fn fact(body: &Body, d: &Disjunct, value: ValueId, depth: u32) -> Option<Fact> {
    if let Some(fact) = d.get(value).or_else(|| defined(body, value)) {
        return Some(fact);
    }
    if depth >= MAX_CONDITION_DEPTH {
        return None;
    }
    match body.def_inst(value)? {
        Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. } if args.len() == 2 => {
            let (a, b) = (fact(body, d, args[0], depth + 1)?, fact(body, d, args[1], depth + 1)?);
            let equal = match (a, b) {
                (Fact::Null, Fact::Null) => true,
                (Fact::Null, Fact::NonNull) | (Fact::NonNull, Fact::Null) => false,
                _ => return None,
            };
            Some(if equal == (*op == OpKind::Eq) { Fact::True } else { Fact::False })
        }
        Inst::Op { op: OpKind::Not, args, .. } if args.len() == 1 => match fact(body, d, args[0], depth + 1)?
        {
            Fact::True => Some(Fact::False),
            Fact::False => Some(Fact::True),
            _ => None,
        },
        _ => None,
    }
}

/// Assumes that a value is null, or not. Returns whether that can hold.
fn assume_null(body: &Body, d: &mut Disjunct, value: ValueId, null: bool) -> bool {
    match fact(body, d, value, 0) {
        Some(Fact::Null) => null,
        Some(Fact::NonNull) => !null,
        _ => {
            d.set(value, if null { Fact::Null } else { Fact::NonNull });
            true
        }
    }
}

/// Assumes that a condition is true, or false. Returns whether that can hold.
fn assume(body: &Body, d: &mut Disjunct, cond: ValueId, truth: bool, depth: u32) -> bool {
    match fact(body, d, cond, 0) {
        Some(Fact::True) => return truth,
        Some(Fact::False) => return !truth,
        _ => {}
    }
    if depth < MAX_CONDITION_DEPTH {
        match body.def_inst(cond) {
            Some(Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. }) if args.len() == 2 => {
                let equal = (*op == OpKind::Eq) == truth;
                let (a, b) = (args[0], args[1]);
                let other = if fact(body, d, a, 0) == Some(Fact::Null) {
                    Some(b)
                } else if fact(body, d, b, 0) == Some(Fact::Null) {
                    Some(a)
                } else {
                    None
                };
                if let Some(other) = other
                    && !assume_null(body, d, other, equal)
                {
                    return false;
                }
            }
            Some(Inst::Op { op: OpKind::Not, args, .. })
                if args.len() == 1 && !assume(body, d, args[0], !truth, depth + 1) =>
            {
                return false;
            }
            _ => {}
        }
    }
    d.set(cond, if truth { Fact::True } else { Fact::False });
    true
}

/// The value an instruction requires to be not null, if any. Writing an element needs
/// the collection, reading one does not: a Go map read on nil is allowed.
fn dereferenced(inst: &Inst) -> Option<ValueId> {
    match inst {
        Inst::Load { place, .. } => place.dereferenced(),
        Inst::Store { place, .. } => match *place {
            Place::Index { base, .. } | Place::Dynamic { base, .. } => Some(base),
            _ => place.dereferenced(),
        },
        _ => None,
    }
}

/// Applies an instruction to a disjunct. Returns `false` if the disjunct cannot continue
/// past it, because it dereferences null.
fn step(body: &Body, d: &mut Disjunct, inst: &Inst) -> bool {
    if let Some(base) = dereferenced(inst)
        && !assume_null(body, d, base, false)
    {
        return false;
    }
    if let Some(dst) = inst.def() {
        // A definition in a loop makes facts from the previous iteration stale.
        d.remove(dst);
    }
    true
}

impl Analysis for NullAnalysis {
    type State = NullState;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> NullState {
        NullState::default()
    }

    fn boundary(&self, _: &Body) -> NullState {
        NullState { disjuncts: vec![Disjunct::default()] }
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut NullState) {
        let block = body.block(block);
        state.disjuncts.retain_mut(|d| {
            for inst in &block.insts {
                if !step(body, d, inst) {
                    return false;
                }
            }
            if let Terminator::Call { call, .. } = &block.term {
                for &dst in &call.dsts {
                    d.remove(dst);
                }
            }
            true
        });
        state.normalize();
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &NullState) -> Option<NullState> {
        let term = &body.block(from).term;
        let (target, kind) = term.edges().nth(edge)?;
        let params = &body.block(target.block).params;
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = NullState::default();
        for d in &state.disjuncts {
            let mut d = d.clone();
            let feasible = match term {
                Terminator::Branch { cond, .. } => assume(body, &mut d, *cond, edge == 0, 0),
                Terminator::Switch { on, arms, .. } => match arms.get(edge) {
                    Some((Constant::Null, _)) => assume_null(body, &mut d, *on, true),
                    Some((Constant::Bool(b), _)) => assume(body, &mut d, *on, *b, 0),
                    None if arms.iter().any(|(c, _)| *c == Constant::Null) => {
                        assume_null(body, &mut d, *on, false)
                    }
                    Some(_) | None => true,
                },
                _ => true,
            };
            if !feasible {
                continue;
            }
            let passed: Vec<Option<Fact>> = target.args.iter().map(|&a| fact(body, &d, a, 0)).collect();
            for &param in params {
                d.remove(param);
            }
            for (i, passed) in passed.into_iter().enumerate() {
                if let Some(fact) = passed {
                    d.set(params[i + offset], fact);
                }
            }
            if let Terminator::Call { call, .. } = term {
                for &dst in &call.dsts {
                    d.remove(dst);
                }
            }
            out.disjuncts.push(d);
        }
        if out.disjuncts.is_empty() {
            return None;
        }
        out.normalize();
        Some(out)
    }
}

/// A dereference of a value that is null on some path to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NullDeref {
    pub block: BlockId,
    /// The instruction that dereferences.
    pub inst: usize,
    pub value: ValueId,
    /// Null on every path that reaches the instruction, not only on some.
    pub always: bool,
}

/// The nullness facts of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Nullnesses {
    pub results: Results<NullState>,
    /// Dereferences of values that are null on some path, in block and instruction order.
    pub derefs: Vec<NullDeref>,
}

impl Nullnesses {
    /// What is known of a value at the end of a block.
    #[must_use]
    pub fn at_end(&self, body: &Body, block: BlockId, value: ValueId) -> Nullness {
        let state = &self.results.end[block.index()];
        if !self.results.complete || !state.is_reached() {
            return Nullness::Unknown;
        }
        let facts: Vec<Option<Fact>> = state.disjuncts.iter().map(|d| fact(body, d, value, 0)).collect();
        if facts.iter().all(|f| *f == Some(Fact::Null)) {
            Nullness::Null
        } else if facts.iter().all(|f| *f == Some(Fact::NonNull)) {
            Nullness::NonNull
        } else if facts.contains(&Some(Fact::Null)) {
            Nullness::MaybeNull
        } else {
            Nullness::Unknown
        }
    }
}

/// Computes nullness for a body and lists the dereferences of values that may be null.
/// If the solver does not finish within its limits, no dereference is listed.
#[must_use]
pub fn nullness(body: &Body, limits: Limits) -> Nullnesses {
    let results = solve(&NullAnalysis, body, limits);
    let mut derefs = Vec::new();
    if results.complete {
        for id in body.block_ids() {
            let mut disjuncts = results.start[id.index()].disjuncts.clone();
            for (i, inst) in body.block(id).insts.iter().enumerate() {
                if disjuncts.is_empty() {
                    break;
                }
                if let Some(base) = dereferenced(inst) {
                    let nulls =
                        disjuncts.iter().filter(|d| fact(body, d, base, 0) == Some(Fact::Null)).count();
                    if nulls > 0 {
                        derefs.push(NullDeref {
                            block: id,
                            inst: i,
                            value: base,
                            always: nulls == disjuncts.len(),
                        });
                    }
                }
                disjuncts.retain_mut(|d| step(body, d, inst));
            }
        }
    }
    Nullnesses { results, derefs }
}
