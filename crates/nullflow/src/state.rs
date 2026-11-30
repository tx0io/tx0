//! The facts of the analysis: the nullness lattice of `tx0-dataflow` with where a null
//! comes from, kept apart on up to [`MAX_DISJUNCTS`] paths, and how instructions, calls
//! and branches change them.

use std::collections::HashMap;

use tx0_dataflow::{Analysis, Direction, NullRules, Truth};
use tx0_ir::{BlockId, Body, Call, Callee, Constant, EdgeKind, Inst, Place, Pooled, Terminator, ValueId};

use crate::{CallInfo, Lang, Nullness};

/// The most disjuncts a state keeps. Calls whose result may be null split a disjunct in
/// two, so this is higher than for the intraprocedural analysis.
pub const MAX_DISJUNCTS: usize = 8;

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

/// A fact, with where a null comes from.
pub type Fact = tx0_dataflow::Fact<Origin>;
/// The facts that hold together on some paths.
pub type Disjunct = tx0_dataflow::Disjunct<Origin>;
/// The disjuncts at a point.
pub type State = tx0_dataflow::NullState<Origin, MAX_DISJUNCTS>;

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

impl NullRules for NullFlow<'_> {
    type Origin = Origin;

    fn defined(&self, body: &Body, value: ValueId) -> Option<Fact> {
        if matches!(body.def_inst(value), Some(Inst::Const { value: Constant::Null, .. }))
            && self.implicit.contains(&value)
        {
            return None;
        }
        tx0_dataflow::defined(body, value, Origin::Literal)
    }

    fn tested(&self) -> Origin {
        Origin::Test
    }

    fn equal(&self, a: Fact, b: Fact) -> Option<bool> {
        match (a, b) {
            (Fact::Null(_), Fact::Null(_)) => Some(true),
            (Fact::Null(_), Fact::NonNull | Fact::True) | (Fact::NonNull | Fact::True, Fact::Null(_)) => {
                Some(false)
            }
            _ => None,
        }
    }

    fn not(&self, fact: Fact) -> Option<Fact> {
        match fact {
            Fact::True | Fact::NonNull if !self.lang.truthiness => None,
            Fact::True => Some(Fact::False),
            Fact::False | Fact::Null(_) => Some(Fact::True),
            Fact::NonNull => None,
        }
    }

    fn truth(&self, fact: Fact) -> Truth {
        match fact {
            Fact::True => Truth::Is(true),
            Fact::False => Truth::Is(false),
            // A value tested for truth: null is false, and a value that is true is set.
            Fact::Null(_) if self.lang.truthiness => Truth::Is(false),
            Fact::NonNull if self.lang.truthiness => Truth::Either,
            _ => Truth::Unknown,
        }
    }

    fn is_null(&self, fact: Fact) -> Option<bool> {
        match fact {
            Fact::Null(_) => Some(true),
            Fact::NonNull | Fact::True => Some(false),
            Fact::False => None,
        }
    }
}

impl NullFlow<'_> {
    pub(crate) fn fact(&self, body: &Body, d: &Disjunct, value: ValueId, depth: u32) -> Option<Fact> {
        tx0_dataflow::fact(self, body, d, value, depth)
    }

    /// Assumes that a value is null, or not. Returns whether that can hold.
    pub(crate) fn assume_null(&self, body: &Body, d: &mut Disjunct, value: ValueId, null: bool) -> bool {
        tx0_dataflow::assume_null(self, body, d, value, null)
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
            split(dst, site, ret, d, out);
        } else {
            out.push(d);
        }
    }

    /// For an intrinsic that awaits the result of a call: its value, the call's site, and
    /// what awaiting gives.
    pub(crate) fn awaited(&self, body: &Body, inst: &Inst<Pooled>) -> Option<(ValueId, u32, Nullness)> {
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

    /// The facts of a call's result, from what its callees return.
    pub(crate) fn results(&self, body: &Body, call: &Call<Pooled>, d: Disjunct, out: &mut Vec<Disjunct>) {
        let dst = body.list(call.dsts).first().copied();
        let (Some(dst), Some(info)) = (dst, self.calls.get(&call.site)) else {
            out.push(d);
            return;
        };
        split(dst, call.site, info.ret, d, out);
    }

    /// Applies the instructions of a block to every disjunct.
    pub(crate) fn block(&self, body: &Body, block: BlockId, state: &mut State) {
        let mut current = state.take();
        let mut next = Vec::new();
        for inst in body.insts_of(block) {
            for d in current.drain(..) {
                self.step_one(body, d, inst, &mut next);
            }
            std::mem::swap(&mut current, &mut next);
            if current.len() > MAX_DISJUNCTS {
                current = State::of(current).take();
            }
        }
        if let Terminator::Call { call, .. } = &body.block(block).term {
            current.retain_mut(|d| {
                self.receiver(body, call).is_none_or(|r| self.assume_null(body, d, r, false))
            });
        }
        *state = State::of(current);
    }
}

/// Sets the fact of a call's result: a result that may be null splits the disjunct into
/// one where it is not null and one where it is.
fn split(dst: ValueId, site: u32, ret: Nullness, mut d: Disjunct, out: &mut Vec<Disjunct>) {
    match ret {
        Nullness::Unknown => out.push(d),
        Nullness::NonNull => {
            d.set(dst, Fact::NonNull);
            out.push(d);
        }
        Nullness::Null => {
            d.set(dst, Fact::Null(Origin::Call(site)));
            out.push(d);
        }
        Nullness::MaybeNull => {
            let mut null = d.clone();
            null.set(dst, Fact::Null(Origin::Call(site)));
            d.set(dst, Fact::NonNull);
            out.push(d);
            out.push(null);
        }
    }
}

impl Analysis for NullFlow<'_> {
    type State = State;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> State {
        State::default()
    }

    fn boundary(&self, _: &Body) -> State {
        State::start()
    }

    /// Only the ends of blocks that return are read, for what the function returns.
    fn keeps_end(&self, body: &Body, block: BlockId) -> bool {
        matches!(body.block(block).term, Terminator::Return(_))
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut State) {
        self.block(body, block, state);
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &State) -> Option<State> {
        let term = &body.block(from).term;
        let (target, kind) = term.edge(edge)?;
        let params = body.params_of(target.block);
        let offset = usize::from(kind == EdgeKind::Unwind);
        let mut out = Vec::new();
        for d in state.disjuncts() {
            let mut d = d.clone();
            if !tx0_dataflow::take_edge(self, body, term, edge, &mut d) {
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
                tx0_dataflow::pass_arguments(self, body, body.list(target.args), params, offset, &mut d);
                out.push(d);
            }
        }
        if out.is_empty() {
            return None;
        }
        Some(State::of(out))
    }
}
