//! Cold and incremental solving.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_ir::FuncKey;
use tx0_summary::Component;

use crate::graph::write_key;
use crate::hash::FxMap;
use crate::{
    Bodies, CallGraph, CallTargets, CalleeSummaries, Components, Domain, MAX_ITERATIONS, Targets, WIDEN_FROM,
};

/// One read of a callee output: which component, and its fingerprint at the time, or
/// `None` if the callee was not in the graph.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Dep {
    pub callee: FuncKey,
    pub component: Component,
    pub fp: Option<Fingerprint>,
}

/// The stored result of one function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry<S> {
    pub out: S,
    /// The component fingerprints of `out`, in the order of [`Component::ALL`].
    pub fps: [Fingerprint; 6],
    /// What the function read of callees outside its own cycle, sorted, without
    /// duplicates.
    pub deps: Vec<Dep>,
    /// The content address of `out`: bodies and targets of its component of the call
    /// graph, and the reads above.
    pub key: Fingerprint,
    /// Identifies the component of the call graph the function was solved in: its members
    /// and whether it is a cycle.
    pub group: Fingerprint,
    /// The function's cycle did not settle within [`MAX_ITERATIONS`] and `out` is
    /// [`Domain::top`].
    pub unconverged: bool,
}

/// Outputs per function, with what each one read.
#[derive(Clone, Debug)]
pub struct Store<S> {
    entries: FxMap<FuncKey, Entry<S>>,
    plan: Option<Plan>,
}

impl<S> Default for Store<S> {
    fn default() -> Self {
        Self { entries: FxMap::default(), plan: None }
    }
}

impl<S> Store<S> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The output of a function.
    #[must_use]
    pub fn get(&self, func: &FuncKey) -> Option<&S> {
        self.entries.get(func).map(|e| &e.out)
    }

    /// The stored entry of a function.
    #[must_use]
    pub fn entry(&self, func: &FuncKey) -> Option<&Entry<S>> {
        self.entries.get(func)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Functions whose cycle did not settle and got [`Domain::top`], sorted.
    #[must_use]
    pub fn unconverged(&self) -> Vec<&FuncKey> {
        let mut out: Vec<&FuncKey> =
            self.entries.iter().filter(|(_, e)| e.unconverged).map(|(k, _)| k).collect();
        out.sort_unstable();
        out
    }

    /// Every entry, sorted by stable key.
    #[must_use]
    pub fn sorted(&self) -> Vec<(&FuncKey, &Entry<S>)> {
        let mut out: Vec<_> = self.entries.iter().collect();
        out.sort_unstable_by(|a, b| a.0.cmp(b.0));
        out
    }
}

/// What a cold solve did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ColdStats {
    pub funcs: usize,
    pub sccs: usize,
    /// Components with more than one function or a call to itself.
    pub cyclic: usize,
    pub largest: usize,
    /// Calls of [`Domain::analyze`].
    pub analyses: u64,
    /// Cycles set to [`Domain::top`] after [`MAX_ITERATIONS`].
    pub topped: usize,
}

/// What an incremental update did.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Wave {
    /// Functions analysed again, sorted.
    pub recomputed: Vec<FuncKey>,
    /// Functions whose output changed in some component, sorted.
    pub changed: Vec<FuncKey>,
    /// Functions that left the graph, sorted.
    pub removed: Vec<FuncKey>,
    /// Components solved again.
    pub sccs: usize,
    /// Calls of [`Domain::analyze`].
    pub analyses: u64,
    /// Whether the components of the call graph were computed again.
    pub replanned: bool,
    /// Recomputed functions whose cycle did not settle and got [`Domain::top`], sorted.
    pub unconverged: Vec<FuncKey>,
}

// ---------------------------------------------------------------------------------------
// The plan: strongly connected components in bottom-up order.

/// Lists per component in one array, with offsets: `items[start[c]..start[c + 1]]`.
#[derive(Clone, Debug, Default)]
struct Lists {
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Lists {
    fn get(&self, c: u32) -> &[u32] {
        let c = c as usize;
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    fn push(&mut self, list: &[u32]) {
        if self.start.is_empty() {
            self.start.push(0);
        }
        self.items.extend_from_slice(list);
        self.start.push(u32::try_from(self.items.len()).expect("fewer than 2^32 entries"));
    }
}

/// The strongly connected components of the call graph, in bottom-up order: every
/// component comes after the components it calls. Flat arrays, a few allocations for the
/// whole graph.
#[derive(Clone, Debug)]
struct Plan {
    generation: u64,
    /// Component per function id; `u32::MAX` for ids not in the graph.
    comp_of: Vec<u32>,
    /// Members per component, sorted by stable key.
    members: Lists,
    /// Components of callees per component, without itself.
    callees: Lists,
    /// Components of callers per component, without itself.
    callers: Lists,
    /// More than one member, or a call to itself.
    cyclic: Vec<bool>,
}

impl Plan {
    fn new(graph: &CallGraph) -> Self {
        let n = graph.capacity();
        let live = |id: u32| graph.node(id).is_some();
        let mut comp_of = vec![u32::MAX; n];
        let mut members = Lists::default();
        let mut cyclic: Vec<bool> = Vec::new();
        // Tarjan's algorithm without recursion. Components come out callees first.
        let mut index = vec![u32::MAX; n];
        let mut low = vec![0u32; n];
        let mut stack: Vec<u32> = Vec::new();
        let mut frames: Vec<(u32, usize)> = Vec::new();
        let mut next = 0u32;
        let mut group: Vec<u32> = Vec::new();
        for root in 0..u32::try_from(n).expect("ids fit u32") {
            if !live(root) || index[root as usize] != u32::MAX {
                continue;
            }
            index[root as usize] = next;
            low[root as usize] = next;
            next += 1;
            stack.push(root);
            frames.push((root, 0));
            while let Some(frame) = frames.last_mut() {
                let v = frame.0;
                let callees = &graph.node(v).expect("live").callees;
                if let Some(&w) = callees.get(frame.1) {
                    frame.1 += 1;
                    if !live(w) {
                        continue;
                    }
                    if index[w as usize] == u32::MAX {
                        index[w as usize] = next;
                        low[w as usize] = next;
                        next += 1;
                        stack.push(w);
                        frames.push((w, 0));
                    } else if comp_of[w as usize] == u32::MAX {
                        // Still on the stack: not yet assigned to a component.
                        low[v as usize] = low[v as usize].min(index[w as usize]);
                    }
                    continue;
                }
                frames.pop();
                if let Some(&(u, _)) = frames.last() {
                    low[u as usize] = low[u as usize].min(low[v as usize]);
                }
                if low[v as usize] == index[v as usize] {
                    let c = u32::try_from(cyclic.len()).expect("components fit u32");
                    group.clear();
                    loop {
                        let w = stack.pop().expect("v is on the stack");
                        comp_of[w as usize] = c;
                        group.push(w);
                        if w == v {
                            break;
                        }
                    }
                    if group.len() > 1 {
                        group.sort_unstable_by(|&a, &b| graph.key(a).cmp(graph.key(b)));
                    }
                    let self_call =
                        group.len() == 1 && graph.node(v).expect("live").callees.binary_search(&v).is_ok();
                    cyclic.push(group.len() > 1 || self_call);
                    members.push(&group);
                }
            }
        }
        let (down, up) = Self::edges(graph, &comp_of, &mut members, cyclic.len());
        Self { generation: graph.generation(), comp_of, members, callees: down, callers: up, cyclic }
    }

    /// Callees and callers per component.
    fn edges(graph: &CallGraph, comp_of: &[u32], members: &mut Lists, comps: usize) -> (Lists, Lists) {
        let mut callees = Lists::default();
        let mut list: Vec<u32> = Vec::new();
        let mut fan_in = vec![0u32; comps];
        for c in 0..u32::try_from(comps).expect("components fit u32") {
            list.clear();
            for &m in members.get(c) {
                for &w in &graph.node(m).expect("live").callees {
                    let wc = comp_of.get(w as usize).copied().unwrap_or(u32::MAX);
                    if wc != u32::MAX && wc != c {
                        list.push(wc);
                    }
                }
            }
            list.sort_unstable();
            list.dedup();
            for &wc in &list {
                fan_in[wc as usize] += 1;
            }
            callees.push(&list);
        }
        // Callers by counting sort, so each list is sorted.
        let mut start = Vec::with_capacity(comps + 1);
        start.push(0u32);
        for &f in &fan_in {
            start.push(start.last().copied().unwrap_or(0) + f);
        }
        let mut fill = start.clone();
        let mut items = vec![0u32; callees.items.len()];
        for c in 0..u32::try_from(comps).expect("components fit u32") {
            for &wc in callees.get(c) {
                items[fill[wc as usize] as usize] = c;
                fill[wc as usize] += 1;
            }
        }
        if callees.start.is_empty() {
            callees.start.push(0);
            members.start.push(0);
        }
        (callees, Lists { start, items })
    }

    fn len(&self) -> usize {
        self.cyclic.len()
    }

    /// Identifies a component by its members. An acyclic single function needs no hash:
    /// it is told apart from every cycle by the cycle's hash.
    fn group(&self, graph: &CallGraph, c: u32) -> Fingerprint {
        if !self.cyclic[c as usize] {
            return Fingerprint::from_bytes([0; 32]);
        }
        let members = self.members.get(c);
        let mut h = templates().group.clone();
        h.write(&members.len());
        for &m in members {
            write_key(&mut h, graph.key(m));
        }
        h.finish()
    }
}

/// Hashers with their domain already derived; cloning one is cheaper than deriving.
struct Templates {
    group: StableHasher,
    key: StableHasher,
}

fn templates() -> &'static Templates {
    static TEMPLATES: OnceLock<Templates> = OnceLock::new();
    TEMPLATES.get_or_init(|| Templates {
        group: StableHasher::new("tx0 interproc group v1"),
        key: StableHasher::new("tx0 interproc key v1"),
    })
}

// ---------------------------------------------------------------------------------------
// Solving one component.

/// Where solved outputs of other components are.
trait Lookup<S>: Sync {
    fn get(&self, id: u32) -> Option<&Entry<S>>;
}

impl<S: Sync + Send> Lookup<S> for Vec<OnceLock<Entry<S>>> {
    fn get(&self, id: u32) -> Option<&Entry<S>> {
        self[id as usize].get()
    }
}

struct Stored<'a, S> {
    graph: &'a CallGraph,
    entries: &'a FxMap<FuncKey, Entry<S>>,
}

impl<S: Sync> Lookup<S> for Stored<'_, S> {
    fn get(&self, id: u32) -> Option<&Entry<S>> {
        self.entries.get(self.graph.key(id))
    }
}

/// What a domain sees while one member of a component is analysed.
struct Cx<'a, S> {
    graph: &'a CallGraph,
    sites: &'a [CallTargets],
    comp_of: &'a [u32],
    this: u32,
    members: &'a [u32],
    current: &'a [S],
    lookup: &'a dyn Lookup<S>,
    deps: RefCell<Vec<Dep>>,
}

impl<S> CalleeSummaries<S> for Cx<'_, S> {
    fn targets(&self, site: u32) -> Option<&Targets> {
        self.sites.binary_search_by_key(&site, |s| s.site).ok().map(|i| &self.sites[i].targets)
    }

    fn summary(&self, callee: &FuncKey, component: Component) -> Option<&S> {
        let id = self.graph.id(callee).filter(|&id| self.graph.node(id).is_some());
        let Some(id) = id else {
            self.deps.borrow_mut().push(Dep { callee: callee.clone(), component, fp: None });
            return None;
        };
        if self.comp_of[id as usize] == self.this {
            let at = self.members.iter().position(|&m| m == id).expect("member of this component");
            return Some(&self.current[at]);
        }
        let entry = self.lookup.get(id);
        let fp = entry.map(|e| e.fps[component.index()]);
        self.deps.borrow_mut().push(Dep { callee: callee.clone(), component, fp });
        entry.map(|e| &e.out)
    }
}

fn fingerprints<S: Components>(out: &S) -> [Fingerprint; 6] {
    Component::ALL.map(|c| out.fingerprint(c))
}

struct Solved<S> {
    entries: Vec<(u32, Entry<S>)>,
    analyses: u64,
    topped: bool,
}

/// Solves one component. Members of a cycle start from [`Domain::initial`] and iterate
/// together (each iteration reads the previous one), widened from [`WIDEN_FROM`], and are
/// set to [`Domain::top`] if they have not settled after [`MAX_ITERATIONS`]. Nothing depends
/// on earlier solves, so a solve in a warm update equals the cold one.
fn solve_comp<D: Domain>(
    graph: &CallGraph,
    plan: &Plan,
    c: u32,
    domain: &D,
    bodies: &dyn Bodies<D::Input>,
    lookup: &dyn Lookup<D::Out>,
) -> Solved<D::Out> {
    let members = plan.members.get(c);
    let cyclic = plan.cyclic[c as usize];
    let keys: Vec<&FuncKey> = members.iter().map(|&m| graph.key(m)).collect();
    let mut current: Vec<D::Out> =
        if cyclic { keys.iter().map(|k| domain.initial(k)).collect() } else { Vec::new() };
    let mut deps: Vec<Vec<Dep>> = vec![Vec::new(); members.len()];
    let mut analyses = 0u64;
    let mut topped = false;
    let mut missing = vec![false; members.len()];
    let mut iteration = 0u32;
    loop {
        iteration += 1;
        let mut next: Vec<D::Out> = Vec::with_capacity(members.len());
        for (i, &m) in members.iter().enumerate() {
            let node = graph.node(m).expect("live");
            let cx = Cx {
                graph,
                sites: &node.func.sites,
                comp_of: &plan.comp_of,
                this: c,
                members,
                current: &current,
                lookup,
                deps: RefCell::new(std::mem::take(&mut deps[i])),
            };
            let mut out = None;
            let found =
                bodies.with_body(keys[i], &mut |body: &D::Input| out = Some(domain.analyze(body, &cx)));
            deps[i] = cx.deps.into_inner();
            let out = match out {
                Some(out) if found => {
                    analyses += 1;
                    out
                }
                _ => {
                    missing[i] = true;
                    domain.top(keys[i])
                }
            };
            let out = if cyclic && iteration >= WIDEN_FROM && !missing[i] {
                domain.widen(keys[i], &current[i], out)
            } else {
                out
            };
            next.push(out);
        }
        if !cyclic || next == current {
            current = next;
            break;
        }
        if iteration >= MAX_ITERATIONS {
            current = keys.iter().map(|k| domain.top(k)).collect();
            topped = true;
            break;
        }
        current = next;
    }
    let group = plan.group(graph, c);
    // The key covers the bodies and targets of every member, since members of a cycle
    // read each other.
    let mut base = templates().key.clone();
    base.write(&group);
    for &m in members {
        let node = graph.node(m).expect("live");
        base.write(&node.func.body);
        base.write(&node.targets_fp);
    }
    let entries = members
        .iter()
        .zip(current)
        .zip(deps)
        .map(|((&m, out), mut deps)| {
            deps.sort_unstable();
            deps.dedup();
            let mut h = base.clone();
            write_key(&mut h, graph.key(m));
            h.write(&deps.len());
            for d in &deps {
                write_key(&mut h, &d.callee);
                h.write(&(d.component as u8));
                match d.fp {
                    Some(fp) => {
                        h.write(&1u8);
                        h.write(&fp);
                    }
                    None => h.write(&0u8),
                }
            }
            let fps = fingerprints(&out);
            (m, Entry { out, fps, deps, key: h.finish(), group, unconverged: topped })
        })
        .collect();
    Solved { entries, analyses, topped }
}

// ---------------------------------------------------------------------------------------
// Cold.

/// Solves every function of `graph` from scratch into `store`, with `threads` workers.
/// Components are taken from a ready queue as soon as their callees are done; the order
/// in which they are taken never reaches a result, so the result does not depend on
/// `threads`.
///
/// # Panics
///
/// If a worker thread panics, which happens only when the domain panics.
pub fn solve_cold<D: Domain>(
    graph: &CallGraph,
    domain: &D,
    bodies: &dyn Bodies<D::Input>,
    store: &mut Store<D::Out>,
    threads: usize,
) -> ColdStats {
    let plan = Plan::new(graph);
    let n_comps = plan.len();
    let results: Vec<OnceLock<Entry<D::Out>>> = (0..graph.capacity()).map(|_| OnceLock::new()).collect();
    let pending: Vec<AtomicU32> = (0..u32::try_from(n_comps).expect("fits u32"))
        .map(|c| AtomicU32::new(u32::try_from(plan.callees.get(c).len()).expect("fits u32")))
        .collect();
    let mut ready = BinaryHeap::new();
    for c in 0..u32::try_from(n_comps).expect("fits u32") {
        if plan.callees.get(c).is_empty() {
            ready.push(Reverse(c));
        }
    }
    let queue = Mutex::new((ready, 0usize));
    let wake = Condvar::new();
    let analyses = std::sync::atomic::AtomicU64::new(0);
    let topped = std::sync::atomic::AtomicUsize::new(0);
    let worker = || {
        loop {
            let c = {
                let mut q = queue.lock().expect("queue lock");
                loop {
                    if let Some(Reverse(c)) = q.0.pop() {
                        break Some(c);
                    }
                    if q.1 == n_comps {
                        break None;
                    }
                    q = wake.wait(q).expect("queue lock");
                }
            };
            let Some(c) = c else { return };
            let solved = solve_comp(graph, &plan, c, domain, bodies, &results);
            analyses.fetch_add(solved.analyses, Ordering::Relaxed);
            if solved.topped {
                topped.fetch_add(1, Ordering::Relaxed);
            }
            for (m, entry) in solved.entries {
                let _ = results[m as usize].set(entry);
            }
            let mut newly = Vec::new();
            for &caller in plan.callers.get(c) {
                if pending[caller as usize].fetch_sub(1, Ordering::AcqRel) == 1 {
                    newly.push(Reverse(caller));
                }
            }
            let mut q = queue.lock().expect("queue lock");
            q.0.extend(newly);
            q.1 += 1;
            drop(q);
            wake.notify_all();
        }
    };
    let threads = threads.clamp(1, n_comps.max(1));
    if threads == 1 {
        worker();
    } else {
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(worker);
            }
        });
    }
    let mut stats = ColdStats {
        funcs: graph.len(),
        sccs: n_comps,
        cyclic: plan.cyclic.iter().filter(|&&c| c).count(),
        largest: (0..u32::try_from(n_comps).expect("fits u32"))
            .map(|c| plan.members.get(c).len())
            .max()
            .unwrap_or(0),
        analyses: analyses.into_inner(),
        topped: topped.into_inner(),
    };
    stats.funcs = graph.len();
    store.entries.clear();
    store.entries.reserve(graph.len());
    for (id, slot) in results.into_iter().enumerate() {
        if let Some(entry) = slot.into_inner() {
            store.entries.insert(graph.key(u32::try_from(id).expect("fits u32")).clone(), entry);
        }
    }
    store.plan = Some(plan);
    stats
}

// ---------------------------------------------------------------------------------------
// Warm.

/// Components waiting to be solved again, smallest index (callees) first. Sparse: its
/// size is the wave's, not the project's.
#[derive(Default)]
struct Frontier {
    queue: BTreeSet<u32>,
}

impl Frontier {
    fn mark(&mut self, c: u32) {
        self.queue.insert(c);
    }

    /// Marks the components of callers of `id` that read something of it that is now
    /// different, or that the function is gone.
    fn check_callers<S>(&mut self, graph: &CallGraph, plan: &Plan, store: &Store<S>, id: u32) {
        let live = |id: u32| graph.node(id).is_some();
        let key = graph.key(id);
        let now = store.entries.get(key);
        for &caller in graph.reverse_callers(id) {
            if !live(caller) {
                continue;
            }
            let cc = plan.comp_of[caller as usize];
            if live(id) && plan.comp_of[id as usize] == cc {
                continue;
            }
            let stale = store.entries.get(graph.key(caller)).is_none_or(|e| {
                e.deps
                    .iter()
                    .filter(|d| &d.callee == key)
                    .any(|d| d.fp != now.map(|n| n.fps[d.component.index()]))
            });
            if stale {
                self.mark(cc);
            }
        }
    }
}

/// Brings `store` up to date after `changed` functions were added, removed, or got a new
/// body or new targets in `graph` (as [`CallGraph::set_file`] returns them). The store must
/// hold a solve of the graph before those changes.
///
/// Components are solved again callees first. A caller's component joins the wave only if
/// one of its recorded reads now differs, so the wave stops where outputs stop changing.
/// Waves are solved on the calling thread: they are small, and their order is sequential
/// by nature; `threads` is reserved for large waves.
///
/// # Panics
///
/// With 2^32 or more components, or when the domain panics.
pub fn update<D: Domain>(
    graph: &CallGraph,
    domain: &D,
    bodies: &dyn Bodies<D::Input>,
    store: &mut Store<D::Out>,
    changed: &[FuncKey],
    _threads: usize,
) -> Wave {
    let mut wave = Wave::default();
    let plan = match store.plan.take() {
        Some(plan) if plan.generation == graph.generation() => plan,
        _ => {
            wave.replanned = true;
            Plan::new(graph)
        }
    };
    let mut frontier = Frontier::default();
    // Functions that left the graph; their callers are checked.
    let mut gone: Vec<u32> = Vec::new();
    for key in changed {
        let id = graph.id(key);
        if let Some(id) = id.filter(|&id| graph.node(id).is_some()) {
            frontier.mark(plan.comp_of[id as usize]);
            continue;
        }
        if store.entries.remove(key).is_some() {
            wave.removed.push(key.clone());
        }
        gone.extend(id);
    }
    if wave.replanned {
        // A component whose membership changed is solved again even if no member changed:
        // its members read each other differently now.
        for c in 0..u32::try_from(plan.len()).expect("fits u32") {
            let group = plan.group(graph, c);
            if plan
                .members
                .get(c)
                .iter()
                .any(|&m| store.entries.get(graph.key(m)).is_none_or(|e| e.group != group))
            {
                frontier.mark(c);
            }
        }
    }
    for id in gone {
        frontier.check_callers(graph, &plan, store, id);
    }
    let mut recomputed = Vec::new();
    let mut outputs_changed = Vec::new();
    let mut unconverged = Vec::new();
    // Each component is solved at most once per update: callers have larger indexes than
    // their callees, and a component is queued once. So a wave is bounded by the number
    // of components, whatever the domain does.
    while let Some(c) = frontier.queue.pop_first() {
        wave.sccs += 1;
        let solved = solve_comp(graph, &plan, c, domain, bodies, &Stored { graph, entries: &store.entries });
        wave.analyses += solved.analyses;
        let mut moved = Vec::new();
        for (m, entry) in solved.entries {
            let key = graph.key(m);
            recomputed.push(m);
            if entry.unconverged {
                unconverged.push(m);
            }
            if store.entries.get(key).is_none_or(|old| old.fps != entry.fps) {
                moved.push(m);
            }
            store.entries.insert(key.clone(), entry);
        }
        for &m in &moved {
            frontier.check_callers(graph, &plan, store, m);
        }
        outputs_changed.extend(moved);
    }
    let keys = |ids: Vec<u32>| {
        let mut out: Vec<FuncKey> = ids.into_iter().map(|id| graph.key(id).clone()).collect();
        out.sort_unstable();
        out.dedup();
        out
    };
    wave.recomputed = keys(recomputed);
    wave.changed = keys(outputs_changed);
    wave.unconverged = keys(unconverged);
    wave.removed.sort_unstable();
    store.plan = Some(plan);
    wave
}
