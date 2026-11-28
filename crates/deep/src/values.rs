//! What a function does with integer values, for checks across calls: the first phase of
//! division by zero and of indexes out of bounds.
//!
//! The analysis looks at one body of the shared IR and writes into its [`Draft`]:
//!
//! - **Latent issues.** A parameter of integer type that divides, or indexes a parameter,
//!   on every path that returns, without being compared with anything anywhere in the
//!   function, gives the function a latent issue: division by zero if a caller passes 0,
//!   an index out of bounds if a caller passes the length of the array or a negative
//!   number. "Compared with anything" is deliberately coarse: any comparison, switch or
//!   call of a function whose name says it checks (`checkIndex`, `assert`, `require`,
//!   `validate`) counts as a guard, so the issue is only kept where nothing in the function
//!   suggests the author thought about the value.
//! - **Returned constants.** A function with an integer result that returns the literal 0
//!   or -1 on some path, and only one result, says so: that is evidence, as a returned
//!   `null` is for nullness, that callers must expect the value.
//! - **Calls and events.** Every call the language pack can name for the second phase is
//!   kept with what it passes: integer constants, parameters, lengths of parameters or of
//!   local values. A result that divides or indexes without a guard becomes an event that
//!   needs its callee to return 0 or -1.
//!
//! Values are followed through conversions, so `(long) n` is `n`. Everything else, such as
//! arithmetic on a parameter, makes a new value that the analysis does not relate to it.

use tx0_ir::{
    BlockId, Body, Callee, Constant, Dominators, Inst, OpKind, ParamKind, Place, Pooled, Span, Terminator,
    ValueId,
};
use tx0_summary::IssueKind;

use crate::draft::Draft;
use crate::record::{Arg, Cond, EventKind, Fact, Latent, MINUS_ONE, Need};

/// What the analysis needs to know about the language of a body.
pub trait ValueLang {
    /// Whether parameter `index`, the receiver not counted, has an integer type.
    fn int_param(&self, index: usize) -> bool;
    /// Whether the function has exactly one result, of an integer type.
    fn int_return(&self) -> bool;
    /// Whether `base[...]` indexes an array, slice or pointer, where a bad index is an
    /// error, rather than a map or another container.
    fn indexes_sequence(&self, body: &Body, base: ValueId) -> bool;
    /// How the second phase can find the target of a call, or `None` if it cannot.
    fn target(&self, body: &Body, callee: &Callee, arity: usize) -> Option<String>;
    /// A library function that returns -1 when it finds nothing, such as Go's
    /// `strings.Index` or Java's `indexOf`, by the name messages use.
    fn sentinel(&self, body: &Body, callee: &Callee) -> Option<String> {
        let _ = (body, callee);
        None
    }
    /// The positions of the arguments of a library call that index its receiver, such as
    /// those of Java's `substring`, where -1 fails.
    fn index_args(&self, body: &Body, callee: &Callee) -> &'static [usize] {
        let _ = (body, callee);
        &[]
    }
}

/// The value a value is a conversion of, followed to its source.
#[must_use]
pub fn root(body: &Body, mut v: ValueId) -> ValueId {
    for _ in 0..16 {
        match body.def_inst(v) {
            Some(Inst::Op { op: OpKind::Convert(_), args, .. }) => match body.list(*args) {
                [a] => v = *a,
                _ => return v,
            },
            _ => return v,
        }
    }
    v
}

/// The array a value is the length of: Go's `len(x)`, Java's `x.length`.
#[must_use]
pub fn length_of(body: &Body, v: ValueId) -> Option<ValueId> {
    match body.def_inst(root(body, v))? {
        Inst::Intrinsic { name, args, .. } if body.symbol(*name).rsplit('.').next() == Some("len") => {
            match body.list(*args) {
                [a] => Some(root(body, *a)),
                _ => None,
            }
        }
        Inst::Load { place, .. } => match *body.place(*place) {
            Place::Field { base, field } if body.symbol(field) == "length" => Some(root(body, base)),
            _ => None,
        },
        _ => None,
    }
}

/// Words in the name of a callee that say it checks its arguments.
const CHECKERS: &[&str] = &["check", "assert", "require", "valid", "verify", "ensure", "precondition"];

fn checks(name: &str) -> bool {
    let lower = name.rsplit(['.', '|', '#']).next().unwrap_or(name).to_ascii_lowercase();
    CHECKERS.iter().any(|w| lower.contains(w))
}

/// The values compared with anything: operands of comparisons and switches, operands of
/// arithmetic whose result is compared, and arguments of checking calls; all by their
/// [`root`].
fn guarded(body: &Body) -> Vec<bool> {
    let mut out = vec![false; body.values.len()];
    let mark = |out: &mut Vec<bool>, v: ValueId| {
        let r = root(body, v);
        if let Some(slot) = out.get_mut(r.index()) {
            *slot = true;
        }
    };
    for id in body.block_ids() {
        for inst in body.insts_of(id) {
            match inst {
                Inst::Op {
                    op: OpKind::Eq | OpKind::Ne | OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge,
                    args,
                    ..
                } => {
                    for &a in body.list(*args) {
                        mark(&mut out, a);
                        if let Some(Inst::Op {
                            op:
                                OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Div | OpKind::Rem | OpKind::And,
                            args: inner,
                            ..
                        }) = body.def_inst(root(body, a))
                        {
                            for &b in body.list(*inner) {
                                mark(&mut out, b);
                            }
                        }
                    }
                }
                Inst::Call(call) => {
                    if call_name(body, &call.callee).is_some_and(checks) {
                        for &a in body.list(call.args) {
                            mark(&mut out, a);
                        }
                    }
                }
                Inst::Intrinsic { name, args, .. } => {
                    let name = body.symbol(*name);
                    // What a macro of the file as written is given may be checked there.
                    if checks(name) || name == "macro" || name.ends_with("min") || name.ends_with("max") {
                        for &a in body.list(*args) {
                            mark(&mut out, a);
                        }
                    }
                }
                _ => {}
            }
        }
        match &body.block(id).term {
            Terminator::Switch { on, .. } => mark(&mut out, *on),
            // A call whose result decides a branch checks what it is given, as
            // `if (!TEST_int_le(n, 0))` or `if (!valid(i))` do.
            Terminator::Branch { cond, .. } => {
                let mut c = *cond;
                while let Some(Inst::Op { op: OpKind::Not, args, .. }) = body.def_inst(c) {
                    match body.list(*args) {
                        [a] => c = *a,
                        _ => break,
                    }
                }
                match body.def_inst(c) {
                    Some(Inst::Call(call)) => {
                        for &a in body.list(call.args) {
                            mark(&mut out, a);
                        }
                    }
                    Some(Inst::Intrinsic { args, .. }) => {
                        for &a in body.list(*args) {
                            mark(&mut out, a);
                        }
                    }
                    _ => {}
                }
            }
            Terminator::Call { call, .. } if call_name(body, &call.callee).is_some_and(checks) => {
                for &a in body.list(call.args) {
                    mark(&mut out, a);
                }
            }
            _ => {}
        }
    }
    out
}

fn call_name<'b>(body: &'b Body, callee: &Callee) -> Option<&'b str> {
    match callee {
        Callee::Static(s) | Callee::Virtual { selector: s, .. } => Some(body.symbol(*s)),
        _ => None,
    }
}

/// What a search looks for: a constant, as its text, or a value.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Needle {
    Text(Vec<u8>),
    Value(ValueId),
}

/// The string a call of a search function looks in and what it looks for: the first and
/// second arguments of a function, the receiver and first argument of a method.
fn search(body: &Body, call: &tx0_ir::Call<Pooled>) -> Option<(ValueId, Needle)> {
    let args = body.list(call.args);
    let (hay, needle) = match call.callee {
        Callee::Virtual { receiver, .. } => (receiver, *args.first()?),
        _ => (*args.first()?, *args.get(1)?),
    };
    let needle = root(body, needle);
    let needle = match body.constant(needle) {
        Some(Constant::Str(text)) => Needle::Text(text.to_vec()),
        Some(Constant::Int(c)) => match u32::try_from(*c).ok().and_then(char::from_u32) {
            Some(ch) => Needle::Text(ch.to_string().into_bytes()),
            None => Needle::Value(needle),
        },
        _ => Needle::Value(needle),
    };
    Some((same_field(body, root(body, hay)), needle))
}

/// For a value read from a field, the first read of the same field of the same value in
/// the body, so that two reads of `this.name` count as one string; any other value itself.
fn same_field(body: &Body, v: ValueId) -> ValueId {
    let Some(Inst::Load { place, .. }) = body.def_inst(v) else { return v };
    let Place::Field { base, field } = *body.place(*place) else { return v };
    let (base, field) = (root(body, base), body.symbol(field));
    for inst in &body.insts {
        if let Inst::Load { dst, place } = inst
            && let Place::Field { base: b, field: f } = *body.place(*place)
            && root(body, b) == base
            && body.symbol(f) == field
        {
            return *dst;
        }
    }
    v
}

/// Whether a search is known to succeed by one of the probes: the same haystack, and the
/// same needle or a constant needle within a constant probe, as `'.'` within `"java."`.
fn covered(probed: &[(ValueId, Needle)], search: &(ValueId, Needle)) -> bool {
    probed.iter().any(|(hay, needle)| {
        *hay == search.0
            && match (needle, &search.1) {
                (Needle::Text(p), Needle::Text(n)) => {
                    !n.is_empty() && p.windows(n.len()).any(|w| w == n.as_slice())
                }
                (p, n) => p == n,
            }
    })
}

/// The searches a body asks whether they succeed: the haystacks and needles of `Contains`,
/// `Count`, `HasPrefix`, `HasSuffix`, `Cut` and of `contains`, `startsWith`, `endsWith`,
/// `matches`.
fn probed(body: &Body, guard: &[bool]) -> Vec<(ValueId, Needle)> {
    let mut out = Vec::new();
    for id in body.block_ids() {
        let calls = body
            .insts_of(id)
            .iter()
            .filter_map(|inst| match inst {
                Inst::Call(call) => Some(call),
                _ => None,
            })
            .chain(match &body.block(id).term {
                Terminator::Call { call, .. } => Some(call),
                _ => None,
            });
        for call in calls {
            let probe = match call.callee {
                Callee::Static(sym) => {
                    let name = body.symbol(sym).rsplit('.').next().unwrap_or("");
                    ["Contains", "Count", "HasPrefix", "HasSuffix", "Cut"].iter().any(|p| name.starts_with(p))
                }
                Callee::Virtual { selector, .. } => {
                    matches!(body.symbol(selector), "contains" | "startsWith" | "endsWith" | "matches")
                }
                _ => false,
            };
            // The same search elsewhere whose result is compared, as in
            // `while (s.lastIndexOf('.') >= 0) s = s.substring(0, s.lastIndexOf('.'))`.
            let compared =
                body.list(call.dsts).first().is_some_and(|d| guard.get(d.index()).copied().unwrap_or(false));
            let probe = probe || compared;
            if probe && let Some(h) = search(body, call) {
                out.push(h);
            }
        }
    }
    out
}

/// Whether the branch that leads to a block tests a parameter against a constant, or
/// switches on one: a function that returns a literal for parameters out of a range, as a
/// table lookup does in its default case, leaves it to its callers to stay in range.
fn range_checked(body: &Body, block: BlockId, params: &[Option<u16>]) -> bool {
    let param = |v: ValueId| params.get(root(body, v).index()).copied().flatten().is_some();
    // A parameter, or a field of one, as `switch (op->type)`.
    let is_param = |v: ValueId| {
        param(v)
            || matches!(body.def_inst(root(body, v)), Some(Inst::Load { place, .. })
                if matches!(*body.place(*place), Place::Field { base, .. } | Place::Deref(base) if param(base)))
    };
    let dom = Dominators::new(body);
    let mut b = block;
    for _ in 0..64 {
        let Some(up) = dom.idom(b) else { return false };
        match &body.block(up).term {
            Terminator::Switch { on, .. } => return is_param(*on),
            Terminator::Branch { cond, .. } => {
                return match body.def_inst(*cond) {
                    Some(Inst::Op {
                        op: OpKind::Eq | OpKind::Ne | OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge,
                        args,
                        ..
                    }) => {
                        let args = body.list(*args);
                        args.iter().any(|&a| is_param(a))
                            && args.iter().any(|&a| int_constant(body, a).is_some())
                    }
                    _ => false,
                };
            }
            _ => b = up,
        }
    }
    false
}

/// The blocks on every path from the entry to a return.
fn on_every_path(body: &Body) -> Vec<bool> {
    let dom = Dominators::new(body);
    let returns: Vec<BlockId> = body
        .block_ids()
        .filter(|&b| dom.is_reachable(b) && matches!(body.block(b).term, Terminator::Return(_)))
        .collect();
    body.block_ids()
        .map(|b| !returns.is_empty() && dom.is_reachable(b) && returns.iter().all(|&r| dom.dominates(b, r)))
        .collect()
}

/// Whether a parameter divides, indexes or is an argument of a call anywhere in a body.
fn params_matter(body: &Body, params: &[Option<u16>]) -> bool {
    let is_param = |v: ValueId| params.get(root(body, v).index()).copied().flatten().is_some();
    if !params.iter().any(Option::is_some) {
        return false;
    }
    body.block_ids().any(|id| {
        let call_args = |call: &tx0_ir::Call<Pooled>| body.list(call.args).iter().any(|&a| is_param(a));
        let in_term = matches!(&body.block(id).term, Terminator::Call { call, .. } if call_args(call));
        in_term
            || body.insts_of(id).iter().any(|inst| match inst {
                Inst::Op { op: OpKind::Div | OpKind::Rem, args, .. } => {
                    body.list(*args).get(1).is_some_and(|&d| is_param(d))
                }
                Inst::Load { place, .. } | Inst::Store { place, .. } => {
                    matches!(*body.place(*place), Place::Index { key: Some(k), .. } if is_param(k))
                }
                Inst::Call(call) => call_args(call),
                _ => false,
            })
    })
}

/// The parameter number of each entry parameter value, the receiver not counted.
fn param_numbers(body: &Body) -> Vec<Option<u16>> {
    let mut out = vec![None; body.values.len()];
    let Some(entry) = body.block_ids().next() else { return out };
    let mut n = 0u16;
    for (param, &value) in body.params.iter().zip(body.params_of(entry)) {
        match param.kind {
            ParamKind::Receiver => {}
            ParamKind::Positional => {
                out[value.index()] = Some(n);
                n += 1;
            }
            ParamKind::Rest => break,
        }
    }
    out
}

/// The number of parameters, the receiver not counted.
#[must_use]
pub fn arity(body: &Body) -> u16 {
    u16::try_from(body.params.iter().filter(|p| p.kind != ParamKind::Receiver).count()).unwrap_or(u16::MAX)
}

/// An integer constant: a literal, or the negation of one.
fn int_constant(body: &Body, v: ValueId) -> Option<i64> {
    let v = root(body, v);
    match body.def_inst(v)? {
        Inst::Const { value: Constant::Int(i), .. } => Some(*i),
        Inst::Op { op: OpKind::Neg, args, .. } => match body.list(*args) {
            [a] => match body.constant(*a)? {
                Constant::Int(i) => i.checked_neg(),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// See the [module documentation](self). Adds what it finds to `draft`.
#[allow(clippy::too_many_lines, reason = "one pass over the body for every kind of fact")]
pub fn analyze(body: &Body, lang: &dyn ValueLang, draft: &mut Draft) {
    let params = param_numbers(body);
    let guard = guarded(body);
    // Whether a block is on every path matters only where a parameter divides, indexes or
    // is passed on; most bodies have none of these, and skip the dominator tree.
    let every =
        if params_matter(body, &params) { on_every_path(body) } else { vec![false; body.blocks.len()] };
    let param_of = |v: ValueId| params.get(root(body, v).index()).copied().flatten();
    let unguarded = |v: ValueId| !guard.get(root(body, v).index()).copied().unwrap_or(true);
    let name_of = |v: ValueId| {
        body.value(root(body, v)).name.map(|s| body.symbol(s).to_owned()).filter(|n| !n.is_empty())
    };
    // The calls each result comes from: (record index, whether it has one result).
    let mut result_of: Vec<Option<u16>> = vec![None; body.values.len()];
    let arg_of = |a: ValueId| -> Arg {
        if let Some(i) = int_constant(body, a) {
            return Arg::Int(i);
        }
        if let Some(p) = param_of(a) {
            return Arg::Param(p);
        }
        if let Some(base) = length_of(body, a) {
            return match param_of(base) {
                Some(p) => Arg::LenOf(p),
                None => Arg::LenOfLocal(base.0),
            };
        }
        Arg::Local(root(body, a).0)
    };
    let probed = probed(body, &guard);
    // Calls first, so that events can name them.
    for id in body.block_ids() {
        let calls = body
            .insts_of(id)
            .iter()
            .zip(body.spans_of(id))
            .filter_map(|(inst, span)| match inst {
                Inst::Call(call) => Some((call, *span)),
                _ => None,
            })
            .chain(match &body.block(id).term {
                Terminator::Call { call, .. } => Some((call, body.block(id).term_span)),
                _ => None,
            });
        for (call, span) in calls {
            let args = body.list(call.args);
            let target = match lang.sentinel(body, &call.callee) {
                // `strings.Index(s, sep)` after `strings.Contains(s, sep)` or a count of
                // `sep` in `s` finds what it looks for.
                Some(_) if search(body, call).is_some_and(|h| covered(&probed, &h)) => continue,
                Some(name) => format!("{MINUS_ONE}{name}"),
                None => match lang.target(body, &call.callee, args.len()) {
                    Some(t) => t,
                    None => continue,
                },
            };
            let args: Vec<Arg> = args.iter().map(|&a| arg_of(a)).collect();
            let i = draft.call(call.site, &target, &args, every[id.index()], span);
            if let [dst] = body.list(call.dsts) {
                result_of[dst.index()] = Some(i);
            }
        }
    }
    let from_call = |v: ValueId| result_of.get(root(body, v).index()).copied().flatten();
    for id in body.block_ids() {
        let must = every[id.index()];
        for (inst, span) in body.insts_of(id).iter().zip(body.spans_of(id)) {
            divisions(body, inst, *span, must, lang, draft, &param_of, &unguarded, &from_call, &name_of);
            indexes(body, inst, *span, must, lang, draft, &param_of, &unguarded, &from_call, &name_of);
            if let Inst::Call(call) = inst {
                let positions = lang.index_args(body, &call.callee);
                let args = body.list(call.args);
                for &p in positions {
                    if let Some(&a) = args.get(p) {
                        bound(a, *span, must, lang, draft, &param_of, &unguarded, &from_call, &name_of);
                    }
                }
            }
            if let Inst::Op { op: OpKind::Slice, args, .. } = inst {
                for &a in body.list(*args).iter().skip(1) {
                    bound(a, *span, must, lang, draft, &param_of, &unguarded, &from_call, &name_of);
                }
            }
        }
        if lang.int_return()
            && let Terminator::Return(values) = &body.block(id).term
            && let [v] = body.list(*values)
            && let Some(c @ (0 | -1)) = int_constant(body, *v)
            && !range_checked(body, id, &params)
        {
            draft.fact(Fact::Returns { value: c });
        }
    }
}

#[allow(clippy::too_many_arguments, reason = "the shared views of the body")]
fn divisions(
    body: &Body,
    inst: &Inst<Pooled>,
    span: Span,
    must: bool,
    lang: &dyn ValueLang,
    draft: &mut Draft,
    param_of: &dyn Fn(ValueId) -> Option<u16>,
    unguarded: &dyn Fn(ValueId) -> bool,
    from_call: &dyn Fn(ValueId) -> Option<u16>,
    name_of: &dyn Fn(ValueId) -> Option<String>,
) {
    let Inst::Op { op: OpKind::Div | OpKind::Rem, args, .. } = inst else { return };
    let [_, divisor] = body.list(*args) else { return };
    if !unguarded(*divisor) {
        return;
    }
    if let Some(p) = param_of(*divisor) {
        if must && lang.int_param(usize::from(p)) {
            draft.latent(Latent { kind: IssueKind::DivZero, when: Cond::Zero(p) });
        }
    } else if let Some(site) = from_call(*divisor) {
        let name = name_of(*divisor).unwrap_or_default();
        draft.event(EventKind::DivZero, vec![Need::Returns { site, value: 0 }], &name, span);
    }
}

/// A bound of a slice or an index argument of a library call: -1 fails there, the length
/// does not.
#[allow(clippy::too_many_arguments, reason = "the shared views of the body")]
fn bound(
    value: ValueId,
    span: Span,
    must: bool,
    lang: &dyn ValueLang,
    draft: &mut Draft,
    param_of: &dyn Fn(ValueId) -> Option<u16>,
    unguarded: &dyn Fn(ValueId) -> bool,
    from_call: &dyn Fn(ValueId) -> Option<u16>,
    name_of: &dyn Fn(ValueId) -> Option<String>,
) {
    if !unguarded(value) {
        return;
    }
    if let Some(i) = param_of(value) {
        if must && lang.int_param(usize::from(i)) {
            draft.latent(Latent { kind: IssueKind::OutOfBounds, when: Cond::Negative(i) });
        }
    } else if let Some(site) = from_call(value) {
        let name = name_of(value).unwrap_or_default();
        draft.event(EventKind::OutOfBounds, vec![Need::Returns { site, value: -1 }], &name, span);
    }
}

#[allow(clippy::too_many_arguments, reason = "the shared views of the body")]
fn indexes(
    body: &Body,
    inst: &Inst<Pooled>,
    span: Span,
    must: bool,
    lang: &dyn ValueLang,
    draft: &mut Draft,
    param_of: &dyn Fn(ValueId) -> Option<u16>,
    unguarded: &dyn Fn(ValueId) -> bool,
    from_call: &dyn Fn(ValueId) -> Option<u16>,
    name_of: &dyn Fn(ValueId) -> Option<String>,
) {
    let (Inst::Load { place, .. } | Inst::Store { place, .. }) = inst else { return };
    let Place::Index { base, key: Some(key) } = *body.place(*place) else { return };
    if !unguarded(key) || !lang.indexes_sequence(body, base) {
        return;
    }
    if let Some(i) = param_of(key) {
        if must && lang.int_param(usize::from(i)) {
            draft.latent(Latent { kind: IssueKind::OutOfBounds, when: Cond::Negative(i) });
            if let Some(a) = param_of(base) {
                draft.latent(Latent {
                    kind: IssueKind::OutOfBounds,
                    when: Cond::PastEnd { index: i, array: a },
                });
            }
        }
    } else if let Some(site) = from_call(key) {
        let name = name_of(key).unwrap_or_default();
        draft.event(EventKind::OutOfBounds, vec![Need::Returns { site, value: -1 }], &name, span);
    }
}

/// A [`ValueLang`] for a language whose taint analysis already names call targets: types
/// of parameters as the pack reads them from the syntax, and targets as its
/// [`tx0_taint::Lang`] names them.
pub struct Named<'l> {
    pub lang: &'l dyn tx0_taint::Lang,
    /// Per parameter, the receiver not counted: whether its type is an integer.
    pub int_params: Vec<bool>,
    pub int_return: bool,
    /// Per parameter, the receiver not counted: whether it is an array, a slice or a
    /// string, which an index reads within bounds or fails.
    pub sequence_params: Vec<bool>,
    /// Every index of the language reads an array, as in Java.
    pub all_sequences: bool,
    /// Library functions (static names) and methods (selectors) that return -1 when they
    /// find nothing.
    pub sentinels: &'static [&'static str],
    /// Methods, by selector, with the positions of their arguments that index the receiver.
    pub index_methods: &'static [(&'static str, &'static [usize])],
}

impl std::fmt::Debug for Named<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Named").field("int_params", &self.int_params).finish_non_exhaustive()
    }
}

impl Named<'_> {
    /// The type of a receiver as the taint language names it: of a parameter, a local
    /// variable with a declared type, or an allocation.
    fn type_of(&self, body: &Body, v: ValueId) -> Option<String> {
        let v = root(body, v);
        if let Some(entry) = body.block_ids().next()
            && let Some(i) = body.params_of(entry).iter().position(|&p| p == v)
        {
            return self.lang.param(i).0;
        }
        if let Some(Inst::Alloc { ty: Some(ty), .. }) = body.def_inst(v) {
            return self.lang.type_named(body.symbol(*ty));
        }
        let name = body.value(v).name.map(|s| body.symbol(s))?;
        self.lang.local_type(name)
    }
}

impl ValueLang for Named<'_> {
    fn int_param(&self, index: usize) -> bool {
        self.int_params.get(index).copied().unwrap_or(false)
    }

    fn int_return(&self) -> bool {
        self.int_return
    }

    fn indexes_sequence(&self, body: &Body, base: ValueId) -> bool {
        if self.all_sequences {
            return true;
        }
        let base = root(body, base);
        let params = param_numbers(body);
        if let Some(Some(p)) = params.get(base.index()) {
            return self.sequence_params.get(usize::from(*p)).copied().unwrap_or(false);
        }
        match body.def_inst(base) {
            Some(Inst::Alloc { ty: Some(ty), .. }) => body.symbol(*ty).starts_with('['),
            Some(Inst::Op { op: OpKind::Slice, .. }) => true,
            _ => false,
        }
    }

    fn target(&self, body: &Body, callee: &Callee, arity: usize) -> Option<String> {
        match *callee {
            Callee::Static(sym) => {
                let symbol = body.symbol(sym);
                if self.lang.static_key(symbol).ends_with(".<init>") {
                    return None;
                }
                self.lang.target(tx0_taint::Target::Static(symbol), arity)
            }
            Callee::Virtual { receiver, selector } => {
                let ty = self.type_of(body, receiver);
                self.lang.target(
                    tx0_taint::Target::Virtual { ty: ty.as_deref(), selector: body.symbol(selector) },
                    arity,
                )
            }
            Callee::Value(_) | Callee::Unknown(_) => None,
        }
    }

    fn sentinel(&self, body: &Body, callee: &Callee) -> Option<String> {
        match *callee {
            Callee::Static(sym) => {
                let name = body.symbol(sym);
                self.sentinels.contains(&name).then(|| name.to_owned())
            }
            Callee::Virtual { selector, .. } => {
                let name = body.symbol(selector);
                self.sentinels.contains(&name).then(|| name.to_owned())
            }
            Callee::Value(_) | Callee::Unknown(_) => None,
        }
    }

    fn index_args(&self, body: &Body, callee: &Callee) -> &'static [usize] {
        let Callee::Virtual { selector, .. } = *callee else { return &[] };
        let name = body.symbol(selector);
        self.index_methods.iter().find(|(m, _)| *m == name).map_or(&[], |(_, p)| p)
    }
}
