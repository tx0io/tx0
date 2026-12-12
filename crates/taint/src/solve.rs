//! Composing flow records bottom-up over the call graph: which input reaches which sink.
//!
//! Every function reachable from the checked file gets a summary, computed from its record
//! and the summaries of its callees by the interprocedural scheduler, callees first and
//! cycles to a fixed point:
//!
//! - per result, and per whether what comes back must be a part (see [`PART`]), the ways a
//!   value reaches it: input read in the function or a callee, with the trace from there,
//!   or a parameter, with whether what enters must be a part and the hops in between;
//! - per parameter, the first sink that what enters there reaches, with the hops on the
//!   way and whether it must be a part.
//!
//! A caller substitutes the values it passes for the parameters of a callee's summary, so
//! flows are followed through any number of calls, without a bound on depth. Findings start
//! in the functions of the checked file that read input themselves, see [`crate::eval`],
//! and are reported at the sink if that is in the checked file, else at the call through
//! which the input leaves it.

use std::collections::HashMap;
use std::sync::Arc;

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_interproc::{
    Bodies, CallGraph, CallTargets, CalleeSummaries, Components, Domain, FuncNode, Store, Targets,
};
use tx0_ir::FuncKey;
use tx0_summary::Component;

use crate::eval::{Env, Fid, Flow, Hop, Options, Step};
use crate::model::Kinds;
use crate::record::{CHECK_NONE, CHECK_THROWS, FlowFn, NEED, Origin, PART, Tok, UNKNOWN};

/// A sequence of hops that callers extend at both ends without copying it: traces grow
/// by one call at a time and are shared by every summary that reaches the same point.
#[derive(Clone, Debug, Default)]
struct Trace(Option<Arc<Rope>>);

#[derive(Debug)]
struct Rope {
    len: u32,
    /// Hashes of the sequence of hops, which do not depend on how it was put together.
    hash: [u64; 2],
    /// The bases of the hashes to the power of `len`.
    pow: [u64; 2],
    part: Part,
}

#[derive(Debug)]
enum Part {
    Hop(Hop),
    Cat(Arc<Rope>, Arc<Rope>),
}

/// Ropes are built one hop at a time, so they can be as deep as they are long; dropping one
/// recursively would overflow the stack on a long chain of calls. The parts nothing else
/// shares are taken apart here with a stack of their own.
impl Drop for Rope {
    fn drop(&mut self) {
        let Part::Cat(..) = self.part else { return };
        let empty = || Part::Hop(Hop { file: 0, anchor: 0, what: Step::Source });
        let mut stack = Vec::new();
        if let Part::Cat(a, b) = std::mem::replace(&mut self.part, empty()) {
            stack.extend([a, b]);
        }
        while let Some(rope) = stack.pop() {
            if let Ok(mut rope) = Arc::try_unwrap(rope)
                && let Part::Cat(a, b) = std::mem::replace(&mut rope.part, empty())
            {
                stack.extend([a, b]);
            }
        }
    }
}

/// How many origins inside one another a summary follows, as in a chain of calls on the
/// result of the one before; deeper ones are taken for no flow, since each level is a few
/// frames of the stack.
const MAX_ORIGIN_DEPTH: u32 = 256;

const BASES: [u64; 2] = [0x9e37_79b9_7f4a_7c15, 0xc2b2_ae3d_27d4_eb4f];

fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn hop_hash(hop: &Hop) -> u64 {
    let (tag, key) = match &hop.what {
        Step::Source => (0u64, ""),
        Step::Call(k) => (1, k.as_str()),
        Step::Return(k) => (2, k.as_str()),
        Step::Sink(k) => (3, k.as_str()),
    };
    let mut h = mix(u64::from(hop.file) << 32 | u64::from(hop.anchor)) ^ tag;
    for chunk in key.as_bytes().chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        h = mix(h ^ u64::from_le_bytes(word));
    }
    mix(h ^ key.len() as u64)
}

impl Trace {
    fn hop(hop: Hop) -> Self {
        let h = hop_hash(&hop);
        Self(Some(Arc::new(Rope { len: 1, hash: [h, h.rotate_left(32)], pow: BASES, part: Part::Hop(hop) })))
    }

    /// `self` followed by `other`.
    fn then(&self, other: &Self) -> Self {
        match (&self.0, &other.0) {
            (None, _) => other.clone(),
            (_, None) => self.clone(),
            (Some(a), Some(b)) => {
                let f = |i: usize| a.hash[i].wrapping_mul(b.pow[i]).wrapping_add(b.hash[i]);
                let p = |i: usize| a.pow[i].wrapping_mul(b.pow[i]);
                Self(Some(Arc::new(Rope {
                    len: a.len + b.len,
                    hash: [f(0), f(1)],
                    pow: [p(0), p(1)],
                    part: Part::Cat(a.clone(), b.clone()),
                })))
            }
        }
    }

    fn len(&self) -> u32 {
        self.0.as_ref().map_or(0, |r| r.len)
    }

    fn push(&self, hop: Hop) -> Self {
        self.then(&Self::hop(hop))
    }

    fn last(&self) -> Option<&Hop> {
        let mut r = self.0.as_deref()?;
        loop {
            match &r.part {
                Part::Hop(h) => return Some(h),
                Part::Cat(_, b) => r = b,
            }
        }
    }

    fn to_vec(&self) -> Vec<Hop> {
        let mut out = Vec::with_capacity(self.0.as_ref().map_or(0, |r| r.len as usize));
        let mut stack: Vec<&Rope> = self.0.as_deref().into_iter().collect();
        while let Some(r) = stack.pop() {
            match &r.part {
                Part::Hop(h) => out.push(h.clone()),
                Part::Cat(a, b) => {
                    stack.push(b);
                    stack.push(a);
                }
            }
        }
        out
    }

    fn write(&self, h: &mut StableHasher) {
        match &self.0 {
            None => h.write(&0u32),
            Some(r) => {
                h.write(&r.len);
                h.write(&r.hash[0]);
                h.write(&r.hash[1]);
            }
        }
    }
}

impl PartialEq for Trace {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                Arc::ptr_eq(a, b) || (a.len == b.len && a.hash == b.hash && self.to_vec() == other.to_vec())
            }
            _ => false,
        }
    }
}

impl Eq for Trace {}

/// One way a value reaches a point of a function.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Alt {
    /// Input read in the function or one of its callees, with the trace from it.
    Input(Trace),
    /// What enters through parameter `param`, which must be a part if `need`, with the
    /// hops from entering the function to the point.
    Param { param: u16, need: bool, inner: Trace },
}

impl Alt {
    fn same_way(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Input(_), Self::Input(_)) => true,
            (Self::Param { param: a, need: n, .. }, Self::Param { param: b, need: m, .. }) => {
                a == b && n == m
            }
            _ => false,
        }
    }
}

/// Adds `alt` unless a way of the same kind is listed: the first found stays.
fn push_alt(out: &mut Vec<Alt>, alt: Alt) {
    if !out.iter().any(|a| a.same_way(&alt)) {
        out.push(alt);
    }
}

/// Whether `new` is a better way to a sink than `old`: a shorter trace, so that a sink
/// found through more calls never changes how one reached through fewer is reported.
fn shorter(new: &(Trace, bool), old: Option<&(Trace, bool)>) -> bool {
    old.is_none_or(|old| new.0.len() < old.0.len())
}

/// The summary of one function for one kind of sink. See the [module documentation](self).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sum {
    /// The key and the parameters of the function, without flows: what a caller needs to
    /// match its arguments to parameters.
    shape: FlowFn,
    /// Per result: the ways for what comes back need not be a part, and must be one.
    returns: Vec<[Vec<Alt>; 2]>,
    /// Per parameter.
    sinks: Vec<Option<(Trace, bool)>>,
    /// How the function answers a check, see [`FlowFn::check`], and per parameter whether
    /// it checks the parameter for this kind of sink, itself or through the checks it
    /// calls.
    check: u8,
    checks: Vec<bool>,
    /// The fingerprint of the above.
    print: Fingerprint,
}

/// The fingerprint of the components a taint summary does not have.
static NO_TAINT: std::sync::LazyLock<Fingerprint> =
    std::sync::LazyLock::new(|| StableHasher::new("tx0 taint sum v2").finish());

impl Default for Sum {
    fn default() -> Self {
        Self::new(FlowFn::default(), Vec::new(), Vec::new(), CHECK_NONE, Vec::new())
    }
}

impl Sum {
    fn new(
        shape: FlowFn,
        returns: Vec<[Vec<Alt>; 2]>,
        sinks: Vec<Option<(Trace, bool)>>,
        check: u8,
        checks: Vec<bool>,
    ) -> Self {
        let mut sum = Self { shape, returns, sinks, check, checks, print: *NO_TAINT };
        sum.print = sum.compute_print();
        sum
    }

    fn compute_print(&self) -> Fingerprint {
        let mut h = StableHasher::new("tx0 taint sum v2");
        h.write(&self.shape.key);
        h.write(&self.shape.params);
        h.write(&self.shape.has_receiver);
        h.write(&self.shape.rest);
        h.write(&self.returns.len());
        for pair in &self.returns {
            for alts in pair {
                h.write(&alts.len());
                for a in alts {
                    match a {
                        Alt::Input(trace) => {
                            h.write(&0u8);
                            trace.write(&mut h);
                        }
                        Alt::Param { param, need, inner } => {
                            h.write(&1u8);
                            h.write(param);
                            h.write(need);
                            inner.write(&mut h);
                        }
                    }
                }
            }
        }
        h.write(&self.sinks.len());
        for s in &self.sinks {
            match s {
                None => h.write(&0u8),
                Some((trace, need)) => {
                    h.write(&1u8);
                    trace.write(&mut h);
                    h.write(need);
                }
            }
        }
        h.write(&self.check);
        h.write(&self.checks.len());
        for c in &self.checks {
            h.write(c);
        }
        h.finish()
    }
}

impl Components for Sum {
    fn fingerprint(&self, component: Component) -> Fingerprint {
        if component == Component::Taint { self.print } else { *NO_TAINT }
    }
}

/// A function as the scheduler hands it to the domain: its record and the functions each
/// of its calls may reach, in the order the language pack resolves them.
#[derive(Debug)]
pub struct Node {
    fid: Fid,
    rec: Arc<FlowFn>,
    targets: Vec<Vec<FuncKey>>,
}

impl Node {
    /// The size of the function for the work of solving it: its records and call targets.
    fn size(&self) -> u64 {
        let rec = &self.rec;
        let records = rec.origins.len()
            + rec.returns.iter().map(Vec::len).sum::<usize>()
            + rec.sinks.len()
            + rec.calls.len();
        let targets: usize = self.targets.iter().map(Vec::len).sum();
        1 + (records + targets) as u64
    }
}

/// Whether input reaching `t` must still be a part, given whether it must be one at `t`:
/// a part taken on the way satisfies the need, unless the value went through an unknown
/// call before, see [`NEED`].
fn still_needed(need: bool, t: Tok) -> bool {
    t.feats & NEED != 0 || (need && t.feats & PART == 0)
}

/// The analysis of one function, reading the summaries of its callees through `callee`.
struct Func<'a> {
    node: &'a Node,
    kind: u16,
    options: Options,
    callee: &'a dyn Fn(&FuncKey) -> Option<&'a Sum>,
    /// By origin and whether what reaches it must be a part, see [`Func::slot`].
    memo: Vec<Option<Vec<Alt>>>,
    busy: Vec<bool>,
    /// Origins being followed inside one another, against [`MAX_ORIGIN_DEPTH`].
    depth: u32,
    /// Per origin, whether a check of a callee holds for it, see [`Func::find_checked`].
    checked: Vec<bool>,
}

impl<'a> Func<'a> {
    fn rec(&self) -> &'a FlowFn {
        &self.node.rec
    }

    fn usable(&self, t: Tok) -> bool {
        t.removed & self.kind == 0
            && (self.options.through_unknown || t.feats & UNKNOWN == 0)
            && !self.checked.get(usize::from(t.origin)).copied().unwrap_or(false)
    }

    /// The origins a check of a callee holds for: what is passed for a parameter that the
    /// callee checks, where the call's result is tested or the callee throws when the check
    /// fails. As for checks in the body, the check holds wherever the value is used.
    fn find_checked(&mut self) {
        let rec = self.rec();
        let node = self.node;
        let mut checked = vec![false; rec.origins.len()];
        for (ci, c) in rec.calls.iter().enumerate() {
            for g in node.targets.get(ci).map_or(&[][..], Vec::as_slice) {
                let Some(s) = (self.callee)(g) else { continue };
                if s.check == CHECK_NONE || (s.check != CHECK_THROWS && !c.tested) {
                    continue;
                }
                for (k, (position, _)) in self.positions(ci).into_iter().enumerate() {
                    let Some(j) = s.shape.param_of(position) else { continue };
                    if !s.checks.get(usize::from(j)).copied().unwrap_or(false) {
                        continue;
                    }
                    for &o in c.checkable.get(k).map_or(&[][..], Vec::as_slice) {
                        if let Some(slot) = checked.get_mut(usize::from(o)) {
                            *slot = true;
                        }
                    }
                }
            }
        }
        self.checked = checked;
    }

    /// Per parameter, whether the function checks it for this kind: itself, or by passing
    /// it to a check whose answer it gives back, or to a check that throws.
    fn param_checks(&self) -> Vec<bool> {
        let rec = self.rec();
        if rec.check == CHECK_NONE {
            return Vec::new();
        }
        let mut out: Vec<bool> = (0..usize::from(rec.params))
            .map(|p| rec.checks.get(p).is_some_and(|&k| k & self.kind != 0))
            .collect();
        for (o, checked) in rec.origins.iter().zip(&self.checked) {
            if let (Origin::Param(p), true) = (o, checked)
                && let Some(slot) = out.get_mut(usize::from(*p))
            {
                *slot = true;
            }
        }
        out
    }

    fn hop(&self, anchors: &[u32], i: usize, what: Step) -> Hop {
        Hop { file: self.node.fid.0, anchor: anchors.get(i).copied().unwrap_or(0), what }
    }

    fn step(&self, anchors: &[u32], i: usize, what: Step) -> Trace {
        Trace::hop(self.hop(anchors, i, what))
    }

    /// The ways the values `toks` describe come about, in the order the composition tries
    /// them, given whether what reaches the point must be a part.
    fn alts(&mut self, toks: &[Tok], need: bool) -> Vec<Alt> {
        let mut out = Vec::new();
        for &t in toks {
            if !self.usable(t) {
                continue;
            }
            for a in self.origin(t.origin, still_needed(need, t)) {
                push_alt(&mut out, a);
            }
        }
        out
    }

    fn slot(origin: u16, need: bool) -> usize {
        usize::from(origin) * 2 + usize::from(need)
    }

    fn origin(&mut self, origin: u16, need: bool) -> Vec<Alt> {
        let slot = Self::slot(origin, need);
        if slot >= self.memo.len() {
            return Vec::new();
        }
        if let Some(known) = &self.memo[slot] {
            return known.clone();
        }
        if self.busy[slot] || self.depth >= MAX_ORIGIN_DEPTH {
            return Vec::new();
        }
        self.busy[slot] = true;
        self.depth += 1;
        let out = self.origin_uncached(origin, need);
        self.depth -= 1;
        self.busy[slot] = false;
        self.memo[slot] = Some(out.clone());
        out
    }

    fn origin_uncached(&mut self, origin: u16, need: bool) -> Vec<Alt> {
        let rec = self.rec();
        match rec.origins.get(usize::from(origin)) {
            None => Vec::new(),
            Some(Origin::Input) if need => Vec::new(),
            Some(Origin::Input) => {
                vec![Alt::Input(self.step(&rec.origin_anchors, usize::from(origin), Step::Source))]
            }
            Some(&Origin::Param(i)) => vec![Alt::Param { param: i, need, inner: Trace::default() }],
            Some(&Origin::Ret { call, result }) => self.ret(call, result, need),
        }
    }

    /// The tokens a call passes on as its result when nothing describes the callee.
    fn fallback(&self, call: u16) -> Vec<Tok> {
        let c = &self.rec().calls[usize::from(call)];
        if c.target.starts_with('~') {
            return c.receiver.clone();
        }
        if !self.options.through_unknown {
            return Vec::new();
        }
        c.receiver
            .iter()
            .chain(c.args.iter().flatten())
            .map(|t| Tok { feats: t.feats | UNKNOWN, ..*t })
            .collect()
    }

    fn ret(&mut self, call: u16, result: u16, need: bool) -> Vec<Alt> {
        let rec = self.rec();
        let ci = usize::from(call);
        let Some(c) = rec.calls.get(ci) else { return Vec::new() };
        let node = self.node;
        let targets = node.targets.get(ci).map_or(&[][..], Vec::as_slice);
        if targets.is_empty() {
            let toks = self.fallback(call);
            let guessed = !c.target.starts_with('~');
            return self.alts(&toks, need || guessed);
        }
        let mut out = Vec::new();
        for g in targets {
            let Some(s) = (self.callee)(g) else { continue };
            let Some(pair) = s.returns.get(usize::from(result)) else { continue };
            let key = &s.shape.key;
            for a in &pair[usize::from(need)] {
                match a {
                    Alt::Input(trace) => {
                        let back = self.hop(&rec.call_anchors, ci, Step::Return(key.clone()));
                        push_alt(&mut out, Alt::Input(trace.push(back)));
                    }
                    Alt::Param { param, need: entering, inner } => {
                        let mid = self
                            .step(&rec.call_anchors, ci, Step::Call(key.clone()))
                            .then(inner)
                            .push(self.hop(&rec.call_anchors, ci, Step::Return(key.clone())));
                        for toks in s.shape.param_inputs(c, *param) {
                            for a2 in self.alts(toks, *entering) {
                                let a2 = match a2 {
                                    Alt::Input(trace) => Alt::Input(trace.then(&mid)),
                                    Alt::Param { param, need, inner } => {
                                        Alt::Param { param, need, inner: inner.then(&mid) }
                                    }
                                };
                                push_alt(&mut out, a2);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Per parameter, whether `toks` carry it, and if so, whether what enters there must be
    /// a part given whether it must be one here; not having to be one wins.
    fn carried(&mut self, toks: &[Tok], need: bool) -> Vec<Option<bool>> {
        let mut out = vec![None; usize::from(self.rec().params)];
        for a in self.alts(toks, need) {
            if let Alt::Param { param, need: n, .. } = a
                && let Some(slot) = out.get_mut(usize::from(param))
            {
                *slot = Some(*slot != Some(false) && n);
            }
        }
        out
    }

    /// The positions of a call: the receiver, then the arguments.
    fn positions(&self, ci: usize) -> Vec<(Option<usize>, &'a [Tok])> {
        let c = &self.rec().calls[ci];
        std::iter::once((None, c.receiver.as_slice()))
            .chain(c.args.iter().enumerate().map(|(k, a)| (Some(k), a.as_slice())))
            .collect()
    }

    /// Per parameter, the sink what enters there reaches with the shortest trace, the
    /// first of those, with the hops from entering and whether it must be a part.
    fn param_sinks(&mut self) -> Vec<Option<(Trace, bool)>> {
        let rec = self.rec();
        let mut best: Vec<Option<(Trace, bool)>> = vec![None; usize::from(rec.params)];
        for (i, s) in rec.sinks.iter().enumerate() {
            if s.kinds & self.kind == 0 {
                continue;
            }
            let carried = self.carried(&s.toks, false);
            if carried.iter().all(Option::is_none) {
                continue;
            }
            let hop = self.step(&rec.sink_anchors, i, Step::Sink(s.callee.clone()));
            for (slot, need) in best.iter_mut().zip(carried) {
                if let Some(need) = need
                    && slot.is_none()
                {
                    *slot = Some((hop.clone(), need));
                }
            }
        }
        let node = self.node;
        for ci in 0..rec.calls.len() {
            for (position, toks) in self.positions(ci) {
                if toks.is_empty() {
                    continue;
                }
                let mut carried = [None, None];
                for h in node.targets.get(ci).map_or(&[][..], Vec::as_slice) {
                    let Some(s) = (self.callee)(h) else { continue };
                    let Some(j) = s.shape.param_of(position) else { continue };
                    let Some(Some((rest, inner))) = s.sinks.get(usize::from(j)) else { continue };
                    let len = rest.len() + 1;
                    if best.iter().all(|b| b.as_ref().is_some_and(|b| b.0.len() <= len)) {
                        continue;
                    }
                    let carried =
                        carried[usize::from(*inner)].get_or_insert_with(|| self.carried(toks, *inner));
                    let mut path = None;
                    for (slot, need) in best.iter_mut().zip(carried.iter()) {
                        let Some(need) = *need else { continue };
                        if slot.as_ref().is_some_and(|b| b.0.len() <= len) {
                            continue;
                        }
                        let path = path.get_or_insert_with(|| {
                            self.step(&rec.call_anchors, ci, Step::Call(s.shape.key.clone())).then(rest)
                        });
                        *slot = Some((path.clone(), need));
                    }
                }
            }
        }
        best
    }

    fn summary(&mut self) -> Sum {
        let rec = self.rec();
        let returns =
            rec.returns.iter().map(|toks| [self.alts(toks, false), self.alts(toks, true)]).collect();
        let sinks = self.param_sinks();
        let checks = self.param_checks();
        let check = if checks.iter().any(|&c| c) { rec.check } else { CHECK_NONE };
        let checks = if check == CHECK_NONE { Vec::new() } else { checks };
        let shape = FlowFn {
            key: rec.key.clone(),
            params: rec.params,
            has_receiver: rec.has_receiver,
            rest: rec.rest,
            ..FlowFn::default()
        };
        Sum::new(shape, returns, sinks, check, checks)
    }

    /// A trace from input to the values `toks` describe in a function entered from nowhere.
    fn input(&mut self, toks: &[Tok], need: bool) -> Option<Trace> {
        self.alts(toks, need).into_iter().find_map(|a| match a {
            Alt::Input(trace) => Some(trace),
            Alt::Param { .. } => None,
        })
    }

    /// The flows from input this function reads to sinks, here or in callees: one per
    /// anchor, the first found.
    fn findings(&mut self, file: u32, out: &mut Vec<Flow>) {
        let rec = self.rec();
        let push = |out: &mut Vec<Flow>, anchor: u32, sink: &str, trace: &Trace| {
            if !out.iter().any(|f| f.anchor == anchor) {
                out.push(Flow { anchor, sink: sink.to_owned(), trace: trace.to_vec() });
            }
        };
        for (i, s) in rec.sinks.iter().enumerate() {
            if s.kinds & self.kind == 0 {
                continue;
            }
            if let Some(trace) = self.input(&s.toks, false) {
                let hop = self.hop(&rec.sink_anchors, i, Step::Sink(s.callee.clone()));
                let anchor = hop.anchor;
                push(out, anchor, &s.callee, &trace.push(hop));
            }
        }
        let node = self.node;
        for ci in 0..rec.calls.len() {
            for (position, toks) in self.positions(ci) {
                if toks.is_empty() {
                    continue;
                }
                let Some(source) = self.input(toks, false) else { continue };
                for h in node.targets.get(ci).map_or(&[][..], Vec::as_slice) {
                    let Some(s) = (self.callee)(h) else { continue };
                    let Some(j) = s.shape.param_of(position) else { continue };
                    let Some(Some((rest, need))) = s.sinks.get(usize::from(j)) else { continue };
                    let source = if *need { self.input(toks, true) } else { Some(source.clone()) };
                    let Some(source) = source else { continue };
                    let call = self.hop(&rec.call_anchors, ci, Step::Call(s.shape.key.clone()));
                    let call_anchor = call.anchor;
                    let trace = source.push(call).then(rest);
                    let (anchor, sink) = match trace.last() {
                        Some(Hop { file: f2, anchor, what: Step::Sink(callee) }) if *f2 == file => {
                            (*anchor, callee)
                        }
                        Some(Hop { what: Step::Sink(callee), .. }) => (call_anchor, callee),
                        _ => continue,
                    };
                    push(out, anchor, sink, &trace);
                }
            }
        }
    }
}

struct TaintDomain {
    kind: u16,
    options: Options,
}

impl TaintDomain {
    fn func<'a>(&self, node: &'a Node, callee: &'a dyn Fn(&FuncKey) -> Option<&'a Sum>) -> Func<'a> {
        let slots = node.rec.origins.len() * 2;
        let mut f = Func {
            node,
            kind: self.kind,
            options: self.options,
            callee,
            memo: vec![None; slots],
            busy: vec![false; slots],
            depth: 0,
            checked: Vec::new(),
        };
        f.find_checked();
        f
    }
}

impl Domain for TaintDomain {
    type Input = Node;
    type Out = Sum;

    fn analyze(&self, node: &Node, callees: &dyn CalleeSummaries<Sum>) -> Sum {
        let get = |k: &FuncKey| callees.summary(k, Component::Taint);
        self.func(node, &get).summary()
    }

    fn initial(&self, _: &FuncKey) -> Sum {
        Sum::default()
    }

    /// Keeps the ways and sinks found before and adds new ones, replacing a trace only by a
    /// shorter one: there are finitely many ways and traces only get shorter, so a cycle
    /// settles.
    fn widen(&self, _: &FuncKey, previous: &Sum, next: Sum) -> Sum {
        let mut out = previous.clone();
        out.shape = next.shape;
        if out.returns.len() < next.returns.len() {
            out.returns.resize_with(next.returns.len(), Default::default);
        }
        for (mine, theirs) in out.returns.iter_mut().zip(next.returns) {
            for (m, t) in mine.iter_mut().zip(theirs) {
                for a in t {
                    push_alt(m, a);
                }
            }
        }
        if out.sinks.len() < next.sinks.len() {
            out.sinks.resize(next.sinks.len(), None);
        }
        for (mine, theirs) in out.sinks.iter_mut().zip(next.sinks) {
            if let Some(theirs) = theirs
                && shorter(&theirs, mine.as_ref())
            {
                *mine = Some(theirs);
            }
        }
        // A check found once stays: summaries of a cycle only grow.
        let check = if out.check == CHECK_NONE { next.check } else { out.check };
        let mut checks = out.checks;
        if checks.len() < next.checks.len() {
            checks.resize(next.checks.len(), false);
        }
        for (mine, theirs) in checks.iter_mut().zip(next.checks) {
            *mine |= theirs;
        }
        Sum::new(out.shape, out.returns, out.sinks, check, checks)
    }

    fn top(&self, _: &FuncKey) -> Sum {
        Sum::default()
    }
}

struct Nodes(HashMap<FuncKey, Node>);

impl Bodies<Node> for Nodes {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Node)) -> bool {
        self.0.get(func).map(f).is_some()
    }
}

/// The key of a function in the call graph of one composition; sorts as the function does.
fn key_of(f: Fid) -> FuncKey {
    FuncKey { package: hex(f.0), path: hex(f.1) }
}

/// `n` in hexadecimal with eight digits, which sorts as the number does.
fn hex(n: u32) -> Box<str> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let digits: String = (0..8).rev().map(|i| char::from(DIGITS[(n >> (i * 4)) as usize & 15])).collect();
    digits.into_boxed_str()
}

/// The functions reachable from those of a file that read input, which are the starts,
/// and their call graph: the same for every kind of sink.
struct Walk {
    key: Option<[u64; 3]>,
    held_readers: bool,
    nodes: Nodes,
    starts: Vec<FuncKey>,
    graph: CallGraph,
}

thread_local! {
    /// The walk of the file the rules of this thread check: its rules run one after another
    /// and share the dependencies the first one records, see [`Env::walk`].
    static WALK: std::cell::RefCell<Option<std::rc::Rc<Walk>>> = const { std::cell::RefCell::new(None) };
}

fn walk<E: Env>(env: &mut E, file: u32, count: u32, held_readers: bool) -> std::rc::Rc<Walk> {
    let key = env.walk(file);
    if let Some(key) = key
        && let Some(known) = WALK.with_borrow(|w| {
            w.as_ref().filter(|w| w.key == Some(key) && w.held_readers == held_readers).cloned()
        })
    {
        return known;
    }
    let walk = std::rc::Rc::new(walk_uncached(env, file, count, key, held_readers));
    WALK.with_borrow_mut(|w| *w = key.is_some().then(|| walk.clone()));
    walk
}

fn walk_uncached<E: Env>(
    env: &mut E,
    file: u32,
    count: u32,
    key: Option<[u64; 3]>,
    held_readers: bool,
) -> Walk {
    // The functions reachable from those of the file that read input, with their targets.
    let mut nodes: HashMap<FuncKey, Node> = HashMap::new();
    let mut starts: Vec<FuncKey> = Vec::new();
    let mut work: Vec<Fid> = Vec::new();
    for index in 0..count {
        let f = (file, index);
        if let Some(rec) = env.record(f)
            && (rec.origins.contains(&Origin::Input) || held_readers && calls_a_reader_of_input(env, f, &rec))
        {
            starts.push(key_of(f));
            work.push(f);
        }
    }
    if starts.is_empty() {
        return Walk { key, held_readers, nodes: Nodes(HashMap::new()), starts, graph: CallGraph::new() };
    }
    while let Some(f) = work.pop() {
        tx0_budget::check();
        let key = key_of(f);
        if nodes.contains_key(&key) {
            continue;
        }
        let Some(rec) = env.record(f) else { continue };
        let mut targets = Vec::with_capacity(rec.calls.len());
        // A call matters only if what it returns is used or something is passed to it.
        let mut used = vec![false; rec.calls.len()];
        for o in &rec.origins {
            if let Origin::Ret { call, .. } = *o
                && let Some(u) = used.get_mut(usize::from(call))
            {
                *u = true;
            }
        }
        for (c, used) in rec.calls.iter().zip(used) {
            if !used && c.receiver.is_empty() && c.args.iter().all(Vec::is_empty) {
                targets.push(Vec::new());
                continue;
            }
            let found = env.resolve(f, c.target.trim_start_matches('~'));
            let mut keys = Vec::with_capacity(found.len());
            for g in found {
                if env.record(g).is_some() {
                    keys.push(key_of(g));
                    work.push(g);
                }
            }
            targets.push(keys);
        }
        nodes.insert(key, Node { fid: f, rec, targets });
    }

    let graph = graph_of(&nodes, |_| true);
    Walk { key, held_readers, nodes: Nodes(nodes), starts, graph }
}

/// Whether a function calls a method on a value it holds whose result is input the method
/// reads itself, as `c.Param("code")` of a context type of the project that holds the
/// request: such a function starts flows though it reads no input of its own.
fn calls_a_reader_of_input<E: Env>(env: &mut E, f: Fid, rec: &FlowFn) -> bool {
    rec.calls.iter().filter(|c| !c.receiver.is_empty()).any(|c| {
        env.resolve(f, c.target.trim_start_matches('~'))
            .into_iter()
            .any(|g| env.record(g).is_some_and(|r| r.has_receiver && returns_input(&r)))
    })
}

/// Whether a function returns input that it reads itself.
fn returns_input(rec: &FlowFn) -> bool {
    rec.returns.iter().flatten().any(|t| rec.origins.get(usize::from(t.origin)) == Some(&Origin::Input))
}

/// The call graph of the functions of `nodes` that `keep` keeps, one file of the graph per
/// file of the project. Calls to the others go out of the graph.
fn graph_of(nodes: &HashMap<FuncKey, Node>, keep: impl Fn(&FuncKey) -> bool) -> CallGraph {
    let mut by_file: HashMap<u32, Vec<FuncNode>> = HashMap::new();
    for (key, node) in nodes.iter().filter(|(k, _)| keep(k)) {
        let sites = (0u32..)
            .zip(&node.targets)
            .map(|(site, t)| CallTargets { site, targets: Targets::known(t.clone()) })
            .collect();
        let body = Fingerprint::of_bytes("tx0 taint node", key.path.as_bytes());
        by_file.entry(node.fid.0).or_default().push(FuncNode { key: key.clone(), body, sites });
    }
    let mut graph = CallGraph::new();
    let mut files: Vec<(u32, Vec<FuncNode>)> = by_file.into_iter().collect();
    files.sort_unstable_by_key(|(f, _)| *f);
    for (f, mut funcs) in files {
        funcs.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        graph.set_file(&f.to_string(), funcs);
    }
    graph
}

/// The flows from input to sinks of `kind` that start in the functions of `file`, which
/// has `count` records, through any number of calls.
///
/// Summaries that other files of the check already solved for the same kind (see
/// [`Env::solved`]) are taken as they are, and only the functions not among them are solved.
/// A summary depends only on the records of the functions reachable from it, which every
/// walk that reaches it reads in full, and a cycle is always solved as a whole, so this gives
/// the same summaries as solving every reachable function again.
pub fn findings<E: Env>(env: &mut E, file: u32, count: u32, kind: Kinds, options: Options) -> Vec<Flow> {
    let walk = walk(env, file, count, options.held_readers);
    if walk.starts.is_empty() {
        return Vec::new();
    }
    let domain = TaintDomain { kind: kind.0, options };
    let solved = env.solved(kind, options);
    let known: HashMap<FuncKey, Arc<Sum>> =
        solved.as_ref().map_or_else(HashMap::new, |s| s.of(&walk.nodes.0));
    let mut store = Store::new();
    let solve = |store: &mut Store<Sum>| {
        if known.is_empty() {
            tx0_interproc::solve_cold(&walk.graph, &domain, &walk.nodes, store, 1);
        } else if known.len() < walk.nodes.0.len() {
            let graph = graph_of(&walk.nodes.0, |k| !known.contains_key(k));
            tx0_interproc::solve_cold(
                &graph,
                &Known { domain: &domain, known: &known },
                &walk.nodes,
                store,
                1,
            );
        }
    };
    // What other files solved before depends on the order the threads took the files in,
    // so with shared summaries the solving is set aside from the work of this file, and each
    // function counts once, by its size, as the first file stores it.
    if solved.is_some() {
        tx0_budget::aside(|| solve(&mut store));
    } else {
        solve(&mut store);
    }

    let mut out = Vec::new();
    let get = |k: &FuncKey| store.get(k).or_else(|| known.get(k).map(|s| &**s));
    for key in &walk.starts {
        let Some(node) = walk.nodes.0.get(key) else { continue };
        domain.func(node, &get).findings(file, &mut out);
    }
    if let Some(solved) = solved {
        let units = solved.add(store, &walk.nodes.0);
        env.shared_work(units);
    }
    out
}

/// The summaries of one kind of sink that the files of one check have solved, shared by
/// them. Bounded: past [`SOLVED_LIMIT`] summaries, new ones are solved again by each file
/// that needs them.
#[derive(Debug, Default)]
pub struct Solved(std::sync::Mutex<HashMap<FuncKey, Arc<Sum>>>);

/// The most summaries a [`Solved`] keeps.
const SOLVED_LIMIT: usize = 1 << 20;

impl Solved {
    /// The summaries of the functions of `nodes` that are known.
    fn of(&self, nodes: &HashMap<FuncKey, Node>) -> HashMap<FuncKey, Arc<Sum>> {
        let solved = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if solved.is_empty() {
            return HashMap::new();
        }
        nodes.keys().filter_map(|k| Some((k.clone(), Arc::clone(solved.get(k)?)))).collect()
    }

    /// Keeps the summaries of `store` that are not known yet, and gives the work they stand
    /// for: the size of each function, so that every function counts once per check, by
    /// whichever file solved it first.
    fn add(&self, store: Store<Sum>, nodes: &HashMap<FuncKey, Node>) -> u64 {
        let mut solved = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut units = 0;
        for (key, out) in store.into_outputs() {
            if solved.len() >= SOLVED_LIMIT {
                break;
            }
            if let std::collections::hash_map::Entry::Vacant(entry) = solved.entry(key) {
                units += nodes.get(entry.key()).map_or(1, Node::size);
                entry.insert(Arc::new(out));
            }
        }
        units
    }
}

/// [`TaintDomain`] with the summaries of some callees known beforehand.
struct Known<'a> {
    domain: &'a TaintDomain,
    known: &'a HashMap<FuncKey, Arc<Sum>>,
}

impl Domain for Known<'_> {
    type Input = Node;
    type Out = Sum;

    fn analyze(&self, node: &Node, callees: &dyn CalleeSummaries<Sum>) -> Sum {
        let get =
            |k: &FuncKey| callees.summary(k, Component::Taint).or_else(|| self.known.get(k).map(|s| &**s));
        self.domain.func(node, &get).summary()
    }

    fn initial(&self, func: &FuncKey) -> Sum {
        self.domain.initial(func)
    }

    fn widen(&self, func: &FuncKey, previous: &Sum, next: Sum) -> Sum {
        self.domain.widen(func, previous, next)
    }

    fn top(&self, func: &FuncKey) -> Sum {
        self.domain.top(func)
    }
}
