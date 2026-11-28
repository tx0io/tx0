use std::collections::{BTreeMap, HashMap};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::{Analysis, Direction, Lattice, Limits, solve};
use tx0_ir::{BlockId, Body, Call, Callee, EdgeKind, Inst, OpKind, Pooled, Span, Terminator, ValueId};
use tx0_java::kind::{CLASS_TYPE, NEW_EXPR, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxTree;

use super::flow::{Flow, node_at};
use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;

/// ```java
/// BufferedReader reader = new BufferedReader(new FileReader(path));
/// String header = reader.readLine();
/// if (header == null) {
///     return List.of(); // the file stays open
/// }
/// ...
/// reader.close();
/// ```
///
/// A file, socket or connection that a method opens and closes on most paths, but not on
/// one that returns, leaks a handle every time that path is taken; enough of them and the
/// process runs out of file descriptors or connections. `try`-with-resources closes on
/// every path.
///
/// The rule follows each method through the shared IR and tracks which resources may be
/// open. A resource is opened by `new` of a file stream, reader, writer, random access
/// file, socket or archive, or by the factories of `Files`, `FileChannel.open` and
/// `DriverManager.getConnection`; a buffering or decoding wrapper created around one
/// shares its fate. It is closed by `close()` on it or on its wrapper, and where a branch
/// finds it `null`, or equal to something else such as `System.in`, it was not opened.
/// Reported is a resource the method closes somewhere that may still be open where the
/// method returns, also after an exception from a call on the resource itself, such as a
/// failed read, that a `catch` clause turns into a return. Exceptions from other calls are
/// left out as unlikely. A resource that is passed to a method, stored, returned or
/// captured is someone else's to close and left alone, and so is one whose every `close()`
/// sits under an `if` that tests something else, such as a flag that says whether the
/// method owns it, which the analysis does not follow. A resource that is never closed at all
/// is reported by `unclosed-resource`.
pub(crate) struct ResourceOpenOnReturn(RuleInfo);

impl ResourceOpenOnReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "resource-open-on-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-772"],
            "a resource the method closes on some paths is still open on a path that returns",
        ))
    }
}

impl Default for ResourceOpenOnReturn {
    fn default() -> Self {
        Self::new()
    }
}

/// Classes whose construction opens a resource of the system.
const OPENED: [&str; 10] = [
    "java.io.FileInputStream",
    "java.io.FileOutputStream",
    "java.io.FileReader",
    "java.io.FileWriter",
    "java.io.RandomAccessFile",
    "java.net.Socket",
    "java.net.ServerSocket",
    "java.util.zip.ZipFile",
    "java.util.jar.JarFile",
    "java.nio.channels.FileChannel",
];

/// Classes that wrap a stream, reader or writer and close it when they are closed.
const WRAPPERS: [&str; 24] = [
    "java.io.BufferedReader",
    "java.io.BufferedWriter",
    "java.io.BufferedInputStream",
    "java.io.BufferedOutputStream",
    "java.io.InputStreamReader",
    "java.io.OutputStreamWriter",
    "java.io.DataInputStream",
    "java.io.DataOutputStream",
    "java.io.ObjectInputStream",
    "java.io.ObjectOutputStream",
    "java.io.PrintWriter",
    "java.io.PrintStream",
    "java.io.LineNumberReader",
    "java.io.PushbackInputStream",
    "java.io.PushbackReader",
    "java.util.zip.GZIPInputStream",
    "java.util.zip.GZIPOutputStream",
    "java.util.zip.ZipInputStream",
    "java.util.zip.ZipOutputStream",
    "java.util.zip.InflaterInputStream",
    "java.util.zip.DeflaterOutputStream",
    "java.util.jar.JarInputStream",
    "java.util.jar.JarOutputStream",
    "java.util.Scanner",
];

/// Static factories that open a resource, by the class's simple name and the method.
const FACTORIES: [(&str, &str); 12] = [
    ("Files", "newInputStream"),
    ("Files", "newOutputStream"),
    ("Files", "newBufferedReader"),
    ("Files", "newBufferedWriter"),
    ("Files", "newByteChannel"),
    ("Files", "newDirectoryStream"),
    ("Files", "lines"),
    ("Files", "list"),
    ("Files", "walk"),
    ("Files", "find"),
    ("FileChannel", "open"),
    ("DriverManager", "getConnection"),
];

/// Methods that hand on what a resource holds, so that someone else may close it.
const HANDING_ON: [&str; 5] = ["getChannel", "getFD", "getInputStream", "getOutputStream", "iterator"];

/// A call that creates a resource: where it is, the value that is the resource, and the
/// value it wraps, if it is a wrapper.
#[derive(Clone, Copy, Debug)]
struct Site {
    block: BlockId,
    inst: Option<usize>,
    span: Span,
    value: ValueId,
    wraps: Option<ValueId>,
}

/// What kind of resource a call creates, if any, from its syntax.
fn creates(
    body: &Body,
    call: &Call<Pooled>,
    span: Span,
    tree: &SyntaxTree,
    scopes: &Scopes<'_>,
) -> Option<(bool, ValueId, Option<ValueId>)> {
    let Callee::Static(sym) = call.callee else { return None };
    let name = body.symbol(sym);
    if let Some(class) = name.strip_suffix(".<init>") {
        let simple = class.rsplit('.').next().unwrap_or(class);
        let simple = simple.split('<').next().unwrap_or(simple);
        let opened = OPENED.iter().any(|q| q.ends_with(&format!(".{simple}")));
        let wrapper = WRAPPERS.iter().any(|q| q.ends_with(&format!(".{simple}")));
        if !opened && !wrapper {
            return None;
        }
        let node = node_at(tree, span).filter(|n| n.kind() == NEW_EXPR)?;
        let ty = node.child(CLASS_TYPE)?;
        let list: &[&str] = if opened { &OPENED } else { &WRAPPERS };
        if !list.iter().any(|q| names_type(scopes, ty, q)) {
            return None;
        }
        let args = body.list(call.args);
        let object = *args.first()?;
        return Some((opened, object, if opened { None } else { args.get(1).copied() }));
    }
    let (class, method) = name.rsplit_once('.')?;
    let class = class.rsplit('.').next().unwrap_or(class);
    if FACTORIES.contains(&(class, method)) {
        return Some((true, *body.list(call.dsts).first()?, None));
    }
    None
}

/// The resources of one body, in groups that close together, and what may hold them.
struct Resources {
    sites: Vec<Site>,
    /// The group of each site.
    group: Vec<u32>,
    /// The groups each value may hold.
    holds: HashMap<ValueId, Vec<u32>>,
    /// Calls of `close`, by block and instruction, with the groups they close.
    closes: Vec<(BlockId, Option<usize>, Vec<u32>, Span)>,
    /// Groups that someone else may close.
    escaped: Vec<u32>,
    /// The blocks that end in a call on a resource.
    io: Vec<BlockId>,
}

fn calls(body: &Body) -> impl Iterator<Item = (BlockId, Option<usize>, &Call<Pooled>, Span)> {
    body.block_ids().flat_map(move |id| {
        let block = body.block(id);
        let spans = body.spans_of(id);
        let insts = body.insts_of(id).iter().enumerate().filter_map(move |(i, inst)| match inst {
            Inst::Call(call) => Some((id, Some(i), call, spans[i])),
            _ => None,
        });
        let term = match &block.term {
            Terminator::Call { call, .. } => Some((id, None, call, block.term_span)),
            _ => None,
        };
        insts.chain(term)
    })
}

#[allow(clippy::too_many_lines, reason = "one pass per fact, in order")]
fn resources(body: &Body, tree: &SyntaxTree, scopes: &Scopes<'_>) -> Option<Resources> {
    let mut sites = Vec::new();
    let mut opened_any = false;
    for (block, inst, call, span) in calls(body) {
        if let Some((opened, value, wraps)) = creates(body, call, span, tree, scopes) {
            opened_any |= opened;
            sites.push(Site { block, inst, span, value, wraps });
        }
    }
    if !opened_any {
        return None;
    }
    let mut holds: HashMap<ValueId, Vec<u32>> = HashMap::new();
    let mut group: Vec<u32> = (0..u32::try_from(sites.len()).ok()?).collect();
    // A wrapper joins the group of what it wraps; a wrapper of nothing tracked is dropped.
    for i in 0..sites.len() {
        holds.entry(sites[i].value).or_default();
        if let Some(inner) = sites[i].wraps {
            let inner_group = sites.iter().position(|s| s.value == inner).map(|j| group[j]);
            match inner_group {
                Some(g) => group[i] = g,
                None => group[i] = u32::MAX,
            }
        }
    }
    for (i, site) in sites.iter().enumerate() {
        if group[i] != u32::MAX {
            holds.entry(site.value).or_default().push(group[i]);
        }
    }
    holds.retain(|_, g| !g.is_empty());
    // What block parameters may hold, through the arguments of the edges into them.
    loop {
        let mut changed = false;
        for id in body.block_ids() {
            for (edge, kind) in body.block(id).term.edges() {
                let params = body.params_of(edge.block);
                let offset = usize::from(kind == EdgeKind::Unwind);
                for (i, arg) in body.list(edge.args).iter().enumerate() {
                    let Some(groups) = holds.get(arg).cloned() else { continue };
                    let Some(&param) = params.get(i + offset) else { continue };
                    let entry = holds.entry(param).or_default();
                    for g in groups {
                        if !entry.contains(&g) {
                            entry.push(g);
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut closes = Vec::new();
    let mut escaped: Vec<u32> = Vec::new();
    let escape = |v: ValueId, escaped: &mut Vec<u32>| {
        if let Some(groups) = holds.get(&v) {
            escaped.extend(groups);
        }
    };
    let wrapped: Vec<ValueId> =
        sites.iter().zip(&group).filter(|(_, g)| **g != u32::MAX).filter_map(|(s, _)| s.wraps).collect();
    for (block, inst, call, span) in calls(body) {
        if let Callee::Virtual { receiver, selector } = call.callee {
            let name = body.symbol(selector);
            if name == "close"
                && let Some(groups) = holds.get(&receiver)
            {
                closes.push((block, inst, groups.clone(), span));
            }
            if HANDING_ON.contains(&name) {
                escape(receiver, &mut escaped);
            }
        }
        let is_wrapper_site = sites.iter().any(|s| s.block == block && s.inst == inst && s.wraps.is_some());
        for (i, &arg) in body.list(call.args).iter().enumerate() {
            let own = sites.iter().any(|s| s.block == block && s.inst == inst && s.value == arg && i == 0);
            let wrapped_here = is_wrapper_site && i == 1 && wrapped.contains(&arg);
            if !own && !wrapped_here {
                escape(arg, &mut escaped);
            }
        }
    }
    for block in &body.blocks {
        for inst in &body.insts[block.range()] {
            match inst {
                Inst::Store { value, .. } => escape(*value, &mut escaped),
                Inst::Op { op: OpKind::Eq | OpKind::Ne, .. } | Inst::Load { .. } | Inst::Call(_) => {}
                other => body.uses(other, |v| escape(v, &mut escaped)),
            }
        }
        if let Terminator::Return(values) = &block.term {
            for &v in body.list(*values) {
                escape(v, &mut escaped);
            }
        }
    }
    escaped.sort_unstable();
    escaped.dedup();
    let io: Vec<BlockId> = calls(body)
        .filter(|(_, inst, call, _)| {
            inst.is_none()
                && matches!(call.callee, Callee::Virtual { receiver, .. } if holds.contains_key(&receiver))
        })
        .map(|(block, ..)| block)
        .collect();
    Some(Resources { sites, group, holds, closes, escaped, io })
}

/// The resources that may be open: the spans of the sites that opened them, with their
/// groups.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Open(Vec<(Span, u32)>);

impl Lattice for Open {
    fn join(&mut self, other: &Self) -> bool {
        let before = self.0.len();
        for item in &other.0 {
            if let Err(i) = self.0.binary_search(item) {
                self.0.insert(i, *item);
            }
        }
        self.0.len() != before
    }
}

impl Open {
    fn open(&mut self, span: Span, group: u32) {
        if let Err(i) = self.0.binary_search(&(span, group)) {
            self.0.insert(i, (span, group));
        }
    }

    fn close(&mut self, groups: &[u32]) {
        self.0.retain(|(_, g)| !groups.contains(g));
    }
}

struct Tracking<'r>(&'r Resources);

impl Tracking<'_> {
    fn step(&self, block: BlockId, inst: Option<usize>, state: &mut Open) {
        for (i, site) in self.0.sites.iter().enumerate() {
            if site.block == block && site.inst == inst && self.0.group[i] != u32::MAX {
                state.open(site.span, self.0.group[i]);
            }
        }
        for (at, which, groups, _) in &self.0.closes {
            if *at == block && *which == inst {
                state.close(groups);
            }
        }
    }
}

impl Analysis for Tracking<'_> {
    type State = Open;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> Open {
        Open::default()
    }

    fn boundary(&self, _: &Body) -> Open {
        Open::default()
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut Open) {
        for (i, inst) in body.insts_of(block).iter().enumerate() {
            if matches!(inst, Inst::Call(_)) {
                self.step(block, Some(i), state);
            }
        }
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &Open) -> Option<Open> {
        let mut out = state.clone();
        match &body.block(from).term {
            Terminator::Call { .. } => {
                if edge == 0 {
                    self.step(from, None, &mut out);
                } else if !self.0.io.contains(&from) {
                    // Only a call on a resource itself, as a read that fails, is taken to
                    // throw: the exceptions of other calls are left out, as unlikely.
                    return None;
                } else {
                    // A call that throws opens nothing, but a close that throws still closes.
                    for (at, which, groups, _) in &self.0.closes {
                        if *at == from && which.is_none() {
                            out.close(groups);
                        }
                    }
                }
            }
            Terminator::Branch { cond, .. } => {
                if let Some(Inst::Op { op, args, .. }) = body.def_inst(*cond)
                    && matches!(op, OpKind::Eq | OpKind::Ne)
                    && let [a, b] = body.list(*args)
                {
                    // On the side where the value equals something that is not the same
                    // resource, as `null` or `System.in`, what it may hold was not opened.
                    let equal_side = usize::from(*op != OpKind::Eq);
                    if edge == equal_side {
                        let holds = |v: &ValueId| self.0.holds.get(v).cloned().unwrap_or_default();
                        let (left, right) = (holds(a), holds(b));
                        let gone: Vec<u32> = left
                            .iter()
                            .chain(&right)
                            .copied()
                            .filter(|g| !(left.contains(g) && right.contains(g)))
                            .collect();
                        out.close(&gone);
                    }
                }
            }
            _ => {}
        }
        Some(out)
    }
}

impl Rule for ResourceOpenOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        let mut leaks: BTreeMap<Span, Vec<Span>> = BTreeMap::new();
        for (body, _) in flow.bodies() {
            let Some(resources) = resources(body, tree, &scopes) else { continue };
            // Groups closed somewhere other than under a test of something else, such as a
            // flag that says whether the method owns the resource.
            let closed: Vec<u32> = resources
                .closes
                .iter()
                .filter(|c| !guarded_by_other(tree, c.3))
                .flat_map(|c| c.2.iter().copied())
                .collect();
            let results = solve(&Tracking(&resources), body, Limits::default());
            if !results.complete {
                continue;
            }
            for id in body.block_ids() {
                let block = body.block(id);
                if !matches!(block.term, Terminator::Return(_)) {
                    continue;
                }
                for &(opened, group) in &results.end[id.index()].0 {
                    if closed.contains(&group) && !resources.escaped.contains(&group) {
                        leaks.entry(opened).or_default().push(block.term_span);
                    }
                }
            }
        }
        // A resource opened inside a wrapper is reported with the wrapper.
        let spans: Vec<Span> = leaks.keys().copied().collect();
        leaks.retain(|s, _| !spans.iter().any(|o| o != s && o.start <= s.start && s.end <= o.end));
        let mut found = Vec::new();
        for (opened, returns) in leaks {
            let Some(node) = node_at(tree, opened) else { continue };
            let exit = returns.iter().filter_map(|s| node_at(tree, *s)).find(|n| n.kind() == RETURN_STMT);
            found.push((node, exit));
        }
        for (node, exit) in found {
            let mut report = cx
                .report(node, "this resource is closed on some paths but still open on a path that returns")
                .note("open it in a `try`-with-resources statement, which closes it on every path");
            if let Some(exit) = exit {
                report = report.label(exit, "returns with it open");
            }
            report.emit();
        }
    }
}

/// Whether a call of `close` sits in a branch of an `if` whose condition does not name the
/// variable it closes, as `if (owned) { in.close(); }`: whether it runs then depends on
/// facts the analysis does not follow.
fn guarded_by_other(tree: &SyntaxTree, span: Span) -> bool {
    use tx0_java::kind::{IF_STMT, NAME_REF};
    let Some(node) = node_at(tree, span) else { return false };
    let Some(receiver) = crate::syntax::Call::of(node).and_then(|c| c.receiver) else { return false };
    let Some(name) = receiver.first_token() else { return false };
    let mut child = node;
    for ancestor in node.ancestors() {
        if crate::syntax::is_body(ancestor) || ancestor.kind() == tx0_java::kind::METHOD_DECL {
            break;
        }
        if ancestor.kind() == IF_STMT
            && let Some(condition) = ancestor.first_child()
            && condition != child
        {
            let names = condition
                .descendants()
                .chain(std::iter::once(condition))
                .any(|n| n.kind() == NAME_REF && n.text() == name.text());
            if !names {
                return true;
            }
        }
        child = ancestor;
    }
    false
}
