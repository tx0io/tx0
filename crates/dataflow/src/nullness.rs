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
//!
//! The lattice and the rules for conditions are shared: a null fact may carry where the
//! null comes from (the `O` of [`Fact`]), the disjunct limit is a parameter of
//! [`NullState`], and [`NullRules`] says what definitions mean and how tests read facts.
//! [`NullAnalysis`] is the plain intraprocedural analysis on top of them.

use std::fmt::Debug;
use std::hash::Hash;

use tx0_ir::{BlockId, Body, Constant, EdgeKind, Inst, OpKind, Place, Pooled, Terminator, ValueId};

use crate::graph::PassedTo;

use crate::solver::{Analysis, Direction, Lattice, Limits, Results, solve};

pub use tx0_summary::Nullness;

/// The most disjuncts a state of [`NullAnalysis`] keeps.
pub const MAX_DISJUNCTS: usize = 4;

/// How deep conditions are looked through, as in `!(p == nil)`.
const MAX_CONDITION_DEPTH: u32 = 4;

/// What holds of a value on the paths of a disjunct. A null may carry where it comes
/// from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fact<O = ()> {
    Null(O),
    NonNull,
    True,
    False,
}

impl<O> Fact<O> {
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null(_))
    }
}

/// The facts that hold together on some paths, sorted by value.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Disjunct<O = ()>(Vec<(ValueId, Fact<O>)>);

impl<O> Default for Disjunct<O> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<O: Copy + Eq> Disjunct<O> {
    #[must_use]
    pub fn get(&self, value: ValueId) -> Option<Fact<O>> {
        self.0.binary_search_by_key(&value, |&(v, _)| v).ok().map(|i| self.0[i].1)
    }

    pub fn set(&mut self, value: ValueId, fact: Fact<O>) {
        match self.0.binary_search_by_key(&value, |&(v, _)| v) {
            Ok(i) => self.0[i].1 = fact,
            Err(i) => self.0.insert(i, (value, fact)),
        }
    }

    pub fn remove(&mut self, value: ValueId) {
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

    /// The facts, sorted by value.
    #[must_use]
    pub fn facts(&self) -> &[(ValueId, Fact<O>)] {
        &self.0
    }
}

/// The disjuncts at a point, at most `MAX`; none means the point is not reached.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct NullState<O = (), const MAX: usize = MAX_DISJUNCTS> {
    disjuncts: Vec<Disjunct<O>>,
}

impl<O, const MAX: usize> Default for NullState<O, MAX> {
    fn default() -> Self {
        Self { disjuncts: Vec::new() }
    }
}

impl<O: Copy + Ord, const MAX: usize> NullState<O, MAX> {
    /// The state of a point reached with nothing known.
    #[must_use]
    pub fn reached() -> Self {
        Self { disjuncts: vec![Disjunct::default()] }
    }

    /// A state of these disjuncts, normalized.
    #[must_use]
    pub fn of(disjuncts: Vec<Disjunct<O>>) -> Self {
        let mut s = Self { disjuncts };
        s.normalize();
        s
    }

    #[must_use]
    pub fn disjuncts(&self) -> &[Disjunct<O>] {
        &self.disjuncts
    }

    /// Takes the disjuncts out, leaving the state unreached.
    pub fn take(&mut self) -> Vec<Disjunct<O>> {
        std::mem::take(&mut self.disjuncts)
    }

    #[must_use]
    pub fn is_reached(&self) -> bool {
        !self.disjuncts.is_empty()
    }

    /// Sorts, removes disjuncts covered by others, and merges down to the limit.
    pub fn normalize(&mut self) {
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
        if d.len() > MAX {
            let last = d.pop().unwrap_or_default();
            let merged = d.pop().unwrap_or_default().common(&last);
            d.push(merged);
            self.normalize();
        }
    }
}

impl<O: Copy + Ord + Hash + Debug, const MAX: usize> Lattice for NullState<O, MAX> {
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

/// What a test learns from a fact about the value it tests for truth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Truth {
    /// The test goes this way.
    Is(bool),
    /// The test may go either way, and the fact stays as it is.
    Either,
    /// Nothing is known.
    Unknown,
}

/// What facts mean in a language: what definitions give, and how comparisons, negation
/// and tests for truth read facts. The defaults are those of languages without truthiness,
/// in which only booleans are tested and `!` applies only to them.
pub trait NullRules {
    /// Where a null comes from, carried by [`Fact::Null`].
    type Origin: Copy + Ord + Hash + Debug;

    /// What a value is by its definition alone.
    fn defined(&self, body: &Body, value: ValueId) -> Option<Fact<Self::Origin>>;

    /// The origin of a null that a test assumes, as on the null side of `p == nil`.
    fn tested(&self) -> Self::Origin;

    /// Whether two values with these facts are equal, if that is known.
    fn equal(&self, a: Fact<Self::Origin>, b: Fact<Self::Origin>) -> Option<bool> {
        match (a, b) {
            (Fact::Null(_), Fact::Null(_)) => Some(true),
            (Fact::Null(_), Fact::NonNull) | (Fact::NonNull, Fact::Null(_)) => Some(false),
            _ => None,
        }
    }

    /// The fact of `!v` where `v` has this fact.
    fn not(&self, fact: Fact<Self::Origin>) -> Option<Fact<Self::Origin>> {
        match fact {
            Fact::True => Some(Fact::False),
            Fact::False => Some(Fact::True),
            _ => None,
        }
    }

    /// What testing a value with this fact for truth gives.
    fn truth(&self, fact: Fact<Self::Origin>) -> Truth {
        match fact {
            Fact::True => Truth::Is(true),
            Fact::False => Truth::Is(false),
            _ => Truth::Unknown,
        }
    }

    /// Whether a value with this fact is null, if that is known.
    fn is_null(&self, fact: Fact<Self::Origin>) -> Option<bool> {
        match fact {
            Fact::Null(_) => Some(true),
            Fact::NonNull => Some(false),
            _ => None,
        }
    }
}

/// The fact about a value in a disjunct: recorded, implied by its definition, or
/// computed from a comparison with null or a negation.
pub fn fact<R: NullRules + ?Sized>(
    rules: &R,
    body: &Body,
    d: &Disjunct<R::Origin>,
    value: ValueId,
    depth: u32,
) -> Option<Fact<R::Origin>> {
    if let Some(fact) = d.get(value).or_else(|| rules.defined(body, value)) {
        return Some(fact);
    }
    if depth >= MAX_CONDITION_DEPTH {
        return None;
    }
    match body.def_inst(value)? {
        Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. } if args.len() == 2 => {
            let args = body.list(*args);
            let a = fact(rules, body, d, args[0], depth + 1)?;
            let b = fact(rules, body, d, args[1], depth + 1)?;
            let equal = rules.equal(a, b)?;
            Some(if equal == (*op == OpKind::Eq) { Fact::True } else { Fact::False })
        }
        Inst::Op { op: OpKind::Not, args, .. } if args.len() == 1 => {
            rules.not(fact(rules, body, d, body.list(*args)[0], depth + 1)?)
        }
        _ => None,
    }
}

/// Assumes that a value is null, or not. Returns whether that can hold.
pub fn assume_null<R: NullRules + ?Sized>(
    rules: &R,
    body: &Body,
    d: &mut Disjunct<R::Origin>,
    value: ValueId,
    null: bool,
) -> bool {
    if let Some(is) = fact(rules, body, d, value, 0).and_then(|f| rules.is_null(f)) {
        return is == null;
    }
    d.set(value, if null { Fact::Null(rules.tested()) } else { Fact::NonNull });
    true
}

/// Assumes that a condition is true, or false. Returns whether that can hold.
pub fn assume<R: NullRules + ?Sized>(
    rules: &R,
    body: &Body,
    d: &mut Disjunct<R::Origin>,
    cond: ValueId,
    truth: bool,
    depth: u32,
) -> bool {
    if let Some(f) = fact(rules, body, d, cond, 0) {
        match rules.truth(f) {
            Truth::Is(t) => return t == truth,
            Truth::Either => return true,
            Truth::Unknown => {}
        }
    }
    if depth < MAX_CONDITION_DEPTH {
        match body.def_inst(cond) {
            Some(Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. }) if args.len() == 2 => {
                let equal = (*op == OpKind::Eq) == truth;
                let (a, b) = (body.list(*args)[0], body.list(*args)[1]);
                let null = |v| fact(rules, body, d, v, 0).is_some_and(|f| f.is_null());
                let other = if null(a) {
                    Some(b)
                } else if null(b) {
                    Some(a)
                } else {
                    None
                };
                if let Some(other) = other
                    && !assume_null(rules, body, d, other, equal)
                {
                    return false;
                }
            }
            Some(Inst::Op { op: OpKind::Not, args, .. })
                if args.len() == 1 && !assume(rules, body, d, body.list(*args)[0], !truth, depth + 1) =>
            {
                return false;
            }
            _ => {}
        }
    }
    d.set(cond, if truth { Fact::True } else { Fact::False });
    true
}

/// Assumes what taking edge `edge` of a branch or switch requires. Returns whether the
/// edge can be taken with the facts of the disjunct.
pub fn take_edge<R: NullRules + ?Sized>(
    rules: &R,
    body: &Body,
    term: &Terminator<Pooled>,
    edge: usize,
    d: &mut Disjunct<R::Origin>,
) -> bool {
    match term {
        Terminator::Branch { cond, .. } => assume(rules, body, d, *cond, edge == 0, 0),
        Terminator::Switch { on, arms, .. } => match arms.get(edge) {
            Some((Constant::Null, _)) => assume_null(rules, body, d, *on, true),
            Some((Constant::Bool(b), _)) => assume(rules, body, d, *on, *b, 0),
            None if arms.iter().any(|(c, _)| *c == Constant::Null) => assume_null(rules, body, d, *on, false),
            Some(_) | None => true,
        },
        _ => true,
    }
}

/// Moves the facts of the arguments an edge passes to the parameters of its target
/// block. `offset` is 1 on an unwind edge, whose first parameter is the exception.
pub fn pass_arguments<R: NullRules + ?Sized>(
    rules: &R,
    body: &Body,
    args: &[ValueId],
    params: &[ValueId],
    offset: usize,
    d: &mut Disjunct<R::Origin>,
) {
    let passed: Vec<Option<Fact<R::Origin>>> = args.iter().map(|&a| fact(rules, body, d, a, 0)).collect();
    for &param in params {
        d.remove(param);
    }
    for (i, passed) in passed.into_iter().enumerate() {
        if let (Some(fact), Some(&param)) = (passed, params.get(i + offset)) {
            d.set(param, fact);
        }
    }
}

/// The meaning of constants and allocations in every language: what [`NullAnalysis`]
/// uses, and what richer rules start from.
#[must_use]
pub fn defined<O>(body: &Body, value: ValueId, null: O) -> Option<Fact<O>> {
    match body.def_inst(value)? {
        Inst::Const { value: constant, .. } => match constant {
            Constant::Null => Some(Fact::Null(null)),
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

/// The nullness analysis.
#[derive(Debug, Default)]
pub struct NullAnalysis;

impl NullRules for NullAnalysis {
    type Origin = ();

    fn defined(&self, body: &Body, value: ValueId) -> Option<Fact> {
        defined(body, value, ())
    }

    fn tested(&self) {}
}

/// The value an instruction requires to be not null, if any. Writing an element needs
/// the collection, reading one does not: a Go map read on nil is allowed.
fn dereferenced(body: &Body, inst: &Inst<Pooled>) -> Option<ValueId> {
    match inst {
        Inst::Load { place, .. } => body.place(*place).dereferenced(),
        Inst::Store { place, .. } => match *body.place(*place) {
            Place::Index { base, .. } | Place::Dynamic { base, .. } => Some(base),
            ref place => place.dereferenced(),
        },
        _ => None,
    }
}

/// Applies an instruction to a disjunct. Returns `false` if the disjunct cannot continue
/// past it, because it dereferences null.
fn step(body: &Body, d: &mut Disjunct, inst: &Inst<Pooled>) -> bool {
    if let Some(base) = dereferenced(body, inst)
        && !assume_null(&NullAnalysis, body, d, base, false)
    {
        return false;
    }
    // A definition in a loop makes facts from the previous iteration stale.
    for &dst in body.defs(inst) {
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
        NullState::reached()
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut NullState) {
        let insts = body.insts_of(block);
        let block = body.block(block);
        state.disjuncts.retain_mut(|d| {
            for inst in insts {
                if !step(body, d, inst) {
                    return false;
                }
            }
            if let Terminator::Call { call, .. } = &block.term {
                for &dst in body.list(call.dsts) {
                    d.remove(dst);
                }
            }
            true
        });
        state.normalize();
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &NullState) -> Option<NullState> {
        let term = &body.block(from).term;
        let (target, kind) = term.edge(edge)?;
        let params = body.params_of(target.block);
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = NullState::default();
        for d in &state.disjuncts {
            let mut d = d.clone();
            if !take_edge(self, body, term, edge, &mut d) {
                continue;
            }
            pass_arguments(self, body, body.list(target.args), params, offset, &mut d);
            if let Terminator::Call { call, .. } = term {
                for &dst in body.list(call.dsts) {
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
        let facts: Vec<Option<Fact>> =
            state.disjuncts.iter().map(|d| fact(&NullAnalysis, body, d, value, 0)).collect();
        if facts.iter().all(|f| *f == Some(Fact::Null(()))) {
            Nullness::Null
        } else if facts.iter().all(|f| *f == Some(Fact::NonNull)) {
            Nullness::NonNull
        } else if facts.contains(&Some(Fact::Null(()))) {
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
            for (i, inst) in body.insts_of(id).iter().enumerate() {
                if disjuncts.is_empty() {
                    break;
                }
                if let Some(base) = dereferenced(body, inst) {
                    let nulls = disjuncts
                        .iter()
                        .filter(|d| fact(&NullAnalysis, body, d, base, 0) == Some(Fact::Null(())))
                        .count();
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

/// Whether [`nullness`] can find any dereference of a value that may be null, decided in
/// one pass over the body without solving.
///
/// A value has a null fact on some path only if it is a null constant, if it is compared
/// for equality with a value that may have one, if a switch with a null arm tests it, or
/// if it is a block parameter that receives a value that may have one. If no instruction
/// dereferences such a value, [`nullness`] lists no dereference.
#[must_use]
pub fn may_dereference_null(body: &Body) -> bool {
    let mut maybe = vec![false; body.values.len()];
    let mut pending = Vec::new();
    let mark = |v: ValueId, maybe: &mut Vec<bool>, pending: &mut Vec<ValueId>| {
        if !maybe[v.index()] {
            maybe[v.index()] = true;
            pending.push(v);
        }
    };
    for inst in &body.insts {
        if let Inst::Const { dst, value: Constant::Null } = inst {
            mark(*dst, &mut maybe, &mut pending);
        }
    }
    for block in &body.blocks {
        if let Terminator::Switch { on, arms, .. } = &block.term
            && arms.iter().any(|(c, _)| *c == Constant::Null)
        {
            mark(*on, &mut maybe, &mut pending);
        }
    }
    if pending.is_empty() {
        return false;
    }
    // The comparisons each value takes part in, as pairs both ways.
    let mut compared: Vec<(ValueId, ValueId)> = Vec::new();
    for inst in &body.insts {
        if let Inst::Op { op: OpKind::Eq | OpKind::Ne, args, .. } = inst
            && let [a, b] = *body.list(*args)
        {
            compared.push((a, b));
            compared.push((b, a));
        }
    }
    compared.sort_unstable();
    let passed_to = PassedTo::new(body);
    while let Some(v) = pending.pop() {
        for &param in passed_to.of(v) {
            mark(param, &mut maybe, &mut pending);
        }
        let first = compared.partition_point(|&(a, _)| a < v);
        for &(_, other) in compared[first..].iter().take_while(|&&(a, _)| a == v) {
            mark(other, &mut maybe, &mut pending);
        }
    }
    body.insts.iter().any(|inst| dereferenced(body, inst).is_some_and(|base| maybe[base.index()]))
}
