//! Typestate: protocols of library types as finite automata, checked over the IR.
//!
//! A protocol (a `protocol` row of a model file, [`tx0_models::Protocol`]) lists the states
//! of objects of a type and what calls on them do: `Cipher.init` moves a new cipher to
//! `Init`, `update` before `init` is an error. Model packs compile the rows into one
//! summary per method, with a spec per state (`state(receiver) == New`) that moves the
//! receiver to another state or carries a latent `TypestateViolation`.
//!
//! [`check`] tracks, per body, the state set of each object created in it: by `new T`, by
//! a static method the protocol names as a creator, or by a method call it names (as
//! `stream`). A call on the object applies the summary of the called method; a call that
//! is an error in every state the object may be in is a violation. Calls of functions of
//! the same file apply their summaries, which the summary engine
//! ([`tx0_interproc::solve_cold`]) computes bottom-up with the same analysis: for each
//! parameter that a function calls protocol methods on, and each state it may come in,
//! the state it leaves in, or a violation that every path to the end runs into.
//!
//! Unknown is never a finding: an object that is stored, passed to a call nobody
//! describes, or merged with a value that is not tracked, is no longer followed. States
//! are joined over paths, and a violation needs every state of the set to be an error, so
//! a call that is wrong only on some paths, which could be infeasible ones, is not
//! reported (Strom and Yemini 1986; Das, Lerner and Seigle 2002, for the merge of state
//! sets; Fink et al. 2008).

use std::collections::BTreeMap;

use tx0_interproc::{Bodies, CallGraph, CallTargets, CalleeSummaries, Domain, FuncNode, Store, Targets};
use tx0_ir::{BlockId, Body, Callee, Def, EdgeKind, FuncKey, Inst, ParamKind, Span, Terminator, ValueId};
use tx0_models::{ModelPack, Protocol, Rule};
use tx0_summary::{
    AccessPath, Atom, Component, Conj, IssueKind, Latent, Post, ResEdit, ResOp, Root, Spec, Summary, TraceKey,
};

/// A state set: bit `i` for state `i` of the protocol, and [`UNKNOWN`].
type Mask = u32;
/// Any state, or not followed.
const UNKNOWN: Mask = 1 << 31;
/// At most this many states per protocol.
const MAX_STATES: usize = 30;
/// Rounds over the blocks of a body before the analysis gives up on it.
const MAX_ROUNDS: usize = 64;

/// The protocols of a language, with their compiled model pack.
#[derive(Debug)]
pub struct Protocols {
    list: Vec<Protocol>,
    pack: ModelPack<Vec<u8>>,
}

impl Protocols {
    /// Reads and compiles the protocol rows of a model file.
    ///
    /// # Errors
    ///
    /// A row that cannot be read, or a protocol with more than 30 states.
    pub fn new(text: &str) -> Result<Self, tx0_models::CompileError> {
        let (_, rows) = tx0_models::parse(text, 0)?;
        let mut list = Vec::new();
        for row in &rows {
            if let Rule::Protocol(p) = &row.rule {
                if p.states.len() > MAX_STATES {
                    return Err(tx0_models::CompileError {
                        file: 0,
                        line: row.line,
                        message: "a protocol has more than 30 states".into(),
                    });
                }
                list.push(p.clone());
            }
        }
        let pack = tx0_models::compile(text, &tx0_models::AnyLibrary)?;
        Ok(Self { list, pack })
    }

    /// The protocols.
    #[must_use]
    pub fn list(&self) -> &[Protocol] {
        &self.list
    }

    fn by_simple_name(&self, name: &str) -> Option<usize> {
        let simple = name.rsplit(['.', '/']).next().unwrap_or(name);
        self.list.iter().position(|p| p.owner.rsplit(['.', '/']).next() == Some(simple))
    }

    /// The protocol whose objects a static method returns: one of its `new:` methods,
    /// named on the protocol's type (`getInstance` for `Cipher.getInstance`) or with its
    /// own type (`DriverManager.getConnection`).
    fn static_creator(&self, name: &str) -> Option<usize> {
        let (owner, method) = name.rsplit_once('.')?;
        if let Some(p) = self.by_simple_name(owner)
            && self.list[p].creators.iter().any(|c| c == method)
        {
            return Some(p);
        }
        self.list.iter().position(|p| {
            p.creators.iter().any(|c| {
                !c.starts_with('.') && c.contains('.') && (name == c || name.ends_with(&format!(".{c}")))
            })
        })
    }

    fn state_index(&self, p: usize, name: &str) -> Option<u32> {
        self.list[p].states.iter().position(|s| s == name).and_then(|i| u32::try_from(i).ok())
    }

    /// The summary of a method of a protocol's type.
    fn method(&self, p: usize, method: &str) -> Option<Summary> {
        if !self.list[p].mentions(method) {
            return None;
        }
        self.pack.lookup(&format!("{}.{method}", self.list[p].owner), None)?.summary().ok()
    }
}

/// A call that is an error in every state the object may be in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Violation {
    /// The call.
    pub span: Span,
    /// The type of the object, as the protocol names it.
    pub protocol: String,
    /// The method called, or the function the object was passed to.
    pub method: String,
    /// The states the object may be in.
    pub states: Vec<String>,
    /// Whether the violation happens inside a function of the file the object is passed
    /// to, rather than at a call of the type's own method.
    pub through_call: bool,
}

/// What one run over a body finds.
#[derive(Debug, Default)]
struct Run {
    violations: Vec<Violation>,
    /// For the parameter followed in a summary run: the states at the returns that can be
    /// reached without a violation, or `None` if none can.
    exit: Option<Mask>,
    /// The parameter followed was stored or passed on where it is no longer followed.
    escaped: bool,
}

/// The tracked objects at a point: value to (protocol, states).
type State = BTreeMap<ValueId, (usize, Mask)>;

fn join(into: &mut State, from: &State) -> bool {
    let mut changed = false;
    for (v, &(p, m)) in from {
        match into.get_mut(v) {
            Some((q, n)) if *q == p => {
                let joined = *n | m;
                if joined != *n {
                    *n = joined;
                    changed = true;
                }
            }
            Some(other) => {
                if other.1 != UNKNOWN {
                    other.1 = UNKNOWN;
                    changed = true;
                }
            }
            None => {
                into.insert(*v, (p, m));
                changed = true;
            }
        }
    }
    changed
}

/// What the analysis of a body reads of its callees: the summary of a call site's single
/// target in the same file.
trait Callees {
    fn summary(&self, site: u32) -> Option<(FuncKey, Summary)>;
}

struct NoCallees;

impl Callees for NoCallees {
    fn summary(&self, _: u32) -> Option<(FuncKey, Summary)> {
        None
    }
}

/// The state a summary leaves an object at `path` in, from each state of `mask`, and the
/// states in which the call is an error.
fn apply(summary: &Summary, path: &AccessPath, protocols: &Protocols, p: usize, mask: Mask) -> (Mask, Mask) {
    if mask & UNKNOWN != 0 {
        return (UNKNOWN, 0);
    }
    let (mut next, mut errors) = (0, 0);
    for s in 0..u32::try_from(protocols.list[p].states.len()).unwrap_or(0) {
        if mask & (1 << s) == 0 {
            continue;
        }
        let name = protocols.list[p].states[s as usize].as_str();
        let spec = summary.specs.iter().find(|spec| {
            spec.pre
                .atoms
                .iter()
                .any(|a| matches!(a, Atom::State { path: ap, state } if ap == path && &**state == name))
        });
        let Some(spec) = spec else {
            // Any state not listed: an escape makes the object unknown, else it is kept.
            if summary.specs.iter().any(|spec| {
                spec.pre.atoms.is_empty()
                    && spec.post.res.iter().any(|r| &r.path == path && r.op == ResOp::Unknown)
            }) {
                return (UNKNOWN, 0);
            }
            next |= 1 << s;
            continue;
        };
        if spec.latent.iter().any(|l| l.kind == IssueKind::TypestateViolation) {
            errors |= 1 << s;
            continue;
        }
        match spec.post.res.iter().find(|r| &r.path == path).map(|r| &r.op) {
            Some(ResOp::ToState(t)) => match protocols.state_index(p, t) {
                Some(t) => next |= 1 << t,
                None => return (UNKNOWN, 0),
            },
            Some(ResOp::Unknown | ResOp::TakeOwnership | ResOp::Acquire | ResOp::Release) => {
                return (UNKNOWN, 0);
            }
            None => next |= 1 << s,
        }
    }
    (next, errors)
}

fn state_names(protocols: &Protocols, p: usize, mask: Mask) -> Vec<String> {
    protocols.list[p]
        .states
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, s)| s.clone())
        .collect()
}

/// The access path of entry parameter `index` of a body, as summaries name it.
fn param_path(body: &Body, index: usize) -> Option<AccessPath> {
    let param = body.params.get(index)?;
    if param.kind == ParamKind::Receiver {
        return Some(AccessPath::root(Root::Receiver));
    }
    let before = body.params[..index].iter().filter(|p| p.kind != ParamKind::Receiver).count();
    Some(AccessPath::root(Root::Param(u16::try_from(before).ok()?)))
}

/// Runs the analysis over a body. `follow` is a parameter value tracked from a given
/// state, for summaries.
#[allow(clippy::too_many_lines)]
fn run(
    body: &Body,
    protocols: &Protocols,
    callees: &dyn Callees,
    follow: Option<(ValueId, usize, Mask)>,
) -> Run {
    let n = body.blocks.len();
    let mut entry: Vec<Option<State>> = vec![None; n];
    let mut start = State::new();
    if let Some((v, p, m)) = follow {
        start.insert(v, (p, m));
    }
    entry[0] = Some(start);
    let mut out = Run::default();
    let mut violations: BTreeMap<(u32, u32), Violation> = BTreeMap::new();
    // Calls that are fine in some visit or some copy of the code (a `finally` block is
    // lowered once per way out of its `try`): not reported.
    let mut ok: std::collections::BTreeSet<(u32, u32)> = std::collections::BTreeSet::new();
    let mut exit: Option<Mask> = None;
    let mut work: Vec<usize> = vec![0];
    let mut rounds = 0;
    let follow_value = follow.map(|f| f.0);
    while let Some(b) = work.pop() {
        tx0_budget::check();
        rounds += 1;
        if rounds > MAX_ROUNDS * n.max(1) {
            return Run { escaped: true, ..Run::default() };
        }
        let Some(mut state) = entry[b].clone() else { continue };
        let block = BlockId(u32::try_from(b).unwrap_or(0));
        let insts = body.insts_of(block);
        let spans = body.spans_of(block);
        for (i, inst) in insts.iter().enumerate() {
            let span = spans.get(i).copied().unwrap_or_default();
            match inst {
                Inst::Alloc { dst, ty: Some(ty), .. } => {
                    if let Some(p) = protocols.by_simple_name(body.symbols.get(*ty)) {
                        state.insert(
                            *dst,
                            (p, 1 << protocols.state_index(p, &protocols.list[p].start).unwrap_or(0)),
                        );
                    }
                }
                Inst::Call(call) => {
                    let args = body.list(call.args);
                    let dsts = body.list(call.dsts);
                    step_call(
                        body,
                        protocols,
                        callees,
                        &mut state,
                        call.callee,
                        call.site,
                        args,
                        dsts,
                        span,
                        &mut violations,
                        &mut ok,
                        follow_value,
                        &mut out.escaped,
                    );
                }
                Inst::Store { value, .. } => escape(&mut state, *value, follow_value, &mut out.escaped),
                Inst::MakeClosure { captures, .. } => {
                    for v in body.list(*captures) {
                        escape(&mut state, *v, follow_value, &mut out.escaped);
                    }
                }
                Inst::Havoc { .. } => {
                    for (_, m) in state.values_mut() {
                        *m = UNKNOWN;
                    }
                    out.escaped |= follow_value.is_some();
                }
                _ => {}
            }
        }
        let term = &body.block(block).term;
        let mut after_call = state.clone();
        if let Terminator::Call { call, .. } = term {
            let args = body.list(call.args);
            let dsts = body.list(call.dsts);
            step_call(
                body,
                protocols,
                callees,
                &mut after_call,
                call.callee,
                call.site,
                args,
                dsts,
                body.block(block).term_span,
                &mut violations,
                &mut ok,
                follow_value,
                &mut out.escaped,
            );
        }
        if let Terminator::Return(values) = term
            && let Some(v) = follow_value
        {
            let m = state.get(&v).map_or(UNKNOWN, |s| s.1);
            if body.list(*values).contains(&v) {
                out.escaped = true;
            }
            if m != 0 {
                exit = Some(exit.unwrap_or(0) | m);
            }
        }
        if let Terminator::Throw(_) = term
            && let Some(v) = follow_value
        {
            // Leaving with an exception counts as leaving in the state the object has.
            let m = state.get(&v).map_or(UNKNOWN, |s| s.1);
            if m != 0 {
                exit = Some(exit.unwrap_or(0) | m);
            }
        }
        for (edge, kind) in term.edges() {
            let from = if kind == EdgeKind::Unwind { &state } else { &after_call };
            let mut next = from.clone();
            let params = body.params_of(edge.block);
            let skip = usize::from(kind == EdgeKind::Unwind);
            for (k, arg) in body.list(edge.args).iter().enumerate() {
                let Some(param) = params.get(k + skip) else { continue };
                if let Some(&(p, m)) = from.get(arg) {
                    next.insert(*param, (p, m));
                    // The value and the parameter are one object from here on; only the
                    // parameter is followed.
                    next.insert(*arg, (p, UNKNOWN));
                }
            }
            let target = edge.block.0 as usize;
            let changed = match &mut entry[target] {
                Some(old) => join(old, &next),
                slot @ None => {
                    *slot = Some(next);
                    true
                }
            };
            if changed {
                work.push(target);
            }
        }
    }
    out.violations = violations.into_iter().filter(|(k, _)| !ok.contains(k)).map(|(_, v)| v).collect();
    out.exit = exit;
    out
}

fn escape(state: &mut State, v: ValueId, follow: Option<ValueId>, escaped: &mut bool) {
    if let Some(s) = state.get_mut(&v) {
        s.1 = UNKNOWN;
    }
    if follow == Some(v) {
        *escaped = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn step_call(
    body: &Body,
    protocols: &Protocols,
    callees: &dyn Callees,
    state: &mut State,
    callee: Callee,
    site: u32,
    args: &[ValueId],
    dsts: &[ValueId],
    span: Span,
    violations: &mut BTreeMap<(u32, u32), Violation>,
    ok: &mut std::collections::BTreeSet<(u32, u32)>,
    follow: Option<ValueId>,
    escaped: &mut bool,
) {
    let mut report = |p: usize, method: &str, states: Mask, through_call: bool| {
        violations.entry((span.start, span.end)).or_insert_with(|| Violation {
            span,
            protocol: protocols.list[p].owner.clone(),
            method: method.to_owned(),
            states: state_names(protocols, p, states),
            through_call,
        });
    };
    let mut handled_args: Vec<ValueId> = Vec::new();
    match callee {
        Callee::Virtual { receiver, selector } => {
            let method = body.symbols.get(selector);
            if let Some(&(p, mask)) = state.get(&receiver)
                && let Some(summary) = protocols.method(p, method)
            {
                let (next, errors) = apply(&summary, &AccessPath::root(Root::Receiver), protocols, p, mask);
                if errors != 0 && next == 0 {
                    report(p, method, mask, false);
                    state.insert(receiver, (p, 0));
                } else {
                    if mask != 0 {
                        ok.insert((span.start, span.end));
                    }
                    state.insert(receiver, (p, next));
                }
                handled_args.push(receiver);
            }
            if let Some(p) = protocols
                .list
                .iter()
                .position(|pr| pr.creators.iter().any(|c| c.strip_prefix('.') == Some(method)))
                && let Some(&d) = dsts.first()
            {
                state.insert(d, (p, 1 << protocols.state_index(p, &protocols.list[p].start).unwrap_or(0)));
            }
        }
        Callee::Static(sym) => {
            let name = body.symbols.get(sym);
            if let Some(&d) = dsts.first()
                && let Some(p) = protocols.static_creator(name)
            {
                state.insert(d, (p, 1 << protocols.state_index(p, &protocols.list[p].start).unwrap_or(0)));
            }
            if name.ends_with(".<init>") {
                // A constructor gets the object it initialises first.
                handled_args.extend(args.first().copied());
            }
            if let Some((key, summary)) = callees.summary(site) {
                for (k, arg) in args.iter().enumerate() {
                    let Some(&(p, mask)) = state.get(arg) else { continue };
                    let path = AccessPath::root(Root::Param(u16::try_from(k).unwrap_or(u16::MAX)));
                    let (next, errors) = apply(&summary, &path, protocols, p, mask);
                    if errors != 0 && next == 0 {
                        report(p, &key.path, mask, true);
                        state.insert(*arg, (p, 0));
                    } else {
                        if mask != 0 {
                            ok.insert((span.start, span.end));
                        }
                        state.insert(*arg, (p, next));
                    }
                    handled_args.push(*arg);
                }
            }
        }
        Callee::Value(_) | Callee::Unknown(_) => {}
    }
    for arg in args {
        if !handled_args.contains(arg) {
            escape(state, *arg, follow, escaped);
        }
    }
}

/// The summary of a body: for each parameter that it calls protocol methods on, and each
/// state, the state it leaves the parameter in or a violation.
fn summarize(body: &Body, protocols: &Protocols, callees: &dyn Callees) -> Summary {
    let mut specs = Vec::new();
    for index in 0..body.params.len() {
        let Some(value) = body
            .values
            .iter()
            .position(|v| matches!(v.def, Def::Param { block: BlockId(0), index: i } if i as usize == index))
        else {
            continue;
        };
        let value = ValueId(u32::try_from(value).unwrap_or(u32::MAX));
        let Some(path) = param_path(body, index) else { continue };
        for p in protocols_used(body, protocols, value) {
            for (s, name) in protocols.list[p].states.iter().enumerate() {
                let r = run(body, protocols, callees, Some((value, p, 1 << s)));
                let pre =
                    Conj { atoms: vec![Atom::State { path: path.clone(), state: name.as_str().into() }] };
                // States are named alike across protocols (`Open`, `Closed`), and a
                // transition reads the same for each, so the kind is left out: equal specs
                // of several protocols are one.
                let kind: Box<str> = "state".into();
                if r.escaped {
                    specs.push(Spec {
                        pre,
                        post: Post {
                            res: vec![ResEdit { path: path.clone(), kind, op: ResOp::Unknown }],
                            ..Post::default()
                        },
                        ..Spec::default()
                    });
                    continue;
                }
                match r.exit {
                    None if !r.violations.is_empty() => specs.push(Spec {
                        pre,
                        latent: vec![Latent {
                            kind: IssueKind::TypestateViolation,
                            when: Conj::default(),
                            level: 0,
                            trace: TraceKey::default(),
                        }],
                        ..Spec::default()
                    }),
                    Some(m) if m != 1 << s => {
                        let op = if m.is_power_of_two() && m & UNKNOWN == 0 {
                            ResOp::ToState(
                                protocols.list[p].states[m.trailing_zeros() as usize].as_str().into(),
                            )
                        } else {
                            ResOp::Unknown
                        };
                        specs.push(Spec {
                            pre,
                            post: Post {
                                res: vec![ResEdit { path: path.clone(), kind, op }],
                                ..Post::default()
                            },
                            ..Spec::default()
                        });
                    }
                    _ => {}
                }
            }
        }
    }
    Summary { specs, ..Summary::default() }.canonical()
}

/// The protocols whose methods a body calls on a value, directly or by passing it to a
/// call: by method names alone, since the value's type is not known.
fn protocols_used(body: &Body, protocols: &Protocols, value: ValueId) -> Vec<usize> {
    let mut out = Vec::new();
    for block in &body.blocks {
        let calls = body.insts[block.range()]
            .iter()
            .filter_map(|i| if let Inst::Call(c) = i { Some(c) } else { None })
            .chain(if let Terminator::Call { call, .. } = &block.term { Some(call) } else { None });
        for call in calls {
            if let Callee::Virtual { receiver, selector } = call.callee
                && receiver == value
            {
                let method = body.symbols.get(selector);
                for (p, pr) in protocols.list.iter().enumerate() {
                    if pr.mentions(method) && !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out
}

/// The domain the summary engine solves.
struct TypestateDomain<'p> {
    protocols: &'p Protocols,
}

struct EngineCallees<'c> {
    callees: &'c dyn CalleeSummaries<Summary>,
}

impl Callees for EngineCallees<'_> {
    fn summary(&self, site: u32) -> Option<(FuncKey, Summary)> {
        let Targets::Known(keys) = self.callees.targets(site)? else { return None };
        let [key] = keys.as_slice() else { return None };
        let s = self.callees.summary(key, Component::Resources)?;
        Some((key.clone(), s.clone()))
    }
}

impl Domain for TypestateDomain<'_> {
    type Input = Body;
    type Out = Summary;

    fn analyze(&self, body: &Body, callees: &dyn CalleeSummaries<Self::Out>) -> Self::Out {
        summarize(body, self.protocols, &EngineCallees { callees })
    }

    fn initial(&self, _: &FuncKey) -> Self::Out {
        Summary::default()
    }

    fn widen(&self, func: &FuncKey, previous: &Self::Out, next: Self::Out) -> Self::Out {
        if previous.fingerprint(Component::Resources) == next.fingerprint(Component::Resources) {
            next
        } else {
            self.top(func)
        }
    }

    fn top(&self, _: &FuncKey) -> Self::Out {
        Summary::default()
    }
}

struct FileBodies<'b> {
    bodies: &'b [&'b Body],
}

impl Bodies for FileBodies<'_> {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Body)) -> bool {
        match self.bodies.iter().find(|b| &b.func == func) {
            Some(b) => {
                f(b);
                true
            }
            None => false,
        }
    }
}

/// The function of the file a static call goes to: the one body whose path is the
/// callee's name or ends in `.name`, if there is exactly one.
fn local_target(bodies: &[&Body], name: &str) -> Option<FuncKey> {
    let short = name.rsplit('.').next().unwrap_or(name);
    let mut found = bodies.iter().filter(|b| {
        // Without a signature, as `Type.method(int)` has.
        let path = b.func.path.split('(').next().unwrap_or(&b.func.path);
        path == name
            || path.ends_with(&format!(".{name}"))
            || (name == short && path.rsplit('.').next() == Some(short))
    });
    let first = found.next()?;
    found.next().is_none().then(|| first.func.clone())
}

struct Solved<'s> {
    store: &'s Store<Summary>,
    sites: Vec<(u32, FuncKey)>,
}

impl Callees for Solved<'_> {
    fn summary(&self, site: u32) -> Option<(FuncKey, Summary)> {
        let (_, key) = self.sites.iter().find(|(s, _)| *s == site)?;
        Some((key.clone(), self.store.get(key)?.clone()))
    }
}

/// Checks the bodies of a file: computes the summaries of its functions on the summary
/// engine, then follows the objects of each body. Returns, per body, its violations.
#[must_use]
pub fn check(bodies: &[&Body], protocols: &Protocols) -> Vec<Vec<Violation>> {
    if protocols.list.is_empty() || bodies.is_empty() {
        return bodies.iter().map(|_| Vec::new()).collect();
    }
    let mut graph = CallGraph::new();
    let mut targets: BTreeMap<FuncKey, Vec<(u32, FuncKey)>> = BTreeMap::new();
    let mut nodes = Vec::new();
    for body in bodies {
        let mut sites = Vec::new();
        for block in &body.blocks {
            let calls = body.insts[block.range()]
                .iter()
                .filter_map(|i| if let Inst::Call(c) = i { Some(c) } else { None })
                .chain(if let Terminator::Call { call, .. } = &block.term { Some(call) } else { None });
            for call in calls {
                let t = match call.callee {
                    Callee::Static(sym) => local_target(bodies, body.symbols.get(sym)),
                    _ => None,
                };
                if let Some(t) = &t {
                    targets.entry(body.func.clone()).or_default().push((call.site, t.clone()));
                }
                sites.push(CallTargets {
                    site: call.site,
                    targets: t.map_or(Targets::Unknown, |t| Targets::known(vec![t])),
                });
            }
        }
        nodes.push(FuncNode { key: body.func.clone(), body: body.fingerprint(), sites });
    }
    // Keys must be unique in a graph; bodies with a key seen before are checked alone.
    let mut seen = std::collections::BTreeSet::new();
    nodes.retain(|n| seen.insert(n.key.clone()));
    let _ = graph.set_file("file", nodes);
    let domain = TypestateDomain { protocols };
    let mut store: Store<Summary> = Store::new();
    tx0_interproc::solve_cold(&graph, &domain, &FileBodies { bodies }, &mut store, 1);
    bodies
        .iter()
        .map(|body| {
            let solved =
                Solved { store: &store, sites: targets.get(&body.func).cloned().unwrap_or_default() };
            run(body, protocols, &solved, None).violations
        })
        .collect()
}

/// Checks one body without summaries of other functions.
#[must_use]
pub fn check_body(body: &Body, protocols: &Protocols) -> Vec<Violation> {
    run(body, protocols, &NoCallees, None).violations
}
