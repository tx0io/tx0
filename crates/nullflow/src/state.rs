//! The facts of the analysis: nullness of values with where a null comes from, kept apart
//! on up to [`MAX_DISJUNCTS`] paths, and how instructions, calls and branches change them.

use std::collections::HashMap;

use tx0_dataflow::{Analysis, Direction, Lattice};
use tx0_ir::{
    BlockId, Body, Call, Callee, Constant, EdgeKind, Inst, OpKind, Place, Pooled, Terminator, ValueId,
};

use crate::{CallInfo, Lang, Ret};

/// The most disjuncts a state keeps. Calls whose result may be null split a disjunct in
/// two, so this is higher than for the intraprocedural analysis.
pub const MAX_DISJUNCTS: usize = 8;

/// How deep conditions are looked through, as in `!(p == null)`.
const MAX_CONDITION_DEPTH: u32 = 4;

/// Where a null on a path comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Origin {
    /// A `null`, `None` or `undefined` written in the code.
    Literal,
    /// The result of the call with this site, whose callee returns null on some path.
    Call(u32),
    /// A test such as `p == null` that took its null side.
    Test,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fact {
    Null(Origin),
    NonNull,
    True,
    False,
}

impl Fact {
    fn is_null(self) -> bool {
        matches!(self, Self::Null(_))
    }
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

    fn common(&self, other: &Self) -> Self {
        Self(self.0.iter().filter(|(v, f)| other.get(*v) == Some(*f)).copied().collect())
    }

    fn subsumes(&self, other: &Self) -> bool {
        self.0.iter().all(|(v, f)| other.get(*v) == Some(*f))
    }

    /// The facts, sorted by value.
    #[must_use]
    pub fn facts(&self) -> &[(ValueId, Fact)] {
        &self.0
    }
}

/// The disjuncts at a point; none means the point is not reached.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct State {
    pub(crate) disjuncts: Vec<Disjunct>,
}

impl State {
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
        while d.len() > MAX_DISJUNCTS {
            let last = d.pop().unwrap_or_default();
            let merged = d.pop().unwrap_or_default().common(&last);
            d.push(merged);
            d.sort();
            d.dedup();
        }
    }
}

impl Lattice for State {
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

fn is_dunder(name: &str) -> bool {
    name.len() > 4 && name.starts_with("__") && name.ends_with("__")
}

/// The analysis of one body, with what is known of its calls.
pub(crate) struct NullFlow<'a> {
    pub(crate) lang: &'a Lang,
    /// What each call site may return and dereference, by site.
    pub(crate) calls: &'a HashMap<u32, CallInfo>,
    /// Constants that stand for an implicit result, which are not evidence.
    pub(crate) implicit: &'a [ValueId],
}

impl NullFlow<'_> {
    fn defined(&self, body: &Body, value: ValueId) -> Option<Fact> {
        match body.def_inst(value)? {
            Inst::Const { value: constant, .. } => match constant {
                Constant::Null if self.implicit.contains(&value) => None,
                Constant::Null => Some(Fact::Null(Origin::Literal)),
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

    pub(crate) fn fact(&self, body: &Body, d: &Disjunct, value: ValueId, depth: u32) -> Option<Fact> {
        if let Some(fact) = d.get(value).or_else(|| self.defined(body, value)) {
            return Some(fact);
        }
        if depth >= MAX_CONDITION_DEPTH {
            return None;
        }
        match body.def_inst(value)? {
            Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. } if args.len() == 2 => {
                let args = body.list(*args);
                let (a, b) =
                    (self.fact(body, d, args[0], depth + 1)?, self.fact(body, d, args[1], depth + 1)?);
                let equal = match (a, b) {
                    (Fact::Null(_), Fact::Null(_)) => true,
                    (Fact::Null(_), Fact::NonNull | Fact::True)
                    | (Fact::NonNull | Fact::True, Fact::Null(_)) => false,
                    _ => return None,
                };
                Some(if equal == (*op == OpKind::Eq) { Fact::True } else { Fact::False })
            }
            Inst::Op { op: OpKind::Not, args, .. } if args.len() == 1 => {
                match self.fact(body, d, body.list(*args)[0], depth + 1)? {
                    Fact::True | Fact::NonNull if !self.lang.truthiness => None,
                    Fact::True => Some(Fact::False),
                    Fact::False | Fact::Null(_) => Some(Fact::True),
                    Fact::NonNull => None,
                }
            }
            _ => None,
        }
    }

    /// Assumes that a value is null, or not. Returns whether that can hold.
    pub(crate) fn assume_null(&self, body: &Body, d: &mut Disjunct, value: ValueId, null: bool) -> bool {
        match self.fact(body, d, value, 0) {
            Some(Fact::Null(_)) => null,
            Some(Fact::NonNull | Fact::True) => !null,
            _ => {
                d.set(value, if null { Fact::Null(Origin::Test) } else { Fact::NonNull });
                true
            }
        }
    }

    /// Assumes that a condition is true, or false. Returns whether that can hold.
    fn assume(&self, body: &Body, d: &mut Disjunct, cond: ValueId, truth: bool, depth: u32) -> bool {
        match self.fact(body, d, cond, 0) {
            Some(Fact::True) => return truth,
            Some(Fact::False) => return !truth,
            // A value tested for truth: null is false, and a value that is true is set.
            Some(Fact::Null(_)) if self.lang.truthiness => return !truth,
            Some(Fact::NonNull) if self.lang.truthiness => return true,
            _ => {}
        }
        if depth < MAX_CONDITION_DEPTH {
            match body.def_inst(cond) {
                Some(Inst::Op { op: op @ (OpKind::Eq | OpKind::Ne), args, .. }) if args.len() == 2 => {
                    let equal = (*op == OpKind::Eq) == truth;
                    let (a, b) = (body.list(*args)[0], body.list(*args)[1]);
                    let null = |v| self.fact(body, d, v, 0).is_some_and(Fact::is_null);
                    let other = if null(a) {
                        Some(b)
                    } else if null(b) {
                        Some(a)
                    } else {
                        None
                    };
                    if let Some(other) = other
                        && !self.assume_null(body, d, other, equal)
                    {
                        return false;
                    }
                }
                Some(Inst::Op { op: OpKind::Not, args, .. })
                    if args.len() == 1 && !self.assume(body, d, body.list(*args)[0], !truth, depth + 1) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        d.set(cond, if truth { Fact::True } else { Fact::False });
        true
    }

    /// The value an instruction requires to be not null, if any.
    pub(crate) fn dereferenced(&self, body: &Body, inst: &Inst<Pooled>) -> Option<ValueId> {
        match inst {
            Inst::Load { place, .. } => match *body.place(*place) {
                Place::Index { base, .. } | Place::Dynamic { base, .. } if self.lang.index_deref => {
                    Some(base)
                }
                Place::Field { field, .. } if self.lang.dunder_safe && is_dunder(body.symbol(field)) => None,
                Place::Field { field, .. } if self.lang.null_safe.contains(&body.symbol(field)) => None,
                ref place => place.dereferenced(),
            },
            Inst::Store { place, .. } => match *body.place(*place) {
                Place::Index { base, .. } | Place::Dynamic { base, .. } => Some(base),
                ref place => place.dereferenced(),
            },
            Inst::Call(call) => self.receiver(body, call),
            _ => None,
        }
    }

    /// The receiver a call dereferences, if the language throws on a call through null.
    pub(crate) fn receiver(&self, body: &Body, call: &Call<Pooled>) -> Option<ValueId> {
        match call.callee {
            Callee::Virtual { receiver, selector }
                if self.lang.receiver_deref && !self.lang.null_safe.contains(&body.symbol(selector)) =>
            {
                Some(receiver)
            }
            _ => None,
        }
    }

    /// The value an assertion intrinsic declares not null.
    fn asserted(&self, body: &Body, inst: &Inst<Pooled>) -> Option<ValueId> {
        match inst {
            Inst::Intrinsic { name, args, .. }
                if self.lang.assertions.contains(&body.symbol(*name)) && !args.is_empty() =>
            {
                Some(body.list(*args)[0])
            }
            _ => None,
        }
    }

    /// Applies an instruction to a disjunct, splitting it when a call may return null.
    /// Returns the disjuncts that continue past it.
    pub(crate) fn step_one(&self, body: &Body, d: Disjunct, inst: &Inst<Pooled>, out: &mut Vec<Disjunct>) {
        let mut d = d;
        if let Some(base) = self.dereferenced(body, inst)
            && !self.assume_null(body, &mut d, base, false)
        {
            return;
        }
        if let Some(value) = self.asserted(body, inst)
            && !self.assume_null(body, &mut d, value, false)
        {
            return;
        }
        for &dst in body.defs(inst) {
            d.remove(dst);
        }
        if let Inst::Call(call) = inst {
            self.results(body, call, d, out);
        } else if let Some((dst, site, ret)) = self.awaited(body, inst) {
            Self::split(dst, site, ret, d, out);
        } else {
            out.push(d);
        }
    }

    /// For an intrinsic that awaits the result of a call: its value, the call's site, and
    /// what awaiting gives.
    pub(crate) fn awaited(&self, body: &Body, inst: &Inst<Pooled>) -> Option<(ValueId, u32, Ret)> {
        let Inst::Intrinsic { dst: Some(dst), name, args } = inst else { return None };
        if !self.lang.awaits.contains(&body.symbol(*name)) {
            return None;
        }
        let &arg = body.list(*args).first()?;
        let call = match body.value(arg).def {
            tx0_ir::Def::Inst { .. } => match body.def_inst(arg)? {
                Inst::Call(call) => call,
                _ => return None,
            },
            tx0_ir::Def::CallResult { block, .. } => match &body.block(block).term {
                Terminator::Call { call, .. } => call,
                _ => return None,
            },
            tx0_ir::Def::Param { .. } => return None,
        };
        let info = self.calls.get(&call.site)?;
        Some((*dst, call.site, info.awaited.unwrap_or(info.ret)))
    }

    fn split(dst: ValueId, site: u32, ret: Ret, mut d: Disjunct, out: &mut Vec<Disjunct>) {
        match ret {
            Ret::Unknown => out.push(d),
            Ret::NonNull => {
                d.set(dst, Fact::NonNull);
                out.push(d);
            }
            Ret::Null => {
                d.set(dst, Fact::Null(Origin::Call(site)));
                out.push(d);
            }
            Ret::MaybeNull => {
                let mut null = d.clone();
                null.set(dst, Fact::Null(Origin::Call(site)));
                d.set(dst, Fact::NonNull);
                out.push(d);
                out.push(null);
            }
        }
    }

    /// The facts of a call's result, from what its callees return.
    pub(crate) fn results(&self, body: &Body, call: &Call<Pooled>, mut d: Disjunct, out: &mut Vec<Disjunct>) {
        let dst = body.list(call.dsts).first().copied();
        let (Some(dst), Some(info)) = (dst, self.calls.get(&call.site)) else {
            out.push(d);
            return;
        };
        match info.ret {
            Ret::Unknown => out.push(d),
            Ret::NonNull => {
                d.set(dst, Fact::NonNull);
                out.push(d);
            }
            Ret::Null => {
                d.set(dst, Fact::Null(Origin::Call(call.site)));
                out.push(d);
            }
            Ret::MaybeNull => {
                let mut null = d.clone();
                null.set(dst, Fact::Null(Origin::Call(call.site)));
                d.set(dst, Fact::NonNull);
                out.push(d);
                out.push(null);
            }
        }
    }

    /// Applies the instructions of a block to every disjunct.
    pub(crate) fn block(&self, body: &Body, block: BlockId, state: &mut State) {
        let mut current = std::mem::take(&mut state.disjuncts);
        let mut next = Vec::new();
        for inst in body.insts_of(block) {
            for d in current.drain(..) {
                self.step_one(body, d, inst, &mut next);
            }
            std::mem::swap(&mut current, &mut next);
            if current.len() > MAX_DISJUNCTS {
                let mut s = State { disjuncts: current };
                s.normalize();
                current = s.disjuncts;
            }
        }
        if let Terminator::Call { call, .. } = &body.block(block).term {
            current.retain_mut(|d| {
                self.receiver(body, call).is_none_or(|r| self.assume_null(body, d, r, false))
            });
        }
        state.disjuncts = current;
        state.normalize();
    }
}

impl Analysis for NullFlow<'_> {
    type State = State;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> State {
        State::default()
    }

    fn boundary(&self, _: &Body) -> State {
        State { disjuncts: vec![Disjunct::default()] }
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut State) {
        self.block(body, block, state);
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &State) -> Option<State> {
        let term = &body.block(from).term;
        let (target, kind) = term.edge(edge)?;
        let params = body.params_of(target.block);
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = State::default();
        for d in &state.disjuncts {
            let mut d = d.clone();
            let feasible = match term {
                Terminator::Branch { cond, .. } => self.assume(body, &mut d, *cond, edge == 0, 0),
                Terminator::Switch { on, arms, .. } => match arms.get(edge) {
                    Some((Constant::Null, _)) => self.assume_null(body, &mut d, *on, true),
                    Some((Constant::Bool(b), _)) => self.assume(body, &mut d, *on, *b, 0),
                    None if arms.iter().any(|(c, _)| *c == Constant::Null) => {
                        self.assume_null(body, &mut d, *on, false)
                    }
                    Some(_) | None => true,
                },
                _ => true,
            };
            if !feasible {
                continue;
            }
            let mut split = Vec::with_capacity(2);
            if let Terminator::Call { call, .. } = term {
                for &dst in body.list(call.dsts) {
                    d.remove(dst);
                }
                if kind == EdgeKind::Normal {
                    self.results(body, call, d, &mut split);
                } else {
                    split.push(d);
                }
            } else {
                split.push(d);
            }
            for mut d in split {
                let passed: Vec<Option<Fact>> =
                    body.list(target.args).iter().map(|&a| self.fact(body, &d, a, 0)).collect();
                for &param in params {
                    d.remove(param);
                }
                for (i, passed) in passed.into_iter().enumerate() {
                    if let (Some(fact), Some(&param)) = (passed, params.get(i + offset)) {
                        d.set(param, fact);
                    }
                }
                out.disjuncts.push(d);
            }
        }
        if out.disjuncts.is_empty() {
            return None;
        }
        out.normalize();
        Some(out)
    }
}
