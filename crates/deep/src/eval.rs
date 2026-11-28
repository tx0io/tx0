//! Composing records across calls, in the second phase.
//!
//! A record says what a function does in terms of its own parameters and of what its
//! callees do. [`Eval`] answers questions about a function by following the calls it names
//! to the records of their targets, at most [`MAX_DEPTH`] calls down, the depth of
//! `LATENT_LEVELS` in the design: does it release its parameter, does it return a fresh
//! allocation, which issues does it have if its caller passes certain values. A call whose
//! targets are not all known, or more than [`MAX_TARGETS`], does nothing that a question
//! could rely on, so an unknown callee never leads to a finding.
//!
//! Conditions on values are terms of `tx0-sym`: the condition of a callee's latent issue,
//! with the caller's arguments put in for the callee's parameters, is built in an arena of
//! terms, whose canonical construction decides it when the arguments are constants or the
//! same length on both sides. Anything else is asked of the solver, and only a proof
//! counts: an `Unknown` answer is never a finding.

use std::collections::HashMap;
use std::rc::Rc;

use tx0_summary::IssueKind;
use tx0_sym::solve::{Budget, Solver};
use tx0_sym::{Sort, TermId, Terms};

use crate::record::{Arg, Cond, EventKind, Fact, MINUS_ONE, Need, Record};

/// How many calls down a question follows.
pub const MAX_DEPTH: u32 = 3;

/// Calls with more targets than this are unknown.
pub const MAX_TARGETS: usize = 8;

/// The width of the integers conditions are built over.
const WIDTH: u8 = 64;

/// A record of the project: the index of its file and its index in the file's flow table.
pub type Fid = (u32, u32);

/// Where an evaluation gets records and call targets from.
pub trait Env {
    fn record(&mut self, f: Fid) -> Option<Rc<Record>>;
    /// The functions a target name of a record may mean, or none if it is not known.
    fn resolve(&mut self, from: Fid, target: &str) -> Vec<Fid>;
}

/// A latent issue of a function as seen by its callers, with the functions it goes through
/// below the function, outermost first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LatentAt {
    pub kind: IssueKind,
    pub when: Cond,
    pub through: Vec<String>,
}

/// A finding in the checked file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Found {
    pub kind: EventKind,
    pub anchor: u32,
    /// The variable or argument concerned, for messages.
    pub name: String,
    /// The callee the finding depends on, as the record names it.
    pub callee: String,
    /// Functions further down that the issue goes through.
    pub through: Vec<String>,
    /// For a latent issue: the condition the arguments met.
    pub when: Option<Cond>,
}

/// See the [module documentation](self).
pub struct Eval<'e, E: Env> {
    env: &'e mut E,
    releases: HashMap<(Fid, u16), bool>,
    fresh: HashMap<Fid, bool>,
    latent: HashMap<Fid, Rc<Vec<LatentAt>>>,
    targets: HashMap<(Fid, u16), Rc<Vec<Fid>>>,
    stack: Vec<Fid>,
    terms: Terms,
    solver: Solver,
}

impl<E: Env> std::fmt::Debug for Eval<'_, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eval").field("stack", &self.stack).finish_non_exhaustive()
    }
}

impl<'e, E: Env> Eval<'e, E> {
    pub fn new(env: &'e mut E) -> Self {
        Self {
            env,
            releases: HashMap::new(),
            fresh: HashMap::new(),
            latent: HashMap::new(),
            targets: HashMap::new(),
            stack: Vec::new(),
            terms: Terms::new(),
            solver: Solver::new(),
        }
    }

    /// The functions the call `site` of `f` may reach; empty if not all are known.
    fn targets_of(&mut self, f: Fid, site: u16) -> Rc<Vec<Fid>> {
        if let Some(t) = self.targets.get(&(f, site)) {
            return Rc::clone(t);
        }
        let found = self.env.record(f).and_then(|rec| {
            let call = rec.calls.get(usize::from(site))?;
            let name = rec.targets.get(usize::from(call.target))?.clone();
            let mut out = self.env.resolve(f, &name);
            out.sort_unstable();
            out.dedup();
            (out.len() <= MAX_TARGETS).then_some(out)
        });
        let t = Rc::new(found.unwrap_or_default());
        self.targets.insert((f, site), Rc::clone(&t));
        t
    }

    /// Whether every target of the call `site` of `f` satisfies `test`; false without
    /// targets.
    fn all_targets(&mut self, f: Fid, site: u16, mut test: impl FnMut(&mut Self, Fid) -> bool) -> bool {
        let targets = self.targets_of(f, site);
        !targets.is_empty() && targets.iter().all(|&t| test(self, t))
    }

    /// The target name of the call `site` of `f`.
    fn target_name(&mut self, f: Fid, site: u16) -> Option<String> {
        let rec = self.env.record(f)?;
        let call = rec.calls.get(usize::from(site))?;
        rec.targets.get(usize::from(call.target)).cloned()
    }

    /// Whether a need of a record of `f` holds.
    pub fn need(&mut self, f: Fid, need: Need, depth: u32) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match need {
            Need::Released { site, arg } => self.all_targets(f, site, |e, t| e.releases(t, arg, depth + 1)),
            Need::Fresh { site } => self.all_targets(f, site, |e, t| e.fresh(t, depth + 1)),
            Need::Returns { site, value } => {
                if value == -1 && self.target_name(f, site).is_some_and(|n| n.starts_with(MINUS_ONE)) {
                    return true;
                }
                self.all_targets(f, site, |e, t| e.returns(t, value))
            }
        }
    }

    fn needs(&mut self, f: Fid, needs: &[Need], depth: u32) -> bool {
        needs.iter().all(|&n| self.need(f, n, depth))
    }

    /// Whether `f` releases what its parameter `param` points to on every path that returns.
    pub fn releases(&mut self, f: Fid, param: u16, depth: u32) -> bool {
        if depth > MAX_DEPTH || self.stack.contains(&f) {
            return false;
        }
        if let Some(&r) = self.releases.get(&(f, param)) {
            return r;
        }
        let Some(rec) = self.env.record(f) else { return false };
        self.stack.push(f);
        let r = rec.facts.iter().any(|fact| match fact {
            Fact::Releases { param: p, needs } if *p == param => self.needs(f, needs, depth),
            _ => false,
        });
        self.stack.pop();
        if depth <= 1 {
            self.releases.insert((f, param), r);
        }
        r
    }

    /// Whether `f` returns a fresh allocation, or null, on every path that returns.
    pub fn fresh(&mut self, f: Fid, depth: u32) -> bool {
        if depth > MAX_DEPTH || self.stack.contains(&f) {
            return false;
        }
        if let Some(&r) = self.fresh.get(&f) {
            return r;
        }
        let Some(rec) = self.env.record(f) else { return false };
        self.stack.push(f);
        let r = rec.facts.iter().any(|fact| match fact {
            Fact::Fresh { needs } => self.needs(f, needs, depth),
            _ => false,
        });
        self.stack.pop();
        if depth <= 1 {
            self.fresh.insert(f, r);
        }
        r
    }

    /// Whether `f` returns the literal `value` on some path.
    pub fn returns(&mut self, f: Fid, value: i64) -> bool {
        self.env.record(f).is_some_and(|rec| {
            rec.facts.iter().any(|fact| matches!(fact, Fact::Returns { value: v } if *v == value))
        })
    }

    /// The latent issues of `f` in terms of its parameters: its own, and those of the
    /// callees it calls on every path with its parameters in the place of theirs.
    pub fn latent(&mut self, f: Fid, depth: u32) -> Rc<Vec<LatentAt>> {
        if depth > MAX_DEPTH || self.stack.contains(&f) {
            return Rc::new(Vec::new());
        }
        if let Some(l) = self.latent.get(&f) {
            return Rc::clone(l);
        }
        let Some(rec) = self.env.record(f) else { return Rc::new(Vec::new()) };
        self.stack.push(f);
        let mut out: Vec<LatentAt> = rec
            .latent
            .iter()
            .map(|l| LatentAt { kind: l.kind.clone(), when: l.when, through: Vec::new() })
            .collect();
        for (site, call) in rec.calls.iter().enumerate() {
            if !call.must {
                continue;
            }
            let site = u16::try_from(site).unwrap_or(u16::MAX);
            let Some(name) = rec.targets.get(usize::from(call.target)) else { continue };
            for (l, _) in self.callee_latent(f, site, depth) {
                if let Lifted::Over(when) = lift(l.when, &call.args) {
                    let mut through = vec![name.clone()];
                    through.extend(l.through.iter().cloned());
                    let lifted = LatentAt { kind: l.kind.clone(), when, through };
                    if !out.contains(&lifted) {
                        out.push(lifted);
                    }
                }
            }
        }
        self.stack.pop();
        let out = Rc::new(out);
        if depth <= 1 {
            self.latent.insert(f, Rc::clone(&out));
        }
        out
    }

    /// The latent issues that every target of the call `site` of `f` has, with the
    /// number of targets.
    fn callee_latent(&mut self, f: Fid, site: u16, depth: u32) -> Vec<(LatentAt, usize)> {
        let targets = self.targets_of(f, site);
        let mut common: Option<Vec<LatentAt>> = None;
        for &t in targets.iter() {
            let l = self.latent(t, depth + 1);
            common = Some(match common {
                None => l.iter().cloned().collect(),
                Some(c) => {
                    c.into_iter().filter(|x| l.iter().any(|y| y.kind == x.kind && y.when == x.when)).collect()
                }
            });
        }
        common.unwrap_or_default().into_iter().map(|l| (l, targets.len())).collect()
    }

    /// Whether the condition of a latent issue holds for the arguments of a call, decided
    /// on terms.
    fn holds(&mut self, when: Cond, args: &[Arg]) -> bool {
        self.terms.clear();
        let Some(t) = cond_term(&mut self.terms, when, args) else { return false };
        if let Some(v) = self.terms.as_const(t) {
            return v == 1;
        }
        let negated = self.terms.not(t);
        self.solver.clear();
        self.solver.check_with(&self.terms, negated, Budget::QUERY).is_unsat()
    }

    /// The findings in the records `0..count` of `file`, of the given kinds.
    pub fn findings(&mut self, file: u32, count: u32, kinds: &[EventKind]) -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        for index in 0..count {
            let f = (file, index);
            let Some(rec) = self.env.record(f) else { continue };
            for e in &rec.events {
                if !kinds.contains(&e.kind) || out.iter().any(|o| o.anchor == e.anchor && o.kind == e.kind) {
                    continue;
                }
                if self.needs(f, &e.needs, 1) {
                    let callee = e
                        .needs
                        .first()
                        .and_then(|n| {
                            let site = match *n {
                                Need::Released { site, .. }
                                | Need::Fresh { site }
                                | Need::Returns { site, .. } => site,
                            };
                            let call = rec.calls.get(usize::from(site))?;
                            rec.targets.get(usize::from(call.target)).cloned()
                        })
                        .unwrap_or_default();
                    out.push(Found {
                        kind: e.kind,
                        anchor: e.anchor,
                        name: e.name.clone(),
                        callee,
                        through: Vec::new(),
                        when: None,
                    });
                }
            }
            let want_latent = kinds.iter().any(|k| matches!(k, EventKind::DivZero | EventKind::OutOfBounds));
            if !want_latent {
                continue;
            }
            for (site, call) in rec.calls.iter().enumerate() {
                let site = u16::try_from(site).unwrap_or(u16::MAX);
                let Some(&anchor) = rec.call_anchors.get(usize::from(site)) else { continue };
                if anchor == crate::draft::NO_ANCHOR {
                    continue;
                }
                let Some(name) = rec.targets.get(usize::from(call.target)).cloned() else { continue };
                for (l, _) in self.callee_latent(f, site, 1) {
                    let kind = match l.kind {
                        IssueKind::DivZero => EventKind::DivZero,
                        IssueKind::OutOfBounds => EventKind::OutOfBounds,
                        _ => continue,
                    };
                    if !kinds.contains(&kind) || out.iter().any(|o| o.anchor == anchor && o.kind == kind) {
                        continue;
                    }
                    if self.holds(l.when, &call.args) {
                        out.push(Found {
                            kind,
                            anchor,
                            name: String::new(),
                            callee: name.clone(),
                            through: l.through.clone(),
                            when: Some(l.when),
                        });
                    }
                }
            }
        }
        out
    }
}

/// A callee's condition in terms of the caller.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lifted {
    /// A condition on the caller's parameters.
    Over(Cond),
    /// Not expressible on the caller's parameters.
    No,
}

/// The condition `when` of a callee with the arguments of a call put in, if it is a
/// condition on the caller's parameters.
pub(crate) fn lift(when: Cond, args: &[Arg]) -> Lifted {
    match when {
        Cond::Zero(p) => match args.get(usize::from(p)) {
            Some(Arg::Param(q)) => Lifted::Over(Cond::Zero(*q)),
            _ => Lifted::No,
        },
        Cond::Negative(p) => match args.get(usize::from(p)) {
            Some(Arg::Param(q)) => Lifted::Over(Cond::Negative(*q)),
            _ => Lifted::No,
        },
        Cond::PastEnd { index, array } => {
            match (args.get(usize::from(index)), args.get(usize::from(array))) {
                (Some(Arg::Param(i)), Some(Arg::Param(a))) => {
                    Lifted::Over(Cond::PastEnd { index: *i, array: *a })
                }
                _ => Lifted::No,
            }
        }
    }
}

/// Variables of conditions: the caller's parameters, then its local values, then one per
/// unknown argument.
const LOCAL_BASE: u32 = 1 << 16;
const UNKNOWN_BASE: u32 = 1 << 30;

fn arg_term(terms: &mut Terms, arg: Arg, position: usize) -> TermId {
    let int = Sort::Int(WIDTH);
    let unknown = UNKNOWN_BASE + u32::try_from(position).unwrap_or(0);
    match arg {
        Arg::Int(v) => terms.int(WIDTH, v),
        Arg::Param(p) => terms.var(int, u32::from(p)),
        Arg::Local(v) => terms.var(int, LOCAL_BASE.saturating_add(v)),
        Arg::LenOf(p) => {
            let base = terms.var(Sort::Ref, u32::from(p));
            terms.len_of(WIDTH, base)
        }
        Arg::LenOfLocal(v) => {
            let base = terms.var(Sort::Ref, LOCAL_BASE.saturating_add(v));
            terms.len_of(WIDTH, base)
        }
        Arg::Unknown => terms.var(int, unknown),
    }
}

/// The term of a condition with the arguments of a call put in for the parameters.
fn cond_term(terms: &mut Terms, when: Cond, args: &[Arg]) -> Option<TermId> {
    match when {
        Cond::Zero(p) => {
            let a = arg_term(terms, *args.get(usize::from(p))?, usize::from(p));
            let zero = terms.int(WIDTH, 0);
            Some(terms.eq(a, zero))
        }
        Cond::Negative(p) => {
            let a = arg_term(terms, *args.get(usize::from(p))?, usize::from(p));
            let zero = terms.int(WIDTH, 0);
            Some(terms.slt(a, zero))
        }
        Cond::PastEnd { index, array } => {
            let i = arg_term(terms, *args.get(usize::from(index))?, usize::from(index));
            // The length of the array argument: the array must be a value whose length the
            // index term can name.
            let len = match *args.get(usize::from(array))? {
                Arg::Param(p) => {
                    let base = terms.var(Sort::Ref, u32::from(p));
                    terms.len_of(WIDTH, base)
                }
                Arg::Local(v) => {
                    let base = terms.var(Sort::Ref, LOCAL_BASE.saturating_add(v));
                    terms.len_of(WIDTH, base)
                }
                _ => return None,
            };
            Some(terms.sle(len, i))
        }
    }
}

#[cfg(test)]
mod tests;
