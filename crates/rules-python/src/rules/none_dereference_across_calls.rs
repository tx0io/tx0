use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, Call, Callee, Inst, Pooled};
use tx0_nullflow::{
    CallInfo, Finding, Kind, Lang, ModelTable, Nullness, Source, Target, qualified, solve_file,
};
use tx0_python::kind::{
    ARG_LIST, BLOCK, CLASS_DEF, EXCEPT_CLAUSE, FUNCTION_DEF, LAMBDA_EXPR, NAME, TRY_STMT, YIELD_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxTree;

use super::info;
use crate::lower::{LoweredBody, Mode, lower_file_as};
use crate::scope::Scopes;

/// `m = re.match(p, s); m.group(1)`, `find(items, key).name` where `find` ends in
/// `return None`: a function returns `None` on some path, and its caller uses the result
/// without a test, which raises `AttributeError` or `TypeError` on that path.
///
/// Calls go to functions and methods of the same file (methods through `self`, with
/// overrides in subclasses of the file) and to functions of the standard library whose
/// documentation says they may return `None`, in the table `models/null.txt`. A function
/// counts as returning `None` only where it writes `None` or returns the result of such a
/// call; the `None` of falling off the end is not evidence, and a result that is `None`
/// only when an argument is (`if x is None: return None`) is not either. Also reported:
/// passing `None`, or such a result, to a parameter that the callee uses on every path
/// before any test of it. Tests such as `if m:`, `if m is None: return`, `m and m.group()`
/// and `assert m` are understood.
pub(crate) struct NoneDereferenceAcrossCalls(RuleInfo);

impl NoneDereferenceAcrossCalls {
    pub(crate) fn new() -> Self {
        Self(info(
            "none-dereference-across-calls",
            Tier::All,
            Level::Warning,
            &["bug", "deep"],
            "the result of a call that can return `None` is used without a check",
        ))
    }
}

impl Default for NoneDereferenceAcrossCalls {
    fn default() -> Self {
        Self::new()
    }
}

/// The models of the standard library.
fn models() -> &'static ModelTable {
    static MODELS: OnceLock<ModelTable> = OnceLock::new();
    MODELS.get_or_init(|| {
        ModelTable::parse(&[include_str!("../../models/null.txt")])
            .unwrap_or_else(|e| panic!("Python null model: {e}"))
    })
}

pub(crate) const LANG: Lang = Lang {
    truthiness: true,
    receiver_deref: true,
    index_deref: true,
    assertions: &[],
    awaits: &[],
    null_safe: &[],
    dunder_safe: true,
};

/// The types of results that methods are looked up on, for calls of library functions.
const RESULT_TYPES: &[(&str, &str)] =
    &[("re.compile", "re.Pattern"), ("builtins.dict", "dict"), ("xml.etree.ElementTree.parse", "")];

impl Rule for NoneDereferenceAcrossCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree: &SyntaxTree = cx.tree();
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        let (bodies, names) = lower_file_as(tree, &scopes, Mode::Values);
        if bodies.is_empty() {
            return;
        }
        let file = FileIndex::new(tree, &bodies, &names);
        let refs: Vec<&Body> = bodies.iter().map(|b| &b.body).collect();
        let resolve = |i: usize, call: &Call<Pooled>| file.targets(&bodies[i], call);
        let name = |i: usize| bodies[i].path.clone();
        let results = solve_file(&refs, &LANG, &resolve, &name);
        let guarded = guarded_spans(tree);
        for analysis in &results {
            for finding in &analysis.findings {
                if guarded.iter().any(|&(s, e)| s <= finding.span.start && finding.span.end <= e) {
                    continue;
                }
                if retested(tree, finding) {
                    continue;
                }
                let (message, note) = message(finding);
                let symbol = cx.symbol(tree.token_at_offset(finding.span.start).parent());
                cx.report_span(Span::new(finding.span.start, finding.span.end), symbol, message)
                    .note(note)
                    .emit();
            }
        }
    }
}

/// The bodies of `try` statements whose handlers catch what using `None` raises:
/// `AttributeError`, `TypeError`, `Exception`, `BaseException` or everything.
fn guarded_spans(tree: &SyntaxTree) -> Vec<(u32, u32)> {
    let broad = ["AttributeError", "TypeError", "Exception", "BaseException"];
    let mut out = Vec::new();
    for t in tree.root().descendants().filter(|n| n.kind() == TRY_STMT) {
        let catches = t.children().filter(|c| c.kind() == EXCEPT_CLAUSE).any(|c| match c.first_child() {
            Some(e) if e.kind() != BLOCK => {
                let text = String::from_utf8_lossy(e.text());
                broad.iter().any(|b| text.contains(b))
            }
            _ => true,
        });
        if catches && let Some(body) = t.child(BLOCK) {
            let r = body.text_range();
            out.push((r.start, r.end));
        }
    }
    out
}

/// The message and note of a finding.
pub(crate) fn message(finding: &Finding) -> (String, String) {
    match &finding.kind {
        Kind::ResultDeref { callee, source } => {
            let why = match source {
                Source::Model => format!("`{callee}` returns `None` when it finds nothing"),
                Source::Project => format!("`{callee}` returns `None` on some path"),
            };
            (
                format!("`{callee}(...)` can return `None`, and its result is used here without a check"),
                format!("{why}; test the result before using it"),
            )
        }
        Kind::NullArgument { callee, param, from_call, .. } => {
            let what = match from_call {
                Some(c) => format!("the result of `{c}(...)`, which can be `None`,"),
                None => "`None`".to_owned(),
            };
            (
                format!(
                    "{what} is passed to `{callee}`, which uses its argument {} without a check",
                    param + 1
                ),
                format!("`{callee}` uses that parameter on every path before testing it"),
            )
        }
    }
}

/// What the file says about where calls go.
struct FileIndex {
    /// Bodies by path.
    by_path: HashMap<String, usize>,
    /// Base classes of each class of the file, by path, as far as they are classes of the
    /// file.
    bases: HashMap<String, Vec<String>>,
    classes: Vec<String>,
    /// The classes that name each class among their bases: `bases` the other way round.
    derived: HashMap<String, Vec<String>>,
    /// [`FileIndex::descendants`] of the classes asked about so far.
    descendants: RefCell<HashMap<String, Rc<HashSet<String>>>>,
    /// Bodies that are generator functions: a call gives a generator, never `None`.
    generators: Vec<bool>,
}

/// How many steps along the bases a class may be from a class it derives from.
const BASE_STEPS: u32 = 8;

impl FileIndex {
    fn new(tree: &SyntaxTree, bodies: &[LoweredBody], names: &crate::lower::Names) -> Self {
        let by_path = bodies.iter().enumerate().map(|(i, b)| (b.path.clone(), i)).collect();
        let mut classes = Vec::new();
        let mut simple: HashMap<String, Vec<String>> = HashMap::new();
        for node in tree.root().descendants().filter(|n| n.kind() == CLASS_DEF) {
            let Some(path) = names.path(node.id()) else { continue };
            classes.push(path.to_owned());
            let last = path.rsplit('.').next().unwrap_or(path).to_owned();
            simple.entry(last).or_default().push(path.to_owned());
        }
        let mut bases = HashMap::new();
        for node in tree.root().descendants().filter(|n| n.kind() == CLASS_DEF) {
            let Some(path) = names.path(node.id()) else { continue };
            let mut list = Vec::new();
            if let Some(args) = node.child(ARG_LIST) {
                for arg in args.children().filter(|a| a.kind() == NAME) {
                    let text = String::from_utf8_lossy(arg.text()).into_owned();
                    if let Some(paths) = simple.get(&text) {
                        list.extend(paths.iter().cloned());
                    } else {
                        list.push(format!("?{text}"));
                    }
                }
            }
            bases.insert(path.to_owned(), list);
        }
        let mut derived: HashMap<String, Vec<String>> = HashMap::new();
        for (class, list) in &bases {
            for base in list {
                derived.entry(base.clone()).or_default().push(class.clone());
            }
        }
        let generators = bodies.iter().map(|b| is_generator(tree.node(b.node))).collect();
        Self { by_path, bases, classes, derived, descendants: RefCell::default(), generators }
    }

    /// Where a call to body `i` goes: the body, or for a generator function a value
    /// that is not `None`.
    fn body(&self, i: usize, path: &str) -> Target {
        if self.generators[i] { Target::Known(nonnull(path)) } else { Target::Body(i) }
    }

    /// The method `name` as class `class` has it: its own, or from the first base of the
    /// file that has it. `None` if a base outside the file comes first.
    fn lookup(&self, class: &str, name: &str, depth: u32) -> Option<usize> {
        if depth > 8 {
            return None;
        }
        if let Some(&i) = self.by_path.get(&format!("{class}.{name}")) {
            return Some(i);
        }
        for base in self.bases.get(class)? {
            if base.starts_with('?') {
                return None;
            }
            if let Some(i) = self.lookup(base, name, depth + 1) {
                return Some(i);
            }
        }
        None
    }

    /// The classes that are `class` or derive from it within the file, at most
    /// [`BASE_STEPS`] steps along the bases away. Found once per class, breadth first, so
    /// that each class is visited once however many paths lead to it: nested classes of the
    /// same name, which all count as bases where that name is written, made the paths
    /// exponential in number.
    fn descendants(&self, class: &str) -> Rc<HashSet<String>> {
        if let Some(found) = self.descendants.borrow().get(class) {
            return Rc::clone(found);
        }
        let mut seen: HashSet<String> = HashSet::from([class.to_owned()]);
        let mut frontier = vec![class.to_owned()];
        for _ in 0..BASE_STEPS {
            let mut next = Vec::new();
            for c in &frontier {
                let Some(subs) = self.derived.get(c) else { continue };
                tx0_budget::step(u32::try_from(subs.len()).unwrap_or(u32::MAX));
                for sub in subs {
                    if seen.insert(sub.clone()) {
                        next.push(sub.clone());
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
        let found = Rc::new(seen);
        self.descendants.borrow_mut().insert(class.to_owned(), Rc::clone(&found));
        found
    }

    fn targets(&self, from: &LoweredBody, call: &Call<Pooled>) -> Vec<Target> {
        let body = &from.body;
        match call.callee {
            Callee::Static(sym) => {
                let text = body.symbol(sym);
                if let Some(path) = text.strip_prefix(':') {
                    if let Some(&i) = self.by_path.get(path) {
                        return vec![self.body(i, path)];
                    }
                    if self.classes.iter().any(|c| c == path) {
                        return vec![Target::Known(nonnull(path))];
                    }
                    return Vec::new();
                }
                model(text, body.list(call.args).len())
            }
            Callee::Virtual { receiver, selector } => {
                let sel = body.symbol(selector);
                let arity = body.list(call.args).len();
                // `self.m()`: the method of the class, and overrides in its subclasses.
                if let (Some(class), true) = (&from.class, is_receiver(body, receiver)) {
                    let Some(own) = self.lookup(class, sel, 0) else { return Vec::new() };
                    let mut out = vec![self.body(own, sel)];
                    // Overrides in subclasses, unless the subclass also overrides the
                    // calling method, whose receiver then is never of that subclass.
                    let caller = from.path.rsplit('.').next().unwrap_or("");
                    let descendants = self.descendants(class);
                    for c in &self.classes {
                        if c != class
                            && descendants.contains(c)
                            && !self.by_path.contains_key(&format!("{c}.{caller}"))
                            && let Some(&i) = self.by_path.get(&format!("{c}.{sel}"))
                        {
                            out.push(self.body(i, sel));
                        }
                    }
                    return out;
                }
                if let Some(q) = qualified(body, receiver) {
                    let selector = format!("{q}.{sel}");
                    if matches!(selector.as_str(), "re.match" | "re.search")
                        && let Some(&first) = body.list(call.args).first()
                        && let Some(tx0_ir::Constant::Str(p)) = body.constant(first)
                        && tx0_nullflow::always_matches(p)
                    {
                        return Vec::new();
                    }
                    return model(&selector, arity);
                }
                if let Some(ty) = result_type(body, receiver) {
                    return model(&format!("{ty}.{sel}"), arity);
                }
                Vec::new()
            }
            Callee::Value(_) | Callee::Unknown(_) => Vec::new(),
        }
    }
}

/// Whether a `def` yields: a `yield` in it that is not in a nested function or lambda.
fn is_generator(def: tx0_syntax::SyntaxNode<'_>) -> bool {
    def.descendants().filter(|n| n.kind() == YIELD_EXPR).any(|y| {
        y.ancestors()
            .find(|a| a.kind() == FUNCTION_DEF || a.kind() == LAMBDA_EXPR)
            .map(tx0_syntax::SyntaxNode::id)
            == Some(def.id())
    })
}

fn nonnull(name: &str) -> CallInfo {
    CallInfo { ret: Nullness::NonNull, name: name.to_owned(), ..CallInfo::default() }
}

fn model(selector: &str, arity: usize) -> Vec<Target> {
    models().call(selector, arity, false).map(Target::Known).into_iter().collect()
}

/// Whether a value is the receiver parameter of its method.
fn is_receiver(body: &Body, value: tx0_ir::ValueId) -> bool {
    body.params.first().is_some_and(|p| p.kind == tx0_ir::ParamKind::Receiver)
        && body.params_of(tx0_ir::BlockId::ENTRY).first() == Some(&value)
}

/// The library type of a value that is the result of a call with a known result type.
fn result_type(body: &Body, value: tx0_ir::ValueId) -> Option<&'static str> {
    // Results of calls are defined by the call instruction, or at the start of the normal
    // successor of a call terminator.
    let site = match body.value(value).def {
        tx0_ir::Def::Inst { .. } => match body.def_inst(value)? {
            Inst::Call(call) => call,
            _ => return None,
        },
        tx0_ir::Def::CallResult { block, .. } => match &body.block(block).term {
            tx0_ir::Terminator::Call { call, .. } => call,
            _ => return None,
        },
        tx0_ir::Def::Param { .. } => return None,
    };
    let Callee::Static(sym) = site.callee else { return None };
    let name = body.symbol(sym);
    RESULT_TYPES.iter().find(|(f, t)| *f == name && !t.is_empty()).map(|(_, t)| *t)
}

/// Whether a finding is about a call that repeats the test of the `if` or `elif` it is in,
/// with the same arguments, none of which the branch assigns before it:
/// `if re.match(p, key): n = re.match(p, key).group(1)`.
fn retested(tree: &SyntaxTree, finding: &Finding) -> bool {
    use tx0_python::kind::{
        ASSIGN_STMT, AUG_ASSIGN_STMT, BLOCK, CALL_EXPR, ELIF_CLAUSE, IF_STMT, NAME, NAMED_EXPR, PAREN_EXPR,
    };
    let Kind::ResultDeref { source: Source::Model, .. } = &finding.kind else { return false };
    let Some(span) = finding.call_span else { return false };
    let Some(call) = tree
        .token_at_offset(span.start)
        .parent()
        .ancestors()
        .filter(|n| n.kind() == CALL_EXPR && n.text_range().start == span.start)
        .find(|n| n.text_range().end == span.end)
    else {
        return false;
    };
    let names: Vec<&[u8]> =
        call.descendants().filter(|n| n.kind() == NAME).map(tx0_syntax::SyntaxNode::text).collect();
    for block in call.ancestors().filter(|n| n.kind() == BLOCK) {
        let Some(owner) = block.parent().filter(|p| p.kind() == IF_STMT || p.kind() == ELIF_CLAUSE) else {
            continue;
        };
        if owner.child(BLOCK).map(tx0_syntax::SyntaxNode::id) != Some(block.id()) {
            continue;
        }
        let Some(mut test) = owner.first_child() else { continue };
        while test.kind() == PAREN_EXPR {
            let Some(inner) = test.first_child() else { break };
            test = inner;
        }
        if test.kind() != CALL_EXPR || test.text() != call.text() {
            continue;
        }
        let assigned = block.descendants().any(|d| {
            (d.kind() == ASSIGN_STMT || d.kind() == AUG_ASSIGN_STMT || d.kind() == NAMED_EXPR)
                && d.text_range().start < call.text_range().start
                && d.descendants().any(|n| n.kind() == NAME && names.contains(&n.text()))
        });
        return !assigned;
    }
    false
}
