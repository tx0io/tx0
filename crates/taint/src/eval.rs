//! Composing flow records across functions and files: which input reaches which sink.
//!
//! The records of a file say where input read in a function, its parameters and the results
//! of unresolved calls end up. [`findings`] follows them through the calls the language
//! pack can resolve, in both directions: back from a sink or a call argument to the input
//! it carries, through results of callees and through the parameters of the callers on
//! the way, and forward from an argument into the sinks of the callee and the callees it
//! passes the parameter on to. Depth is bounded, and every record is read through [`Env`],
//! which lets the caller record what the findings depend on.
//!
//! A flow starts in a function that reads input itself, such as a handler; functions that
//! only receive input through their parameters are reached from there, and so are the
//! results of callees that read input. A finding is reported at the sink if that is in the
//! same file as the start, else at the call in the start through which the input leaves
//! the file.

use std::collections::HashMap;
use std::rc::Rc;

use crate::model::Kinds;
use crate::record::{FlowFn, Origin, Tok, UNKNOWN};

/// A function: a file and the index of its record in the file.
pub type Fid = (u32, u32);

/// Calls deeper than this are not followed.
const MAX_DEPTH: usize = 5;

/// What the composition reads.
pub trait Env {
    /// The record of a function.
    fn record(&mut self, f: Fid) -> Option<Rc<FlowFn>>;
    /// The functions a call of `from` with this target may reach. Nothing for a call the
    /// project does not define.
    fn resolve(&mut self, from: Fid, target: &str) -> Vec<Fid>;
}

/// One step of a trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hop {
    pub file: u32,
    pub anchor: u32,
    pub what: Step,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Input is read here.
    Source,
    /// It is passed to the function with this key.
    Call(String),
    /// It comes back from the function with this key.
    Return(String),
    /// It reaches the sink with this callee.
    Sink(String),
}

/// A flow from input to a sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The anchor in the checked file where the finding is reported.
    pub anchor: u32,
    /// The callee of the sink.
    pub sink: String,
    /// From the input to the sink.
    pub trace: Vec<Hop>,
}

/// How the composition treats calls nobody knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Follow values through calls that neither a model nor a record describes.
    pub through_unknown: bool,
}

struct Eval<'e, E: Env> {
    env: &'e mut E,
    kind: u16,
    options: Options,
    records: HashMap<Fid, Option<Rc<FlowFn>>>,
    targets: HashMap<(Fid, u16), Vec<Fid>>,
    inputs: HashMap<(Fid, u16), Option<Vec<Hop>>>,
    param_sinks: HashMap<(Fid, u16), Option<Vec<Hop>>>,
    carries: HashMap<(Fid, u16, u16), bool>,
    stack: Vec<(Fid, u16)>,
}

impl<E: Env> Eval<'_, E> {
    fn record(&mut self, f: Fid) -> Option<Rc<FlowFn>> {
        if let Some(r) = self.records.get(&f) {
            return r.clone();
        }
        let r = self.env.record(f);
        self.records.insert(f, r.clone());
        r
    }

    fn targets(&mut self, f: Fid, rec: &FlowFn, call: u16) -> Vec<Fid> {
        if let Some(t) = self.targets.get(&(f, call)) {
            return t.clone();
        }
        let target = rec.calls[usize::from(call)].target.trim_start_matches('~');
        let t = self.env.resolve(f, target);
        self.targets.insert((f, call), t.clone());
        t
    }

    fn usable(&self, t: Tok) -> bool {
        t.removed & self.kind == 0 && (self.options.through_unknown || t.feats & UNKNOWN == 0)
    }

    /// The tokens a call passes on as its result when nothing describes the callee.
    fn fallback(&self, rec: &FlowFn, call: u16) -> Vec<Tok> {
        let c = &rec.calls[usize::from(call)];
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

    /// A trace from input to the point that `toks` of `f` describe, if they carry input.
    /// `frames` are the calls through which `f` was entered, innermost last.
    fn input(&mut self, f: Fid, toks: &[Tok], frames: &[(Fid, u16)], depth: usize) -> Option<Vec<Hop>> {
        let rec = self.record(f)?;
        for &t in toks {
            if !self.usable(t) {
                continue;
            }
            let found = if frames.is_empty() {
                let key = (f, t.origin);
                if let Some(known) = self.inputs.get(&key) {
                    known.clone()
                } else if self.stack.contains(&key) {
                    None
                } else {
                    self.stack.push(key);
                    let r = self.origin_input(f, &rec, t.origin, frames, depth);
                    self.stack.pop();
                    self.inputs.insert(key, r.clone());
                    r
                }
            } else {
                self.origin_input(f, &rec, t.origin, frames, depth)
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn origin_input(
        &mut self,
        f: Fid,
        rec: &Rc<FlowFn>,
        origin: u16,
        frames: &[(Fid, u16)],
        depth: usize,
    ) -> Option<Vec<Hop>> {
        match *rec.origins.get(usize::from(origin))? {
            Origin::Input => Some(vec![Hop {
                file: f.0,
                anchor: rec.origin_anchors.get(usize::from(origin)).copied().unwrap_or(0),
                what: Step::Source,
            }]),
            Origin::Param(i) => {
                let (&(caller, call), outer) = frames.split_last()?;
                let crec = self.record(caller)?;
                let c = crec.calls.get(usize::from(call))?;
                for toks in rec.param_inputs(c, i) {
                    let toks = toks.to_vec();
                    if let Some(mut path) = self.input(caller, &toks, outer, depth) {
                        path.push(Hop {
                            file: caller.0,
                            anchor: crec.call_anchors.get(usize::from(call)).copied().unwrap_or(0),
                            what: Step::Call(rec.key.clone()),
                        });
                        return Some(path);
                    }
                }
                None
            }
            Origin::Ret { call, result } => {
                if depth >= MAX_DEPTH {
                    return None;
                }
                let targets = self.targets(f, rec, call);
                let anchor = rec.call_anchors.get(usize::from(call)).copied().unwrap_or(0);
                if targets.is_empty() {
                    let toks = self.fallback(rec, call);
                    return self.input(f, &toks, frames, depth + 1);
                }
                let mut inner: Vec<(Fid, u16)> = frames.to_vec();
                inner.push((f, call));
                for g in targets {
                    let Some(grec) = self.record(g) else { continue };
                    let Some(toks) = grec.returns.get(usize::from(result)).cloned() else { continue };
                    if let Some(mut path) = self.input(g, &toks, &inner, depth + 1) {
                        path.push(Hop { file: f.0, anchor, what: Step::Return(grec.key.clone()) });
                        return Some(path);
                    }
                }
                None
            }
        }
    }

    /// Whether `toks` of `g` carry its parameter `param`.
    fn carries(&mut self, g: Fid, toks: &[Tok], param: u16, depth: usize) -> bool {
        let Some(rec) = self.record(g) else { return false };
        for &t in toks {
            if !self.usable(t) {
                continue;
            }
            match rec.origins.get(usize::from(t.origin)) {
                Some(Origin::Param(i)) if *i == param => return true,
                Some(&Origin::Ret { call, result }) if depth < MAX_DEPTH => {
                    let key = (g, t.origin, param);
                    if let Some(&known) = self.carries.get(&key) {
                        if known {
                            return true;
                        }
                        continue;
                    }
                    self.carries.insert(key, false);
                    let found = self.ret_carries(g, &rec, call, result, param, depth);
                    self.carries.insert(key, found);
                    if found {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn ret_carries(
        &mut self,
        g: Fid,
        rec: &Rc<FlowFn>,
        call: u16,
        result: u16,
        param: u16,
        depth: usize,
    ) -> bool {
        let targets = self.targets(g, rec, call);
        if targets.is_empty() {
            let toks = self.fallback(rec, call);
            return self.carries(g, &toks, param, depth + 1);
        }
        let c = rec.calls[usize::from(call)].clone();
        for h in targets {
            let Some(hrec) = self.record(h) else { continue };
            let Some(ret) = hrec.returns.get(usize::from(result)).cloned() else { continue };
            for j in 0..hrec.params {
                if self.carries(h, &ret, j, depth + 1)
                    && hrec.param_inputs(&c, j).iter().any(|toks| self.carries(g, toks, param, depth + 1))
                {
                    return true;
                }
            }
        }
        false
    }

    /// A trace from entering `g` through parameter `param` to a sink.
    fn param_sink(&mut self, g: Fid, param: u16, depth: usize) -> Option<Vec<Hop>> {
        let key = (g, param);
        if let Some(known) = self.param_sinks.get(&key) {
            return known.clone();
        }
        self.param_sinks.insert(key, None);
        let found = self.param_sink_uncached(g, param, depth);
        self.param_sinks.insert(key, found.clone());
        found
    }

    fn param_sink_uncached(&mut self, g: Fid, param: u16, depth: usize) -> Option<Vec<Hop>> {
        let rec = self.record(g)?;
        for (i, s) in rec.sinks.iter().enumerate() {
            if s.kinds & self.kind != 0 && self.carries(g, &s.toks, param, depth) {
                return Some(vec![Hop {
                    file: g.0,
                    anchor: rec.sink_anchors.get(i).copied().unwrap_or(0),
                    what: Step::Sink(s.callee.clone()),
                }]);
            }
        }
        if depth >= MAX_DEPTH {
            return None;
        }
        for (ci, c) in rec.calls.iter().enumerate() {
            let call = u16::try_from(ci).unwrap_or(u16::MAX);
            let positions: Vec<(Option<usize>, &[Tok])> = std::iter::once((None, c.receiver.as_slice()))
                .chain(c.args.iter().enumerate().map(|(k, a)| (Some(k), a.as_slice())))
                .collect();
            for (position, toks) in positions {
                if toks.is_empty() || !self.carries(g, toks, param, depth) {
                    continue;
                }
                for h in self.targets(g, &rec, call) {
                    let Some(hrec) = self.record(h) else { continue };
                    let Some(j) = hrec.param_of(position) else { continue };
                    if let Some(rest) = self.param_sink(h, j, depth + 1) {
                        let mut path = vec![Hop {
                            file: g.0,
                            anchor: rec.call_anchors.get(ci).copied().unwrap_or(0),
                            what: Step::Call(hrec.key.clone()),
                        }];
                        path.extend(rest);
                        return Some(path);
                    }
                }
            }
        }
        None
    }
}

/// The flows from input to sinks of `kind` that start in the functions of `file`, which
/// has `count` records.
pub fn findings<E: Env>(env: &mut E, file: u32, count: u32, kind: Kinds, options: Options) -> Vec<Flow> {
    let mut eval = Eval {
        env,
        kind: kind.0,
        options,
        records: HashMap::new(),
        targets: HashMap::new(),
        inputs: HashMap::new(),
        param_sinks: HashMap::new(),
        carries: HashMap::new(),
        stack: Vec::new(),
    };
    let mut out: Vec<Flow> = Vec::new();
    let push = |out: &mut Vec<Flow>, flow: Flow| {
        if !out.iter().any(|f| f.anchor == flow.anchor) {
            out.push(flow);
        }
    };
    for index in 0..count {
        let f = (file, index);
        let Some(rec) = eval.record(f) else { continue };
        // A flow is reported in the function that reads the input: a handler, a controller
        // method. Functions that only receive it through parameters are reached from there.
        if !rec.origins.contains(&Origin::Input) {
            continue;
        }
        for (i, s) in rec.sinks.iter().enumerate() {
            if s.kinds & kind.0 == 0 {
                continue;
            }
            if let Some(mut trace) = eval.input(f, &s.toks, &[], 0) {
                let anchor = rec.sink_anchors.get(i).copied().unwrap_or(0);
                trace.push(Hop { file, anchor, what: Step::Sink(s.callee.clone()) });
                push(&mut out, Flow { anchor, sink: s.callee.clone(), trace });
            }
        }
        for (ci, c) in rec.calls.iter().enumerate() {
            let call = u16::try_from(ci).unwrap_or(u16::MAX);
            let positions: Vec<(Option<usize>, Vec<Tok>)> = std::iter::once((None, c.receiver.clone()))
                .chain(c.args.iter().cloned().enumerate().map(|(k, a)| (Some(k), a)))
                .collect();
            for (position, toks) in positions {
                if toks.is_empty() {
                    continue;
                }
                let Some(source) = eval.input(f, &toks, &[], 0) else { continue };
                for h in eval.targets(f, &rec, call) {
                    let Some(hrec) = eval.record(h) else { continue };
                    let Some(j) = hrec.param_of(position) else { continue };
                    let Some(rest) = eval.param_sink(h, j, 1) else { continue };
                    let call_anchor = rec.call_anchors.get(ci).copied().unwrap_or(0);
                    let mut trace = source.clone();
                    trace.push(Hop { file, anchor: call_anchor, what: Step::Call(hrec.key.clone()) });
                    trace.extend(rest);
                    let last = trace.last().cloned();
                    let (anchor, sink) = match last {
                        Some(Hop { file: f2, anchor, what: Step::Sink(callee) }) if f2 == file => {
                            (anchor, callee)
                        }
                        Some(Hop { what: Step::Sink(callee), .. }) => (call_anchor, callee),
                        _ => continue,
                    };
                    push(&mut out, Flow { anchor, sink, trace });
                }
            }
        }
    }
    out
}
