//! Null dereferences across calls, for every language that lowers to the shared IR.
//!
//! One analysis of a [`Body`] gives two things: a [`Summary`] (summaries v2, crate
//! `tx0-summary`) of what callers can observe, and the [`Finding`]s in the body that a
//! callee's summary makes visible. The summary holds, in the spec without precondition, the
//! nullness of the result and the parameters the function dereferences on every path
//! before any test of them, as latent `NullDeref` issues with the condition
//! `param == null`. A result that is null only when a parameter is null, as in
//! `if p is None: return None`, goes into a spec with that precondition instead, so it never
//! counts as evidence at a call that passes something else.
//!
//! Nullness is path-sensitive as in the intraprocedural analysis of `tx0-dataflow`: up to
//! [`MAX_DISJUNCTS`] sets of facts kept apart, refined by tests against null, by
//! dereferences and, in languages where a value is tested for truth, by `if x`. Each null
//! fact also says where the null comes from ([`Origin`]): written in the code, the result
//! of a call, or the null side of a test. Only the first two are evidence; a value that is
//! null because the code tested for it is the business of intraprocedural rules.
//!
//! A finding is reported when, on some feasible path,
//!
//! - the result of a call whose callee returns null on some path, with evidence (a null it
//!   writes, or the result of a call of its own that does, or a library model row), is
//!   dereferenced without a test ([`Kind::ResultDeref`]), or
//! - a null with evidence is passed to a parameter the callee dereferences on every path
//!   ([`Kind::NullArgument`]).
//!
//! Dereferences inside a `try` with a handler for the call are not reported. Latent issues
//! travel up at most [`LATENT_LEVELS`] calls. Where calls go and what library functions do
//! is the business of the language: [`Callees`] answers it per call, from the summaries of
//! the project (computed in the order of [`solve_file`], or by `tx0-interproc`) and from
//! library models in the table format of [`models`].

mod domain;
pub mod models;
mod state;

use std::collections::HashMap;

use tx0_dataflow::{Limits, solve};
use tx0_ir::{
    BlockId, Body, Call, Callee, Def, Dominators, Inst, ParamKind, Pooled, Span, Terminator, ValueId,
};
pub use tx0_summary::Nullness;
use tx0_summary::{AccessPath, Atom, Conj, IssueKind, Latent, Post, Root, Spec, Summary, ValFact};

pub use domain::{NullDomain, StoreCallees};
pub use models::{ModelError, ModelTable, Row, RowKind};
pub use state::{Disjunct, Fact, MAX_DISJUNCTS, Origin, State};

/// How many calls a latent dereference of a parameter travels up.
pub const LATENT_LEVELS: u8 = 3;

/// The most disjuncts the walk for findings keeps within a block, more than a state of the
/// solver keeps ([`MAX_DISJUNCTS`]), so that findings stay exact for up to five calls in a
/// block whose result may be null.
pub const FINDING_DISJUNCTS: usize = 32;

/// What the analysis needs to know of a language.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent facts of a language")]
pub struct Lang {
    /// A branch on a value that is not a comparison tests it for truth, and null is false,
    /// as in JavaScript and Python.
    pub truthiness: bool,
    /// A method call through a null receiver throws. Lowerings that read the receiver as a
    /// [`tx0_ir::Place::Deref`] before the call, as Java's, need not set it.
    pub receiver_deref: bool,
    /// Reading an element of null throws, as in every language but Go.
    pub index_deref: bool,
    /// Names of intrinsics whose first argument is not null after them: assertions such as
    /// Kotlin's `!!` or TypeScript's `!`.
    pub assertions: &'static [&'static str],
    /// Attributes such as `__class__` and `__doc__` exist on null too, as on Python's
    /// `None`: reading them is no dereference.
    pub dunder_safe: bool,
    /// Names of intrinsics that await their argument: their result is what the callee
    /// whose call made the argument returns when awaited ([`CallInfo::awaited`]).
    pub awaits: &'static [&'static str],
    /// Members that reading or calling on null does not fail for: C#'s `HasValue` on a
    /// nullable value, or extension methods such as `AsSpan` that accept null.
    pub null_safe: &'static [&'static str],
}

/// Where what is known of a call comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Source {
    /// A function of the project, analysed.
    #[default]
    Project,
    /// A row of a library model.
    Model,
}

/// What a call may do, as far as nullness goes.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CallInfo {
    /// What the callee returns, joined over its possible targets.
    pub ret: Nullness,
    /// Parameters, by position without the receiver, that the callee dereferences on every
    /// path, with how many calls down that happens.
    pub derefs: Vec<(u16, u8)>,
    pub source: Source,
    /// The name of the callee for messages.
    pub name: String,
    /// What awaiting the result gives, if that differs from the result: for an `async`
    /// function, the result is a promise and the awaited value is what it returns.
    pub awaited: Option<Nullness>,
}

impl CallInfo {
    /// What a summary says of calls of its function.
    #[must_use]
    pub fn from_summary(summary: &Summary, source: Source, name: String) -> Self {
        let mut info = Self { source, name, ..Self::default() };
        let Some(spec) = summary.specs.iter().find(|s| s.pre.atoms.is_empty()) else { return info };
        info.ret = spec.post.ret.first().map_or(Nullness::Unknown, |f| f.null);
        for latent in &spec.latent {
            if latent.kind != IssueKind::NullDeref {
                continue;
            }
            if let [Atom::Null(AccessPath { root: Root::Param(i), fields, .. })] =
                latent.when.atoms.as_slice()
                && fields.is_empty()
            {
                info.derefs.push((*i, latent.level));
            }
        }
        info.derefs.sort_unstable();
        info
    }

    /// Joins what several possible targets of one call do: a null result of one is a null
    /// result of the call; a dereference is certain only if every target does it.
    #[must_use]
    pub fn join(infos: Vec<Self>) -> Option<Self> {
        let mut iter = infos.into_iter();
        let mut acc = iter.next()?;
        for info in iter {
            acc.ret = match (acc.ret, info.ret) {
                (Nullness::Unknown, _) | (_, Nullness::Unknown) => Nullness::Unknown,
                (Nullness::NonNull, Nullness::NonNull) => Nullness::NonNull,
                (Nullness::Null, Nullness::Null) => Nullness::Null,
                _ => Nullness::MaybeNull,
            };
            acc.derefs.retain(|(p, _)| info.derefs.iter().any(|(q, _)| q == p));
            if info.source == Source::Model {
                acc.source = Source::Model;
            }
        }
        Some(acc)
    }
}

/// What a language pack knows of where the calls of a body go.
pub trait Callees {
    /// What the call `call` of `body` may do, or `None` if that is not known.
    fn call(&self, body: &Body, call: &Call<Pooled>) -> Option<CallInfo>;
}

/// The kind of a finding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The result of a call that may be null is dereferenced.
    ResultDeref {
        /// The callee whose result it is.
        callee: String,
        source: Source,
    },
    /// A null is passed to a parameter the callee dereferences.
    NullArgument {
        callee: String,
        /// The position of the parameter, from 0, without the receiver.
        param: u16,
        /// How many calls down the dereference happens, 0 in the callee itself.
        level: u8,
        /// Where the null comes from: written here, or a call.
        from_call: Option<String>,
    },
}

/// A null dereference across calls in a body.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    /// The dereference, or the call that passes the null.
    pub span: Span,
    /// The call whose result is dereferenced, for [`Kind::ResultDeref`].
    pub call_span: Option<Span>,
    pub kind: Kind,
    /// The null is there on every path that reaches the point, not only on some.
    pub always: bool,
}

/// The result of analysing one body.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Analysis {
    pub summary: Summary,
    pub findings: Vec<Finding>,
}

/// The positional parameters of a body (receiver excluded) as `(index, value)`.
fn positional(body: &Body) -> Vec<(u16, ValueId)> {
    let entry = body.params_of(BlockId::ENTRY);
    let mut out = Vec::new();
    let mut index = 0u16;
    for (i, p) in body.params.iter().enumerate() {
        if p.kind == ParamKind::Receiver {
            continue;
        }
        // Positions after a parameter that takes the rest are not known.
        if p.kind == ParamKind::Rest {
            break;
        }
        if let Some(&v) = entry.get(i) {
            out.push((index, v));
        }
        index = index.saturating_add(1);
    }
    out
}

/// Values tested anywhere in the body: compared, negated, branched or switched on, or
/// checked for a type. A parameter tested anywhere is not a latent dereference.
fn tested(body: &Body) -> Vec<bool> {
    let mut out = vec![false; body.values.len()];
    for inst in &body.insts {
        match inst {
            Inst::Op { op, args, .. } if !matches!(op, tx0_ir::OpKind::Opaque(_)) => {
                let cmp = matches!(
                    op,
                    tx0_ir::OpKind::Eq
                        | tx0_ir::OpKind::Ne
                        | tx0_ir::OpKind::Not
                        | tx0_ir::OpKind::TypeIs(_)
                        | tx0_ir::OpKind::Or
                        | tx0_ir::OpKind::And
                );
                if cmp {
                    for &a in body.list(*args) {
                        out[a.index()] = true;
                    }
                }
            }
            Inst::Intrinsic { args, .. } => {
                for &a in body.list(*args) {
                    out[a.index()] = true;
                }
            }
            _ => {}
        }
    }
    for block in &body.blocks {
        match &block.term {
            Terminator::Branch { cond, .. } => out[cond.index()] = true,
            Terminator::Switch { on, .. } => out[on.index()] = true,
            _ => {}
        }
    }
    out
}

/// The constants that the lowering adds for a result nobody wrote, such as the `None` a
/// Python function returns when it falls off its end: null constants whose span is the
/// whole body, or empty.
fn implicit_nulls(body: &Body) -> Vec<ValueId> {
    let mut out = Vec::new();
    for (inst, span) in body.insts.iter().zip(&body.spans) {
        if let Inst::Const { dst, value: tx0_ir::Constant::Null } = inst
            && (*span == body.span || span.start == span.end)
        {
            out.push(*dst);
        }
    }
    out
}

/// Analyses a body with what `callees` says of its calls.
#[must_use]
pub fn analyze(body: &Body, lang: &Lang, callees: &dyn Callees) -> Analysis {
    let mut calls: HashMap<u32, CallInfo> = HashMap::new();
    let mut each_call = |call: &Call<Pooled>| {
        if let Some(info) = callees.call(body, call) {
            calls.insert(call.site, info);
        }
    };
    for inst in &body.insts {
        if let Inst::Call(call) = inst {
            each_call(call);
        }
    }
    for block in &body.blocks {
        if let Terminator::Call { call, .. } = &block.term {
            each_call(call);
        }
    }
    let implicit = implicit_nulls(body);
    let flow = state::NullFlow { lang, calls: &calls, implicit: &implicit };
    let latent = latent_derefs(body, &flow);
    // Without a null that is evidence, nothing below can find one: skip the solve.
    let has_null =
        body.insts.iter().any(
            |i| matches!(i, Inst::Const { dst, value: tx0_ir::Constant::Null } if !implicit.contains(dst)),
        ) || calls.values().any(|c| matches!(c.ret, Nullness::MaybeNull | Nullness::Null));
    let mut out = Analysis::default();
    let mut ret = (Nullness::Unknown, Vec::new());
    if has_null {
        let results = solve(&flow, body, Limits::default());
        if results.complete {
            ret = returns(body, &flow, &results.end);
            out.findings = findings(body, &flow, &results.start);
        }
    } else if all_returns_nonnull(body) {
        ret.0 = Nullness::NonNull;
    }
    out.summary = summary(ret.0, &ret.1, &latent, body);
    out
}

/// Whether every value returned is not null by its definition.
fn all_returns_nonnull(body: &Body) -> bool {
    let mut any = false;
    for block in &body.blocks {
        if let Terminator::Return(values) = &block.term {
            let values = body.list(*values);
            let Some(&v) = values.first() else { return false };
            any = true;
            if !matches!(
                body.def_inst(v),
                Some(
                    Inst::Alloc { .. }
                        | Inst::MakeClosure { .. }
                        | Inst::Const {
                            value: tx0_ir::Constant::Str(_)
                                | tx0_ir::Constant::Int(_)
                                | tx0_ir::Constant::Number(_)
                                | tx0_ir::Constant::Bool(_)
                                | tx0_ir::Constant::Func(_),
                            ..
                        }
                )
            ) {
                return false;
            }
        }
    }
    any
}

/// The parameters dereferenced on every path to a normal return before any test, directly
/// or by passing them to a callee that does.
fn latent_derefs(body: &Body, flow: &state::NullFlow<'_>) -> Vec<(u16, u8)> {
    let params = positional(body);
    if params.is_empty() || body.flags.contains(tx0_ir::BodyFlags::OPAQUE) {
        return Vec::new();
    }
    let tested = tested(body);
    let candidates: Vec<(u16, ValueId)> = params.into_iter().filter(|(_, v)| !tested[v.index()]).collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let dom = Dominators::new(body);
    let exits: Vec<BlockId> =
        body.block_ids().filter(|&b| matches!(body.block(b).term, Terminator::Return(_))).collect();
    if exits.is_empty() {
        return Vec::new();
    }
    // A block dominates every exit if and only if it dominates their nearest common
    // dominator, which is found once instead of asking for every exit at every block.
    let common = if exits.iter().all(|&e| dom.is_reachable(e)) {
        let mut common = exits[0];
        for &e in &exits[1..] {
            while !dom.dominates(common, e) {
                let Some(up) = dom.idom(common) else { break };
                common = up;
            }
        }
        Some(common)
    } else {
        None
    };
    let on_every_path = |b: BlockId| common.is_some_and(|c| dom.dominates(b, c));
    let mut out: Vec<(u16, u8)> = Vec::new();
    let note = |v: ValueId, level: u8, out: &mut Vec<(u16, u8)>| {
        if let Some(&(i, _)) = candidates.iter().find(|(_, p)| *p == v)
            && level < LATENT_LEVELS
        {
            match out.iter_mut().find(|(p, _)| *p == i) {
                Some(e) => e.1 = e.1.min(level),
                None => out.push((i, level)),
            }
        }
    };
    for b in body.block_ids() {
        if !on_every_path(b) {
            continue;
        }
        let in_try = matches!(body.block(b).term, Terminator::Call { unwind: Some(_), .. });
        for inst in body.insts_of(b) {
            if let Some(v) = flow.dereferenced(body, inst) {
                note(v, 0, &mut out);
            }
            if let Inst::Call(call) = inst {
                passed_to_deref(body, flow, call, &mut |v, l| note(v, l, &mut out));
            }
        }
        if let Terminator::Call { call, .. } = &body.block(b).term
            && !in_try
        {
            if let Some(v) = flow.receiver(body, call) {
                note(v, 0, &mut out);
            }
            passed_to_deref(body, flow, call, &mut |v, l| note(v, l, &mut out));
        }
    }
    out.sort_unstable();
    out
}

/// Calls `f` with the arguments a call passes to parameters its callee dereferences.
fn passed_to_deref(
    body: &Body,
    flow: &state::NullFlow<'_>,
    call: &Call<Pooled>,
    f: &mut dyn FnMut(ValueId, u8),
) {
    let Some(info) = flow.calls.get(&call.site) else { return };
    let args = body.list(call.args);
    for &(p, level) in &info.derefs {
        if let Some(&a) = args.get(usize::from(p)) {
            f(a, level.saturating_add(1));
        }
    }
}

/// Whether a returned value is a null written right there, `return null`, or the result
/// of a call that may return null, `return find(x)`. A null that reaches the return
/// through a variable, as in `result = None` before a loop that sets it, is not evidence:
/// such code usually knows the loop runs.
fn direct(body: &Body, flow: &state::NullFlow<'_>, v: ValueId) -> bool {
    match body.value(v).def {
        Def::Inst { .. } => match body.def_inst(v) {
            Some(Inst::Const { value: tx0_ir::Constant::Null, .. }) => true,
            Some(Inst::Call(call)) => flow
                .calls
                .get(&call.site)
                .is_some_and(|c| matches!(c.ret, Nullness::MaybeNull | Nullness::Null)),
            Some(inst @ Inst::Intrinsic { .. }) => flow
                .awaited(body, inst)
                .is_some_and(|(_, _, r)| matches!(r, Nullness::MaybeNull | Nullness::Null)),
            _ => false,
        },
        Def::CallResult { block, .. } => match &body.block(block).term {
            Terminator::Call { call, .. } => flow
                .calls
                .get(&call.site)
                .is_some_and(|c| matches!(c.ret, Nullness::MaybeNull | Nullness::Null)),
            _ => false,
        },
        Def::Param { .. } => false,
    }
}

/// The nullness of the result, and the parameters whose nullness alone makes it null.
fn returns(body: &Body, flow: &state::NullFlow<'_>, end: &[State]) -> (Nullness, Vec<u16>) {
    let params = positional(body);
    let (mut null, mut nonnull, mut unknown) = (0u32, 0u32, 0u32);
    let mut conditional: Vec<u16> = Vec::new();
    for b in body.block_ids() {
        let Terminator::Return(values) = &body.block(b).term else { continue };
        let Some(&v) = body.list(*values).first() else {
            unknown += 1;
            continue;
        };
        for d in end[b.index()].disjuncts() {
            match flow.fact(body, d, v, 0) {
                Some(Fact::Null(Origin::Literal | Origin::Call(_))) if direct(body, flow, v) => {
                    // A null the function returns where it tested a parameter depends on
                    // that parameter: a precondition when the test was for null, else
                    // not evidence at all.
                    let because: Vec<u16> = params
                        .iter()
                        .filter(|(_, p)| matches!(d.get(*p), Some(Fact::Null(_) | Fact::False)))
                        .map(|(i, _)| *i)
                        .collect();
                    let other =
                        params.iter().any(|(_, p)| matches!(d.get(*p), Some(Fact::True | Fact::NonNull)));
                    if !because.is_empty() {
                        conditional.extend(because);
                    } else if other {
                        unknown += 1;
                    } else {
                        null += 1;
                    }
                }
                Some(Fact::Null(Origin::Test)) => {
                    // Null because the code tested it: evidence only if a parameter was
                    // tested, and then only as a precondition.
                    if let Some(&(i, _)) = params.iter().find(|(_, p)| *p == v) {
                        conditional.push(i);
                    } else {
                        unknown += 1;
                    }
                }
                Some(Fact::NonNull | Fact::True) => nonnull += 1,
                _ => unknown += 1,
            }
        }
    }
    conditional.sort_unstable();
    conditional.dedup();
    let ret = if null > 0 {
        if nonnull == 0 && unknown == 0 { Nullness::Null } else { Nullness::MaybeNull }
    } else if nonnull > 0 && unknown == 0 && conditional.is_empty() {
        Nullness::NonNull
    } else {
        Nullness::Unknown
    };
    (ret, conditional)
}

/// The source of the call with a site.
#[must_use]
pub fn call_span(body: &Body, site: u32) -> Option<Span> {
    for b in body.block_ids() {
        for (inst, span) in body.insts_of(b).iter().zip(body.spans_of(b)) {
            if let Inst::Call(call) = inst
                && call.site == site
            {
                return Some(*span);
            }
        }
        let block = body.block(b);
        if let Terminator::Call { call, .. } = &block.term
            && call.site == site
        {
            return Some(block.term_span);
        }
    }
    None
}

/// The findings of a body, from the facts at the start of each block.
fn findings(body: &Body, flow: &state::NullFlow<'_>, start: &[State]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let call_at = |site: u32| call_span(body, site);
    let check_deref = |v: ValueId, span: Span, disjuncts: &[Disjunct], out: &mut Vec<Finding>| {
        let mut site = None;
        let mut nulls = 0;
        for d in disjuncts {
            match flow.fact(body, d, v, 0) {
                Some(Fact::Null(Origin::Call(s))) => {
                    nulls += 1;
                    site = site.or(Some(s));
                }
                Some(Fact::Null(_)) => nulls += 1,
                _ => {}
            }
        }
        let Some(site) = site else { return };
        let Some(info) = flow.calls.get(&site) else { return };
        let call_span = call_at(site);
        out.push(Finding {
            span,
            call_span,
            kind: Kind::ResultDeref { callee: info.name.clone(), source: info.source },
            always: nulls == disjuncts.len(),
        });
    };
    let check_args = |call: &Call<Pooled>, span: Span, disjuncts: &[Disjunct], out: &mut Vec<Finding>| {
        let Some(info) = flow.calls.get(&call.site) else { return };
        let args = body.list(call.args);
        for &(p, level) in &info.derefs {
            let Some(&a) = args.get(usize::from(p)) else { continue };
            let mut origin = None;
            let mut nulls = 0;
            for d in disjuncts {
                if let Some(Fact::Null(o @ (Origin::Literal | Origin::Call(_)))) = flow.fact(body, d, a, 0) {
                    nulls += 1;
                    origin = origin.or(Some(o));
                }
            }
            let Some(origin) = origin else { continue };
            let from_call = match origin {
                Origin::Call(s) => flow.calls.get(&s).map(|c| c.name.clone()),
                _ => None,
            };
            out.push(Finding {
                span,
                call_span: None,
                kind: Kind::NullArgument { callee: info.name.clone(), param: p, level, from_call },
                always: nulls == disjuncts.len(),
            });
        }
    };
    for b in body.block_ids() {
        tx0_budget::check();
        let mut current = start[b.index()].disjuncts().to_vec();
        let mut next = Vec::new();
        for (inst, span) in body.insts_of(b).iter().zip(body.spans_of(b)) {
            if current.is_empty() {
                break;
            }
            if let Some(v) = flow.dereferenced(body, inst) {
                check_deref(v, *span, &current, &mut out);
            }
            if let Inst::Call(call) = inst {
                check_args(call, *span, &current, &mut out);
            }
            for d in current.drain(..) {
                flow.step_one(body, d, inst, &mut next);
            }
            std::mem::swap(&mut current, &mut next);
            // Each call whose result may be null doubles the disjuncts; past the budget they
            // are merged as the solver merges them, or a block of such calls would need two
            // to the power of their number.
            if current.len() > FINDING_DISJUNCTS {
                current = tx0_dataflow::NullState::<Origin, FINDING_DISJUNCTS>::of(current).take();
            }
        }
        let block = body.block(b);
        if let Terminator::Call { call, unwind, .. } = &block.term
            && !current.is_empty()
            && unwind.is_none()
        {
            if let Some(r) = flow.receiver(body, call) {
                check_deref(r, block.term_span, &current, &mut out);
            }
            check_args(call, block.term_span, &current, &mut out);
        }
    }
    out.sort_by_key(|f| (f.span, f.call_span));
    out.dedup_by(|a, b| a.span == b.span && a.kind == b.kind);
    out
}

/// The summary of a body.
fn summary(ret: Nullness, conditional: &[u16], latent: &[(u16, u8)], body: &Body) -> Summary {
    let mut specs = Vec::new();
    let mut main = Spec {
        post: Post { ret: vec![ValFact { index: 0, null: ret, ..ValFact::default() }], ..Post::default() },
        ..Spec::default()
    };
    for &(p, level) in latent {
        main.latent.push(Latent {
            kind: IssueKind::NullDeref,
            when: Conj { atoms: vec![Atom::Null(AccessPath::root(Root::Param(p)))] },
            level,
            trace: tx0_summary::TraceKey::default(),
        });
    }
    main.latent.truncate(tx0_summary::MAX_LATENT);
    specs.push(main);
    for &p in conditional {
        specs.push(Spec {
            pre: Conj { atoms: vec![Atom::Null(AccessPath::root(Root::Param(p)))] },
            post: Post {
                ret: vec![ValFact { index: 0, null: Nullness::Null, ..ValFact::default() }],
                ..Post::default()
            },
            ..Spec::default()
        });
    }
    let mut summary = Summary { specs, ..Summary::default() };
    if body.flags.contains(tx0_ir::BodyFlags::OPAQUE) {
        summary.completeness.flags |= tx0_summary::Completeness::OPAQUE;
    }
    summary.canonical()
}

/// The name of the function a call goes to, as written: the static path, or the selector
/// of a method.
#[must_use]
pub fn callee_name(body: &Body, call: &Call<Pooled>) -> Option<String> {
    match call.callee {
        Callee::Static(sym) => Some(body.symbol(sym).trim_start_matches(':').to_owned()),
        Callee::Virtual { selector, .. } => Some(body.symbol(selector).to_owned()),
        Callee::Value(_) | Callee::Unknown(_) => None,
    }
}

/// The dotted name of a value read from globals and their fields, as `os.environ` for
/// `Load(Field(Load(Global(os)), environ))`, at most four parts deep.
#[must_use]
pub fn qualified(body: &Body, value: ValueId) -> Option<String> {
    let mut parts = Vec::new();
    let mut v = value;
    for _ in 0..4 {
        match body.def_inst(v)? {
            Inst::Load { place, .. } => match *body.place(*place) {
                tx0_ir::Place::Global(sym) => {
                    parts.push(body.symbol(sym).to_owned());
                    parts.reverse();
                    return Some(parts.join("."));
                }
                tx0_ir::Place::Field { base, field } => {
                    parts.push(body.symbol(field).to_owned());
                    v = base;
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    None
}

/// Whether a value is a parameter of the body's entry block.
#[must_use]
pub fn is_entry_param(body: &Body, value: ValueId) -> bool {
    matches!(body.value(value).def, Def::Param { block, .. } if block == BlockId::ENTRY)
}

/// The order in which bodies of one file are analysed so that callees come first, with the
/// members of each cycle together: strongly connected components of `edges` (from caller
/// index to callee indices), callees first, each sorted by index.
///
/// # Panics
///
/// If there are more than `u32::MAX` bodies.
#[must_use]
pub fn components(n: usize, edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let lists: Vec<Vec<u32>> = (0..n)
        .map(|v| {
            edges
                .get(v)
                .into_iter()
                .flatten()
                .filter(|&&w| w < n)
                .map(|&w| u32::try_from(w).expect("bodies fit u32"))
                .collect()
        })
        .collect();
    let mut out = Vec::new();
    tx0_interproc::components(
        n,
        |_| true,
        |v| &lists[v as usize],
        |group| {
            let mut scc: Vec<usize> = group.iter().map(|&m| m as usize).collect();
            scc.sort_unstable();
            out.push(scc);
        },
    );
    out
}

/// Where a call of a body of one file goes, for [`solve_file`].
#[derive(Clone, Debug)]
pub enum Target {
    /// Another body of the file, by index.
    Body(usize),
    /// Another body of the file that is `async`: its call gives a promise, and awaiting
    /// that gives what the body returns.
    AsyncBody(usize),
    /// What is known from elsewhere: a library model or a summary of another file.
    Known(CallInfo),
}

/// Analyses the bodies of one file bottom-up: callees within the file first, cycles
/// iterated a few times from "nothing known". `resolve` gives the targets of a call; an
/// empty list means unknown. Returns the analysis of every body, by index.
pub fn solve_file(
    bodies: &[&Body],
    lang: &Lang,
    resolve: &dyn Fn(usize, &Call<Pooled>) -> Vec<Target>,
    name: &dyn Fn(usize) -> String,
) -> Vec<Analysis> {
    let n = bodies.len();
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, body) in bodies.iter().enumerate() {
        for_each_call(body, &mut |call| {
            for t in resolve(i, call) {
                if let Target::Body(j) | Target::AsyncBody(j) = t {
                    edges[i].push(j);
                }
            }
        });
        edges[i].sort_unstable();
        edges[i].dedup();
    }
    let mut done: Vec<Option<Analysis>> = vec![None; n];
    for scc in components(n, &edges) {
        let cyclic = scc.len() > 1 || edges[scc[0]].contains(&scc[0]);
        let rounds = if cyclic { 3 } else { 1 };
        for _ in 0..rounds {
            for &i in &scc {
                let callees = FileCallees { me: i, resolve, done: &done, name };
                let a = analyze(bodies[i], lang, &callees);
                done[i] = Some(a);
            }
        }
        if cyclic {
            // Findings of a cycle use the last round; summaries that may not have settled
            // keep only what both of the last two rounds agree on, which is what the
            // last round says when it settled.
            for &i in &scc {
                let callees = FileCallees { me: i, resolve, done: &done, name };
                let a = analyze(bodies[i], lang, &callees);
                if done[i].as_ref().is_some_and(|d| d.summary != a.summary) {
                    done[i] = Some(Analysis { summary: Summary::unknown(), findings: a.findings });
                } else {
                    done[i] = Some(a);
                }
            }
        }
    }
    done.into_iter().map(Option::unwrap_or_default).collect()
}

fn for_each_call(body: &Body, f: &mut dyn FnMut(&Call<Pooled>)) {
    for inst in &body.insts {
        if let Inst::Call(call) = inst {
            f(call);
        }
    }
    for block in &body.blocks {
        if let Terminator::Call { call, .. } = &block.term {
            f(call);
        }
    }
}

struct FileCallees<'a> {
    me: usize,
    resolve: &'a dyn Fn(usize, &Call<Pooled>) -> Vec<Target>,
    done: &'a [Option<Analysis>],
    name: &'a dyn Fn(usize) -> String,
}

impl Callees for FileCallees<'_> {
    fn call(&self, body: &Body, call: &Call<Pooled>) -> Option<CallInfo> {
        let targets = (self.resolve)(self.me, call);
        if targets.is_empty() {
            return None;
        }
        let shown = callee_name(body, call).unwrap_or_default();
        let mut infos = Vec::with_capacity(targets.len());
        for t in targets {
            match t {
                Target::Body(j) => {
                    let summary = self.done.get(j)?.as_ref()?;
                    let mut info = CallInfo::from_summary(&summary.summary, Source::Project, (self.name)(j));
                    if info.name.is_empty() {
                        info.name.clone_from(&shown);
                    }
                    infos.push(info);
                }
                Target::AsyncBody(j) => {
                    let summary = self.done.get(j)?.as_ref()?;
                    let mut info = CallInfo::from_summary(&summary.summary, Source::Project, (self.name)(j));
                    info.awaited = Some(info.ret);
                    info.ret = Nullness::NonNull;
                    infos.push(info);
                }
                Target::Known(info) => infos.push(info),
            }
        }
        CallInfo::join(infos)
    }
}

/// Whether a regular expression matches the empty string at the start, so that
/// a match or exec with it always finds one: every part is optional, as in
/// `^\s*` or `([ \t]*)`.
#[must_use]
pub fn always_matches(pattern: &[u8]) -> bool {
    let mut i = usize::from(pattern.first() == Some(&b'^'));
    while i < pattern.len() {
        match pattern[i] {
            b'(' => {
                i += 1;
                if pattern[i..].starts_with(b"?:") {
                    i += 2;
                }
                continue;
            }
            b')' => {
                i += 1;
                continue;
            }
            b'|' | b'$' | b'*' | b'+' | b'?' | b'{' => return false,
            b'\\' => i += 2,
            b'[' => {
                i += 1;
                if pattern.get(i) == Some(&b']') {
                    i += 1;
                }
                while i < pattern.len() && pattern[i] != b']' {
                    i += if pattern[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            _ => i += 1,
        }
        // The atom must be optional.
        match pattern.get(i) {
            Some(b'*' | b'?') => i += 1,
            _ => return false,
        }
        if pattern.get(i) == Some(&b'?') {
            i += 1;
        }
    }
    true
}
