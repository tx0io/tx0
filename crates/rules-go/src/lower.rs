//! Lowering Go function bodies to the shared IR.
//!
//! [`Lowered::new`] turns every function, method and function literal of a file into a
//! [`Body`]. Local variables become SSA values. A variable whose address is taken, or that
//! a closure captures and that is assigned anywhere besides its declaration, lives in a
//! cell instead, which the function and its closures read and write through
//! [`Place::Cell`]. Fields, elements, pointers and package variables are places. Each
//! function literal is its own body, named after its function as `f.func1`, `f.func2`,
//! with its captures passed by value or by cell. [`Lowering`] lowers one function at a
//! time, with the literals inside it, for rules that first look at the syntax of each
//! function for something to check.
//!
//! Control flow follows the statements: `if`, the three forms of `for` and `range`,
//! expression and type switches with `fallthrough`, `select`, labels, `break`,
//! `continue` and `goto`, and the short-circuit operators. Calls end blocks. A function
//! with `defer` statements has a handler block: every call may continue there when it
//! panics, the handler runs the deferred calls and either throws again or, if a deferred
//! call may recover, returns. Its returns run the deferred calls first. `panic` throws,
//! or jumps to the handler. Deferred calls are not modelled one by one: running them is a
//! call to an unknown function.
//!
//! Types are not known. A struct value is treated like a reference to its storage, so
//! copies of struct values alias. Calls through a selector are virtual calls, since a
//! method and a field holding a function cannot be told apart, except for functions of
//! imported packages, which are static. A conversion to a type declared in another file
//! looks like a call. The zero value of `var x T` is known when `T` is written as a
//! pointer, map, slice, channel, function or interface type, or is a predeclared type.
//!
//! Whatever is not understood is lowered to an opaque operation that reads the values
//! inside it, and marks the body [`BodyFlags::OPAQUE`]. Initializers of package variables
//! are not lowered.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use tx0_go::kind::*;
use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, Inst, OpKind, ParamKind,
    Place, Span, Terminator, ValueId, Var,
};
use tx0_rule::Context;
use tx0_syntax::{Element, NodeId, SyntaxKind, SyntaxNode, SyntaxTree, TokenId};

use crate::scope::{DeclKind, Scopes, Target};
use crate::syntax::{string_value, unparen};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
/// It bounds the stack the lowering needs.
const MAX_DEPTH: u32 = 160;

/// The bodies of one file.
#[derive(Debug, Default)]
pub struct Lowered {
    /// In the order of their syntax nodes: functions before the literals inside them.
    pub bodies: Vec<LoweredBody>,
}

/// A body with the `FUNC_DECL` or `FUNC_LIT` it comes from.
#[derive(Debug)]
pub struct LoweredBody {
    pub node: NodeId,
    pub body: Body,
}

impl Lowered {
    /// Lowers every function body of a file.
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        lower_file(tree, &Scopes::new(tree))
    }

    /// Lowers every function body of a file whose names are already resolved.
    #[must_use]
    pub fn with_scopes(tree: &SyntaxTree, scopes: &Scopes<'_>) -> Self {
        lower_file(tree, scopes)
    }

    /// The body lowered from a `FUNC_DECL` or `FUNC_LIT`.
    #[must_use]
    pub fn body(&self, node: NodeId) -> Option<&Body> {
        let i = self.bodies.binary_search_by_key(&node, |b| b.node).ok()?;
        Some(&self.bodies[i].body)
    }
}

/// The functions of a file with a body, in source order: what [`Lowering::function`]
/// lowers.
pub fn functions(tree: &SyntaxTree) -> impl Iterator<Item = SyntaxNode<'_>> {
    tree.root().children().filter(|n| n.kind() == FUNC_DECL && n.child(BLOCK).is_some())
}

/// The bodies of a file, lowered one function at a time when a rule first asks for them,
/// and kept for the other rules. Rules ask only for functions that have something they
/// look for, so most functions of most files are never lowered.
#[derive(Debug, Default)]
pub struct Lowering {
    /// The functions lowered so far, by node, with the bodies of each.
    done: RefCell<Vec<(NodeId, Rc<[LoweredBody]>)>>,
}

impl Lowering {
    /// The lowering of the file a rule is checking, shared by all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'_>) -> Rc<Self> {
        cx.shared(|_| Self::default())
    }

    /// The bodies of a function of [`functions`]: its own, then those of the literals
    /// inside it, in the order of their nodes.
    pub fn function(&self, scopes: &Scopes<'_>, func: SyntaxNode<'_>) -> Rc<[LoweredBody]> {
        if let Some((_, bodies)) = self.done.borrow().iter().find(|(node, _)| *node == func.id()) {
            return Rc::clone(bodies);
        }
        let bodies: Rc<[LoweredBody]> = lower_function(&mut shared(func.tree(), scopes), func).into();
        self.done.borrow_mut().push((func.id(), Rc::clone(&bodies)));
        bodies
    }
}

fn shared<'a, 'r>(tree: &'a SyntaxTree, scopes: &'r Scopes<'a>) -> Shared<'a, 'r> {
    let package = tree
        .root()
        .child(PACKAGE_CLAUSE)
        .and_then(|p| p.child_token(IDENT))
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
        .unwrap_or_default();
    Shared { scopes, package, cells: HashSet::new(), errors: Vec::new(), defers: Vec::new(), out: Vec::new() }
}

fn lower_file(tree: &SyntaxTree, scopes: &Scopes<'_>) -> Lowered {
    let mut shared = shared(tree, scopes);
    let mut bodies = Vec::new();
    for item in functions(tree) {
        bodies.extend(lower_function(&mut shared, item));
    }
    Lowered { bodies }
}

/// Lowers a function of [`functions`] and the literals inside it, in the order of their
/// nodes.
fn lower_function<'a>(shared: &mut Shared<'a, '_>, item: SyntaxNode<'a>) -> Vec<LoweredBody> {
    shared.cells = cells(shared.scopes, item);
    (shared.errors, shared.defers) = scan(item);
    let mut path = function_path(item);
    if path == "init" {
        // Functions named `init` may repeat; all but the first are numbered.
        let earlier = functions(item.tree())
            .take_while(|f| f.id() != item.id())
            .filter(|f| {
                f.child(RECEIVER).is_none() && f.child_token(IDENT).is_some_and(|t| t.text() == b"init")
            })
            .count();
        if earlier > 0 {
            path = format!("init.{earlier}");
        }
    }
    let kind = if item.child(RECEIVER).is_some() { BodyKind::Method } else { BodyKind::Function };
    let (body, _) = Fn::lower(shared, item, path, kind);
    let mut out = std::mem::take(&mut shared.out);
    out.push(LoweredBody { node: item.id(), body });
    out.sort_by_key(|b| b.node);
    out
}

/// `Type.Method` for methods and the name for functions.
fn function_path(func: SyntaxNode<'_>) -> String {
    let name =
        func.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned()).unwrap_or_default();
    let receiver = func
        .child(RECEIVER)
        .and_then(|r| r.descendants().find(|n| n.kind() == TYPE_NAME))
        .and_then(|t| t.child_token(IDENT));
    match receiver {
        Some(ty) => format!("{}.{name}", String::from_utf8_lossy(ty.text())),
        None => name,
    }
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// The text of a node on one line, for symbols such as type names.
fn text(node: SyntaxNode<'_>) -> String {
    let mut out = String::new();
    for token in node.tokens() {
        let bytes = token.text();
        if !out.is_empty() && token.leading_trivia().next().is_some() && !bytes.is_empty() {
            out.push(' ');
        }
        out.push_str(&String::from_utf8_lossy(bytes));
    }
    out
}

fn is_local(kind: DeclKind) -> bool {
    matches!(kind, DeclKind::Var | DeclKind::Param | DeclKind::Result | DeclKind::Receiver)
}

/// The local variable that an expression names, by its declaring token, if the lowering
/// reads it as a local: a `NAME`, possibly in parentheses.
pub(crate) fn local(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<TokenId> {
    let expr = unparen(expr);
    if expr.kind() != NAME {
        return None;
    }
    match scopes.resolve(expr) {
        Target::Decl(d) if is_local(d.kind) && !d.package_level => Some(d.name.id()),
        _ => None,
    }
}

/// The variables of a function and its literals that need cells: those whose address
/// is taken, and those captured by a literal and assigned besides their declaration, or
/// named results that a literal captures, which every `return` assigns.
fn cells(scopes: &Scopes<'_>, func: SyntaxNode<'_>) -> HashSet<TokenId> {
    let owners = Owners::new(func);
    let owner = |token: TokenId| owners.of(token);
    let (mut captured, mut written, mut cells) = (HashSet::new(), HashSet::new(), HashSet::new());
    for name in func.descendants().filter(|n| n.kind() == NAME) {
        let Target::Decl(decl) = scopes.resolve(name) else { continue };
        if !is_local(decl.kind) || decl.package_level {
            continue;
        }
        let Some(token) = name.first_token() else { continue };
        let key = decl.name.id();
        if owner(token.id()) != owner(key) {
            captured.insert(key);
            if decl.kind == DeclKind::Result {
                cells.insert(key);
            }
        }
        let parent = name.parent().map(|p| (p, p.kind()));
        let mut up = name;
        while let Some(p) = up.parent().filter(|p| p.kind() == PAREN_EXPR) {
            up = p;
        }
        if up.parent().is_some_and(|p| p.kind() == UNARY_EXPR && p.child_token(AMP).is_some()) {
            cells.insert(key);
        }
        let assigned = match parent {
            Some((_, k)) if k == INC_DEC_STMT => true,
            Some((list, k)) if k == EXPR_LIST => list.parent().is_some_and(|stmt| {
                let kind = stmt.kind();
                let first = stmt.first_child() == Some(list);
                first
                    && (kind == ASSIGN_STMT
                        || (kind == RANGE_CLAUSE && stmt.child_token(EQ).is_some())
                        || (kind == SHORT_VAR_DECL && decl.node != stmt))
            }),
            _ => false,
        };
        if assigned {
            written.insert(key);
        }
    }
    cells.extend(captured.intersection(&written).copied());
    cells
}

/// The innermost function or literal that contains each token of a function, found in
/// one sweep over its tokens.
struct Owners {
    start: u32,
    /// For each token, the position of its innermost function in preorder, or `u32::MAX`.
    owner: Vec<u32>,
}

impl Owners {
    fn new(func: SyntaxNode<'_>) -> Self {
        let tokens = func.token_ids();
        let mut owner = vec![u32::MAX; tokens.len()];
        let functions: Vec<std::ops::Range<u32>> = func
            .descendants()
            .filter(|n| n.kind() == FUNC_DECL || n.kind() == FUNC_LIT)
            .map(SyntaxNode::token_ids)
            .collect();
        // Functions in preorder start in token order; a stack holds those that are open.
        let mut open: Vec<(u32, u32)> = Vec::new();
        let mut next = 0;
        for token in tokens.clone() {
            while open.last().is_some_and(|&(end, _)| end <= token) {
                open.pop();
            }
            while next < functions.len() && functions[next].start <= token {
                if functions[next].end > token {
                    open.push((functions[next].end, u32::try_from(next).unwrap_or(u32::MAX)));
                }
                next += 1;
            }
            if let Some(&(_, index)) = open.last() {
                owner[(token - tokens.start) as usize] = index;
            }
        }
        Self { start: tokens.start, owner }
    }

    fn of(&self, token: TokenId) -> Option<u32> {
        let index = token.0.checked_sub(self.start)? as usize;
        self.owner.get(index).copied().filter(|&o| o != u32::MAX)
    }
}

/// The `ERROR` nodes of a function, and its `defer` statements with the function or
/// literal each belongs to, sorted by that, from one walk over its nodes.
fn scan(func: SyntaxNode<'_>) -> (Vec<u32>, Vec<(u32, NodeId)>) {
    let nodes = func.tree().nodes();
    let (mut errors, mut defers) = (Vec::new(), Vec::new());
    // The functions around the current node: their ids and where their subtrees end.
    let mut open: Vec<(u32, u32)> = Vec::new();
    for node in func.descendants() {
        let id = node.id().0;
        while open.last().is_some_and(|&(_, end)| end <= id) {
            open.pop();
        }
        let kind = node.kind();
        if kind == SyntaxKind::ERROR {
            errors.push(id);
        } else if kind == DEFER_STMT {
            if let Some(&(owner, _)) = open.last() {
                defers.push((owner, node.id()));
            }
        } else if kind == FUNC_DECL || kind == FUNC_LIT {
            open.push((id, nodes[node.id().index()].subtree_end));
        }
    }
    defers.sort_by_key(|&(owner, _)| owner);
    (errors, defers)
}

/// What all bodies of a file share while they are lowered.
struct Shared<'a, 'r> {
    scopes: &'r Scopes<'a>,
    package: String,
    /// The variables that need cells, for the function being lowered and its literals.
    cells: HashSet<TokenId>,
    /// The `ERROR` nodes of that function, in preorder.
    errors: Vec<u32>,
    /// Its `defer` statements, by the function or literal they belong to.
    defers: Vec<(u32, NodeId)>,
    out: Vec<LoweredBody>,
}

#[derive(Clone, Copy, Debug)]
enum Slot {
    /// An SSA variable.
    Value(Var),
    /// An SSA variable holding the pointer to a cell.
    Cell(Var),
}

#[derive(Clone, Copy, Debug)]
enum ResultSlot {
    Named(TokenId),
    Hidden(Var),
}

/// A statement that `break` leaves, and `continue` continues if it is a loop.
#[derive(Clone, Copy, Debug)]
struct Breakable {
    label: Option<NodeId>,
    exit: BlockId,
    next: Option<BlockId>,
}

/// Where an assignment goes.
#[derive(Clone, Copy, Debug)]
enum Lhs {
    Discard,
    /// A local variable, declared by this statement or assigned.
    Local {
        token: TokenId,
        declare: bool,
    },
    Place(Place),
    Opaque,
}

/// The lowering of one body.
struct Fn<'a, 'r, 's> {
    shared: &'s mut Shared<'a, 'r>,
    b: Builder,
    cur: BlockId,
    node: SyntaxNode<'a>,
    path: String,
    slots: HashMap<TokenId, Slot>,
    captures: Vec<TokenId>,
    breakables: Vec<Breakable>,
    /// The block of each label, in the order the labels were met.
    labels: Vec<(NodeId, BlockId)>,
    handler: Option<(BlockId, ValueId)>,
    ret: Option<BlockId>,
    results: Vec<ResultSlot>,
    closures: u32,
    fallthrough: Option<BlockId>,
    depth: u32,
    /// A buffer for symbol texts.
    scratch: String,
}

impl<'a, 'r, 's> Fn<'a, 'r, 's> {
    /// Lowers a `FUNC_DECL` or `FUNC_LIT`. Returns the body and its captures, in the
    /// order of [`Body::captures`], each with whether it is a cell.
    fn lower(
        shared: &'s mut Shared<'a, 'r>,
        node: SyntaxNode<'a>,
        path: String,
        kind: BodyKind,
    ) -> (Body, Vec<(TokenId, bool)>) {
        let key = FuncKey { package: shared.package.as_str().into(), path: path.as_str().into() };
        let mut f = Fn {
            shared,
            b: Builder::new(key.clone(), kind, span(node)),
            cur: BlockId::ENTRY,
            node,
            path,
            slots: HashMap::new(),
            captures: Vec::new(),
            breakables: Vec::new(),
            labels: Vec::new(),
            handler: None,
            ret: None,
            results: Vec::new(),
            closures: 0,
            fallthrough: None,
            depth: 0,
            scratch: String::new(),
        };
        f.cur = f.b.entry();
        let tokens = node.token_ids().len();
        f.b.reserve(tokens / 2, tokens / 16);
        let subtree = node.id().0..node.tree().nodes()[node.id().index()].subtree_end;
        let first_error = f.shared.errors.partition_point(|&e| e < subtree.start);
        if f.shared.errors.get(first_error).is_some_and(|e| subtree.contains(e)) {
            f.b.set_flag(BodyFlags::SYNTAX_ERRORS);
            f.b.set_flag(BodyFlags::OPAQUE);
        }
        f.signature();
        f.prepare_defers();
        if let Some(block) = node.child(BLOCK) {
            f.statements(block.children());
        }
        f.ret(None, span(node));
        f.finish_defers();
        for (_, label) in std::mem::take(&mut f.labels) {
            f.b.seal(label);
        }
        let captures: Vec<(TokenId, bool)> =
            f.captures.iter().map(|&t| (t, f.shared.cells.contains(&t))).collect();
        let body = if let Ok(body) = f.b.finish() {
            body
        } else {
            let mut b = Builder::new(key, kind, span(node));
            b.set_flag(BodyFlags::OPAQUE);
            b.terminate(b.entry(), Terminator::Unreachable, span(node));
            b.finish().unwrap_or_else(|_| unreachable!("a single terminated block"))
        };
        (body, captures)
    }

    // Blocks and variables.

    fn new_block(&mut self, node: SyntaxNode<'_>) -> BlockId {
        self.b.new_block(span(node))
    }

    /// Continues in a block that nothing jumps to, after a statement that leaves.
    fn dead(&mut self) {
        let block = self.b.new_block(Span::default());
        self.b.seal(block);
        self.cur = block;
    }

    fn terminate(&mut self, term: Terminator, at: Span) {
        self.b.terminate(self.cur, term, at);
    }

    fn jump(&mut self, target: BlockId, at: Span) {
        self.terminate(Terminator::Goto(Edge::to(target)), at);
    }

    fn opaque(&mut self, what: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.set_flag(BodyFlags::OPAQUE);
        let sym = self.b.intern(what);
        self.b.op(self.cur, OpKind::Opaque(sym), args, at)
    }

    fn constant(&mut self, value: Constant, at: Span) -> ValueId {
        self.b.constant(self.cur, value, at)
    }

    fn token_name(&self, token: TokenId) -> Cow<'a, str> {
        String::from_utf8_lossy(self.node.tree().token(token).text())
    }

    fn declare_local(&mut self, token: TokenId, value: ValueId, at: Span) {
        let var = match self.slots.get(&token) {
            Some(Slot::Value(var) | Slot::Cell(var)) => *var,
            None => self.b.new_var(&self.token_name(token)),
        };
        if self.shared.cells.contains(&token) {
            let cell = self.b.alloc(self.cur, None, at);
            self.b.store(self.cur, Place::Cell(cell), value, at);
            self.b.write_var(var, self.cur, cell);
            self.slots.insert(token, Slot::Cell(var));
        } else {
            self.b.write_var(var, self.cur, value);
            self.slots.insert(token, Slot::Value(var));
        }
    }

    /// The slot of a variable, adding a capture if it belongs to an enclosing function.
    fn slot(&mut self, token: TokenId) -> Slot {
        if let Some(slot) = self.slots.get(&token) {
            return *slot;
        }
        let name = self.token_name(token);
        let var = self.b.new_var(&name);
        let slot = if self.node.token_ids().contains(&token.0) {
            // Declared in this body but not yet: read before its declaration.
            Slot::Value(var)
        } else {
            let by_cell = self.shared.cells.contains(&token);
            let value = self.b.add_capture(&name, by_cell, Span::default());
            self.b.write_var(var, BlockId::ENTRY, value);
            self.captures.push(token);
            if by_cell { Slot::Cell(var) } else { Slot::Value(var) }
        };
        self.slots.insert(token, slot);
        slot
    }

    fn read_local(&mut self, token: TokenId, at: Span) -> ValueId {
        match self.slot(token) {
            Slot::Value(var) => self.b.read_var(var, self.cur),
            Slot::Cell(var) => {
                let cell = self.b.read_var(var, self.cur);
                self.b.load(self.cur, Place::Cell(cell), at)
            }
        }
    }

    fn assign_local(&mut self, token: TokenId, value: ValueId, at: Span) {
        match self.slot(token) {
            Slot::Value(var) => self.b.write_var(var, self.cur, value),
            Slot::Cell(var) => {
                let cell = self.b.read_var(var, self.cur);
                self.b.store(self.cur, Place::Cell(cell), value, at);
            }
        }
    }

    // Signatures, results and deferred calls.

    fn signature(&mut self) {
        let node = self.node;
        for part in node.children() {
            let kind = match part.kind() {
                k if k == RECEIVER => ParamKind::Receiver,
                k if k == PARAM_LIST => ParamKind::Positional,
                _ => continue,
            };
            for decl in part.children().filter(|n| n.kind() == PARAM_DECL) {
                let rest = decl.child_token(ELLIPSIS).is_some();
                let kind = if rest { ParamKind::Rest } else { kind };
                let names: Vec<_> = decl.child_tokens().filter(|t| t.kind() == IDENT).collect();
                if names.is_empty() {
                    self.b.add_param("_", kind, span(decl));
                }
                for name in names {
                    let text = String::from_utf8_lossy(name.text());
                    let value = self.b.add_param(&text, kind, span(decl));
                    if text != "_" {
                        self.declare_local(name.id(), value, span(decl));
                    }
                }
            }
        }
        let Some(result) = node.child(RESULT) else { return };
        let decls: Vec<SyntaxNode<'a>> = result.children().filter(|n| n.kind() == PARAM_DECL).collect();
        if decls.is_empty() {
            // A single unnamed result.
            let var = self.b.new_var("result");
            self.results.push(ResultSlot::Hidden(var));
        }
        for decl in decls {
            let names: Vec<_> = decl.child_tokens().filter(|t| t.kind() == IDENT).collect();
            if names.is_empty() {
                let var = self.b.new_var("result");
                self.results.push(ResultSlot::Hidden(var));
            }
            let ty = decl.children().next();
            for name in names {
                let zero = self.zero(ty, span(decl));
                if name.text() == b"_" {
                    let var = self.b.new_var("_");
                    self.b.write_var(var, self.cur, zero);
                    self.results.push(ResultSlot::Hidden(var));
                } else {
                    self.declare_local(name.id(), zero, span(decl));
                    self.results.push(ResultSlot::Named(name.id()));
                }
            }
        }
    }

    /// The `defer` statements of this body, not of literals inside it.
    fn defers(&self) -> impl Iterator<Item = SyntaxNode<'a>> + use<'a, '_> {
        let node = self.node;
        let defers = &self.shared.defers;
        let start = defers.partition_point(|&(owner, _)| owner < node.id().0);
        let end = defers.partition_point(|&(owner, _)| owner <= node.id().0);
        defers[start..end].iter().map(move |&(_, id)| node.tree().node(id))
    }

    fn prepare_defers(&mut self) {
        if self.defers().next().is_none() {
            return;
        }
        let node = self.node;
        self.handler = Some(self.b.new_handler_block(span(node)));
        self.ret = Some(self.new_block(node));
    }

    /// Whether a deferred call may recover from a panic: a literal that calls `recover`,
    /// or a function named by a plain identifier, which may. Method calls, functions of
    /// other packages and builtins are taken not to.
    fn may_recover(&self) -> bool {
        self.defers().any(|stmt| {
            let Some(callee) =
                stmt.child(CALL_EXPR).and_then(tx0_syntax::SyntaxNode::first_child).map(unparen)
            else {
                return false;
            };
            match callee.kind() {
                k if k == FUNC_LIT => callee.descendants().any(|n| {
                    n.kind() == CALL_EXPR
                        && n.first_child().is_some_and(|f| {
                            f.kind() == NAME
                                && matches!(self.shared.scopes.resolve(f), Target::Builtin("recover"))
                        })
                        && n.ancestors().find(|a| a.kind() == FUNC_LIT) == Some(callee)
                }),
                k if k == NAME => !matches!(self.shared.scopes.resolve(callee), Target::Builtin(_)),
                _ => false,
            }
        })
    }

    fn read_results(&mut self, at: Span) -> Vec<ValueId> {
        let results = self.results.clone();
        results
            .into_iter()
            .map(|slot| match slot {
                ResultSlot::Named(token) => self.read_local(token, at),
                ResultSlot::Hidden(var) => self.b.read_var(var, self.cur),
            })
            .collect()
    }

    /// Returns, with the given values or, for a bare return, the named results.
    fn ret(&mut self, values: Option<Vec<ValueId>>, at: Span) {
        if let Some(ret) = self.ret {
            if let Some(values) = values {
                for (slot, value) in self.results.clone().into_iter().zip(values) {
                    match slot {
                        ResultSlot::Named(token) => self.assign_local(token, value, at),
                        ResultSlot::Hidden(var) => self.b.write_var(var, self.cur, value),
                    }
                }
            }
            self.jump(ret, at);
        } else {
            let values = match values {
                Some(values) => values,
                None => self.read_results(at),
            };
            self.terminate(Terminator::Return(values), at);
        }
        self.dead();
    }

    fn finish_defers(&mut self) {
        let (Some((handler, thrown)), Some(ret)) = (self.handler.take(), self.ret) else { return };
        let at = span(self.node);
        let deferred = self.b.intern("deferred");
        self.b.seal(ret);
        self.cur = ret;
        let (after, _) = self.b.call(ret, Callee::Unknown(deferred), Vec::new(), 0, None, at);
        self.cur = after;
        let values = self.read_results(at);
        self.terminate(Terminator::Return(values), at);
        self.b.seal(handler);
        let (after, _) = self.b.call(handler, Callee::Unknown(deferred), Vec::new(), 0, None, at);
        self.cur = after;
        if self.may_recover() {
            let recovered = self.b.intrinsic(self.cur, "go.recovered", Vec::new(), at);
            let (yes, no) = (self.b.new_block(at), self.b.new_block(at));
            self.terminate(
                Terminator::Branch { cond: recovered, then: Edge::to(yes), else_: Edge::to(no) },
                at,
            );
            self.b.seal(yes);
            self.b.seal(no);
            self.cur = yes;
            let values = self.read_results(at);
            self.terminate(Terminator::Return(values), at);
            self.cur = no;
        }
        self.terminate(Terminator::Throw(thrown), at);
    }
}

// Statements.
impl<'a> Fn<'a, '_, '_> {
    fn statements(&mut self, stmts: impl Iterator<Item = SyntaxNode<'a>>) {
        for stmt in stmts {
            self.statement(stmt, None);
        }
    }

    fn statement(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        if self.b.exhausted() {
            // The body is too large; finishing it fails and it is lowered as opaque.
            return;
        }
        if self.depth >= MAX_DEPTH {
            self.reads(stmt);
            return;
        }
        self.depth += 1;
        self.statement_inner(stmt, label);
        self.depth -= 1;
    }

    fn statement_inner(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        let at = span(stmt);
        let kind = stmt.kind();
        match kind {
            k if k == BLOCK => self.statements(stmt.children()),
            k if k == EXPR_STMT => {
                if let Some(expr) = stmt.first_child().map(unparen) {
                    if expr.kind() == CALL_EXPR {
                        self.call(expr, 0);
                    } else {
                        self.expr(expr);
                    }
                }
            }
            k if k == SEND_STMT => {
                let args: Vec<ValueId> = stmt.children().map(|e| self.expr(e)).collect();
                self.effect("go.send", args, at);
            }
            k if k == INC_DEC_STMT => {
                let Some(target) = stmt.first_child() else { return };
                let op = if stmt.child_token(PLUS_PLUS).is_some() { OpKind::Add } else { OpKind::Sub };
                self.update(target, op, None, at);
            }
            k if k == ASSIGN_STMT => self.assign_stmt(stmt),
            k if k == SHORT_VAR_DECL => {
                let mut lists = stmt.children().filter(|n| n.kind() == EXPR_LIST);
                if let (Some(left), right) = (lists.next(), lists.next()) {
                    self.assign_lists(left, right, Some(stmt.id()), at);
                }
            }
            k if k == VAR_DECL => {
                for spec in stmt.children().filter(|n| n.kind() == VAR_SPEC) {
                    self.var_spec(spec);
                }
            }
            k if k == CONST_DECL || k == TYPE_DECL => {}
            k if k == GO_STMT => self.deferred(stmt, "go.go"),
            k if k == DEFER_STMT => self.deferred(stmt, "go.defer"),
            k if k == RETURN_STMT => self.return_stmt(stmt),
            k if k == BREAK_STMT || k == CONTINUE_STMT => self.branch(stmt, kind == BREAK_STMT),
            k if k == GOTO_STMT => match self.shared.scopes.label(stmt) {
                Some(target) => {
                    let block = self.label_block(target.id());
                    self.jump(block, at);
                    self.dead();
                }
                None => {
                    self.opaque("goto", Vec::new(), at);
                }
            },
            k if k == FALLTHROUGH_STMT => {
                if let Some(next) = self.fallthrough {
                    self.jump(next, at);
                    self.dead();
                }
            }
            k if k == LABELED_STMT => {
                let block = self.label_block(stmt.id());
                self.jump(block, at);
                self.cur = block;
                if let Some(inner) = stmt.first_child() {
                    self.statement(inner, Some(stmt.id()));
                }
            }
            k if k == IF_STMT => self.if_stmt(stmt),
            k if k == SWITCH_STMT => self.switch(stmt, label),
            k if k == TYPE_SWITCH_STMT => self.type_switch(stmt, label),
            k if k == SELECT_STMT => self.select(stmt, label),
            k if k == FOR_STMT => self.for_stmt(stmt, label),
            _ => {
                self.reads(stmt);
            }
        }
    }

    /// `break` or `continue`, with or without a label.
    fn branch(&mut self, stmt: SyntaxNode<'a>, is_break: bool) {
        let at = span(stmt);
        let label = self.shared.scopes.label(stmt).map(SyntaxNode::id);
        if stmt.child_token(IDENT).is_some() && label.is_none() {
            self.opaque("branch", Vec::new(), at);
            return;
        }
        let target = self
            .breakables
            .iter()
            .rev()
            .filter(|b| label.is_none() || b.label == label)
            .find_map(|b| if is_break { Some(b.exit) } else { b.next });
        match target {
            Some(target) => {
                self.jump(target, at);
                self.dead();
            }
            None => {
                self.opaque("branch", Vec::new(), at);
            }
        }
    }

    fn label_block(&mut self, label: NodeId) -> BlockId {
        if let Some(&(_, block)) = self.labels.iter().find(|(l, _)| *l == label) {
            return block;
        }
        let block = self.b.new_block(span(self.node.tree().node(label)));
        self.labels.push((label, block));
        block
    }

    fn effect(&mut self, name: &str, args: Vec<ValueId>, at: Span) {
        let name = self.b.intern(name);
        self.b.effect(self.cur, Inst::Intrinsic { dst: None, name, args }, at);
    }

    fn assign_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut lists = stmt.children().filter(|n| n.kind() == EXPR_LIST);
        let (Some(left), right) = (lists.next(), lists.next()) else {
            self.reads(stmt);
            return;
        };
        let op = stmt.child_tokens().find(|t| t.kind() != COMMA).map(tx0_syntax::SyntaxToken::kind);
        let binary = match op {
            Some(k) if k == EQ => None,
            Some(k) if k == PLUS_EQ => Some(OpKind::Add),
            Some(k) if k == MINUS_EQ => Some(OpKind::Sub),
            Some(k) if k == STAR_EQ => Some(OpKind::Mul),
            Some(k) if k == SLASH_EQ => Some(OpKind::Div),
            Some(k) if k == PERCENT_EQ => Some(OpKind::Rem),
            Some(k) if k == AMP_EQ => Some(OpKind::And),
            Some(k) if k == PIPE_EQ => Some(OpKind::Or),
            Some(k) if k == CARET_EQ => Some(OpKind::Xor),
            Some(k) if k == SHL_EQ => Some(OpKind::Shl),
            Some(k) if k == SHR_EQ => Some(OpKind::Shr),
            Some(k) if k == AMP_CARET_EQ => Some(OpKind::AndNot),
            _ => {
                self.reads(stmt);
                return;
            }
        };
        match binary {
            None => self.assign_lists(left, right, None, at),
            Some(op) => {
                let (Some(target), Some(operand)) =
                    (left.first_child(), right.and_then(tx0_syntax::SyntaxNode::first_child))
                else {
                    self.reads(stmt);
                    return;
                };
                self.update(target, op, Some(operand), at);
            }
        }
    }

    /// `target op= operand`, or `target++` and `target--` without an operand.
    fn update(&mut self, target: SyntaxNode<'a>, op: OpKind, operand: Option<SyntaxNode<'a>>, at: Span) {
        let lhs = self.lhs(target, None);
        let operand = match operand {
            Some(node) => self.expr(node),
            None => self.constant(Constant::Int(1), at),
        };
        let current = match lhs {
            Lhs::Local { token, .. } => self.read_local(token, at),
            Lhs::Place(place) => self.b.load(self.cur, place, at),
            Lhs::Discard | Lhs::Opaque => self.opaque("assignment", Vec::new(), at),
        };
        let value = self.b.op(self.cur, op, vec![current, operand], at);
        self.assign(lhs, value, at);
    }

    fn assign_lists(
        &mut self,
        left: SyntaxNode<'a>,
        right: Option<SyntaxNode<'a>>,
        decl: Option<NodeId>,
        at: Span,
    ) {
        let targets: Vec<SyntaxNode<'a>> = left.children().collect();
        let lhs: Vec<Lhs> = targets.iter().map(|&t| self.lhs(t, decl)).collect();
        let sources: Vec<SyntaxNode<'a>> = right.map(|r| r.children().collect()).unwrap_or_default();
        let values = self.values_for(&sources, targets.len(), at);
        for (lhs, value) in lhs.into_iter().zip(values) {
            self.assign(lhs, value, at);
        }
    }

    /// The values of `sources` for `n` targets: one each, or several from one call or
    /// comma-ok expression.
    fn values_for(&mut self, sources: &[SyntaxNode<'a>], n: usize, at: Span) -> Vec<ValueId> {
        if sources.len() == n {
            return sources.iter().map(|&s| self.expr(s)).collect();
        }
        if let [source] = sources {
            return self.multi(*source, n);
        }
        let args: Vec<ValueId> = sources.iter().map(|&s| self.expr(s)).collect();
        (0..n).map(|_| self.opaque("assignment", args.clone(), at)).collect()
    }

    /// `n` values from one expression: the results of a call, or a value and whether it
    /// was there, as `v, ok := m[k]`.
    fn multi(&mut self, source: SyntaxNode<'a>, n: usize) -> Vec<ValueId> {
        let source = unparen(source);
        if source.kind() == CALL_EXPR {
            return self.call(source, n);
        }
        let value = self.expr(source);
        let mut values = vec![value];
        while values.len() < n {
            let ok = self.b.intrinsic(self.cur, "go.ok", vec![value], span(source));
            values.push(ok);
        }
        values
    }

    /// Where an assignment to `target` goes, with the operands of the place evaluated.
    /// `decl` is the statement that declares new variables, if any.
    fn lhs(&mut self, target: SyntaxNode<'a>, decl: Option<NodeId>) -> Lhs {
        let target = unparen(target);
        let kind = target.kind();
        if kind == NAME {
            if target.text() == b"_" {
                return Lhs::Discard;
            }
            return match self.shared.scopes.resolve(target) {
                Target::Decl(d) if is_local(d.kind) && !d.package_level => {
                    let declare = decl == Some(d.node.id())
                        && target.first_token().map(tx0_syntax::SyntaxToken::id) == Some(d.name.id());
                    Lhs::Local { token: d.name.id(), declare }
                }
                _ => Lhs::Place(Place::Global(self.global(target))),
            };
        }
        if kind == SELECTOR_EXPR {
            if let Some(sym) = self.imported(target) {
                return Lhs::Place(Place::Global(sym));
            }
            let (Some(operand), Some(field)) = (target.first_child(), target.child_token(IDENT)) else {
                self.reads(target);
                return Lhs::Opaque;
            };
            let base = self.expr(operand);
            let field = self.b.intern(&String::from_utf8_lossy(field.text()));
            return Lhs::Place(Place::Field { base, field });
        }
        if kind == INDEX_EXPR {
            let mut parts = target.children();
            let Some(operand) = parts.next() else { return Lhs::Opaque };
            let base = self.expr(operand);
            let key = parts.next().map(|k| self.expr(k));
            return Lhs::Place(Place::Index { base, key });
        }
        if kind == UNARY_EXPR && target.child_token(STAR).is_some() {
            let Some(operand) = target.first_child() else { return Lhs::Opaque };
            let pointer = self.expr(operand);
            return Lhs::Place(Place::Deref(pointer));
        }
        self.reads(target);
        Lhs::Opaque
    }

    fn assign(&mut self, lhs: Lhs, value: ValueId, at: Span) {
        match lhs {
            Lhs::Discard => {}
            Lhs::Local { token, declare: true } => self.declare_local(token, value, at),
            Lhs::Local { token, declare: false } => self.assign_local(token, value, at),
            Lhs::Place(place) => self.b.store(self.cur, place, value, at),
            Lhs::Opaque => self.b.set_flag(BodyFlags::OPAQUE),
        }
    }

    fn var_spec(&mut self, spec: SyntaxNode<'a>) {
        let at = span(spec);
        let names: Vec<_> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
        let ty = spec.children().find(|n| n.kind() != EXPR_LIST && n.kind() != SyntaxKind::ERROR);
        let sources: Vec<SyntaxNode<'a>> =
            spec.child(EXPR_LIST).map(|l| l.children().collect()).unwrap_or_default();
        let values = if sources.is_empty() {
            names.iter().map(|_| self.zero(ty, at)).collect()
        } else {
            self.values_for(&sources, names.len(), at)
        };
        for (name, value) in names.into_iter().zip(values) {
            if name.text() != b"_" {
                self.declare_local(name.id(), value, at);
            }
        }
    }

    /// The zero value of a type as written.
    fn zero(&mut self, ty: Option<SyntaxNode<'a>>, at: Span) -> ValueId {
        let Some(ty) = ty else { return self.constant(Constant::Zero, at) };
        let kind = ty.kind();
        let constant =
            if [POINTER_TYPE, MAP_TYPE, SLICE_TYPE, CHAN_TYPE, FUNC_TYPE, INTERFACE_TYPE].contains(&kind) {
                Constant::Null
            } else if kind == STRUCT_TYPE || kind == ARRAY_TYPE {
                let sym = self.b.intern(&text(ty));
                return self.b.alloc(self.cur, Some(sym), at);
            } else if kind == PAREN_TYPE {
                return self.zero(ty.first_child(), at);
            } else if kind == TYPE_NAME {
                match self.shared.scopes.resolve_type_name(ty) {
                    Target::Builtin(name) => match name {
                        "string" => Constant::Str(Box::default()),
                        "bool" => Constant::Bool(false),
                        "error" | "any" => Constant::Null,
                        "float32" | "float64" | "complex64" | "complex128" => Constant::Number("0".into()),
                        "int" | "int8" | "int16" | "int32" | "int64" | "uint" | "uint8" | "uint16"
                        | "uint32" | "uint64" | "uintptr" | "byte" | "rune" => Constant::Int(0),
                        _ => Constant::Zero,
                    },
                    // A type defined in this file as a struct or array.
                    Target::Decl(d) if d.kind == DeclKind::Type && d.node.kind() == TYPE_SPEC => {
                        let defined = d.node.children().filter(|n| n.kind() != TYPE_PARAMS).last();
                        if defined.is_some_and(|t| t.kind() == STRUCT_TYPE || t.kind() == ARRAY_TYPE) {
                            let sym = self.b.intern(&text(ty));
                            return self.b.alloc(self.cur, Some(sym), at);
                        }
                        Constant::Zero
                    }
                    _ => Constant::Zero,
                }
            } else {
                Constant::Zero
            };
        self.constant(constant, at)
    }

    fn deferred(&mut self, stmt: SyntaxNode<'a>, name: &str) {
        let at = span(stmt);
        let Some(call) = stmt.child(CALL_EXPR) else {
            self.reads(stmt);
            return;
        };
        let Some(callee) = call.first_child().map(unparen) else { return };
        let function = match callee.kind() {
            k if k == NAME => match self.shared.scopes.resolve(callee) {
                Target::Builtin(builtin) => {
                    let sym = self.b.intern(builtin);
                    self.constant(Constant::Func(sym), at)
                }
                Target::Decl(d) if d.kind == DeclKind::Func => {
                    let sym = self.global(callee);
                    self.constant(Constant::Func(sym), at)
                }
                _ => self.expr(callee),
            },
            k if k == SELECTOR_EXPR => {
                if let Some(sym) = self.imported(callee) {
                    self.constant(Constant::Func(sym), at)
                } else {
                    let receiver = callee.first_child().map(|r| self.expr(r));
                    self.b.intrinsic(self.cur, "go.method", receiver.into_iter().collect(), at)
                }
            }
            _ => self.expr(callee),
        };
        let mut args = vec![function];
        for arg in call.child(ARG_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
            let value = self.expr(arg);
            args.push(value);
        }
        self.effect(name, args, at);
    }

    fn return_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let sources: Vec<SyntaxNode<'a>> =
            stmt.child(EXPR_LIST).map(|l| l.children().collect()).unwrap_or_default();
        if sources.is_empty() {
            self.ret(None, at);
            return;
        }
        let n = self.results.len().max(sources.len());
        let values = self.values_for(&sources, n, at);
        self.ret(Some(values), at);
    }

    /// Branches to `then` if `cond` holds and to `otherwise` if not, evaluating `&&`,
    /// `||` and `!` by branching.
    fn cond(&mut self, cond: SyntaxNode<'a>, then: BlockId, otherwise: BlockId) {
        let cond = unparen(cond);
        let at = span(cond);
        if self.depth < MAX_DEPTH {
            self.depth += 1;
            let done = self.short_circuit(cond, then, otherwise);
            self.depth -= 1;
            if done {
                return;
            }
        }
        let value = self.expr(cond);
        self.terminate(
            Terminator::Branch { cond: value, then: Edge::to(then), else_: Edge::to(otherwise) },
            at,
        );
    }

    fn short_circuit(&mut self, cond: SyntaxNode<'a>, then: BlockId, otherwise: BlockId) -> bool {
        let op = crate::syntax::operator(cond);
        if cond.kind() == BINARY_EXPR && (op == Some(AMP_AMP) || op == Some(PIPE_PIPE)) {
            let mut operands = cond.children();
            let (Some(left), Some(right)) = (operands.next(), operands.next()) else { return false };
            let middle = self.new_block(right);
            if op == Some(AMP_AMP) {
                self.cond(left, middle, otherwise);
            } else {
                self.cond(left, then, middle);
            }
            self.b.seal(middle);
            self.cur = middle;
            self.cond(right, then, otherwise);
            return true;
        }
        if cond.kind() == UNARY_EXPR && op == Some(BANG) {
            let Some(operand) = cond.first_child() else { return false };
            self.cond(operand, otherwise, then);
            return true;
        }
        false
    }

    fn if_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let Some(parts) = crate::syntax::If::of(stmt) else {
            self.reads(stmt);
            return;
        };
        if let Some(init) = parts.init {
            self.statement(init, None);
        }
        let then = self.new_block(parts.then);
        let join = self.b.new_block(at);
        let otherwise = parts.otherwise.map(|o| self.new_block(o));
        self.cond(parts.condition, then, otherwise.unwrap_or(join));
        self.b.seal(then);
        self.cur = then;
        self.statements(parts.then.children());
        self.jump(join, at);
        if let (Some(block), Some(node)) = (otherwise, parts.otherwise) {
            self.b.seal(block);
            self.cur = block;
            if node.kind() == IF_STMT {
                self.statement(node, None);
            } else {
                self.statements(node.children());
            }
            self.jump(join, at);
        }
        self.b.seal(join);
        self.cur = join;
    }
}

// Switches, select and loops.
impl<'a> Fn<'a, '_, '_> {
    /// The statements of a clause, after its colon.
    fn clause_statements(clause: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
        let Some(colon) = clause.child_token(COLON) else { return Vec::new() };
        let start = colon.text_range().end;
        clause.children().filter(|n| n.text_range().start >= start).collect()
    }

    /// The init statement and the tag or guard of a switch: the nodes before its `{`,
    /// split at a semicolon.
    fn switch_header(stmt: SyntaxNode<'a>) -> (Option<SyntaxNode<'a>>, Option<SyntaxNode<'a>>) {
        let (mut before, mut after, mut semicolon) = (None, None, false);
        for element in stmt.elements() {
            match element {
                Element::Token(t) if t.kind() == L_BRACE => break,
                Element::Token(t) if t.kind() == SEMICOLON => semicolon = true,
                Element::Node(n) if semicolon => after = Some(n),
                Element::Node(n) => before = Some(n),
                Element::Token(_) => {}
            }
        }
        if semicolon { (before, after) } else { (None, before) }
    }

    fn switch(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        let at = span(stmt);
        let (init, tag) = Self::switch_header(stmt);
        if let Some(init) = init {
            self.statement(init, None);
        }
        let tag = tag.map(|t| self.expr(t));
        let clauses: Vec<SyntaxNode<'a>> = stmt.children().filter(|n| n.kind() == CASE_CLAUSE).collect();
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = clauses.iter().map(|&c| self.new_block(c)).collect();
        let mut default = None;
        for (i, clause) in clauses.iter().enumerate() {
            if clause.child_token(DEFAULT_KW).is_some() {
                default = Some(bodies[i]);
                continue;
            }
            for case in clause.child(EXPR_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
                let next = self.new_block(case);
                match tag {
                    Some(tag) => {
                        let value = self.expr(case);
                        let equal = self.b.op(self.cur, OpKind::Eq, vec![tag, value], span(case));
                        let branch = Terminator::Branch {
                            cond: equal,
                            then: Edge::to(bodies[i]),
                            else_: Edge::to(next),
                        };
                        self.terminate(branch, span(case));
                    }
                    None => self.cond(case, bodies[i], next),
                }
                self.b.seal(next);
                self.cur = next;
            }
        }
        self.jump(default.unwrap_or(exit), at);
        self.clause_bodies(&clauses, &bodies, exit, label, |_, _| {});
    }

    /// Lowers the statements of each clause in its block, with `break` leaving to `exit`
    /// and `fallthrough` going to the next clause. `start` runs first in each clause.
    fn clause_bodies(
        &mut self,
        clauses: &[SyntaxNode<'a>],
        bodies: &[BlockId],
        exit: BlockId,
        label: Option<NodeId>,
        mut start: impl FnMut(&mut Self, usize),
    ) {
        let saved = self.fallthrough;
        self.breakables.push(Breakable { label, exit, next: None });
        for (i, clause) in clauses.iter().enumerate() {
            self.b.seal(bodies[i]);
            self.cur = bodies[i];
            start(self, i);
            self.fallthrough = bodies.get(i + 1).copied();
            self.statements(Self::clause_statements(*clause).into_iter());
            self.jump(exit, span(*clause));
        }
        self.breakables.pop();
        self.fallthrough = saved;
        self.b.seal(exit);
        self.cur = exit;
    }

    fn type_switch(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        let at = span(stmt);
        let (init, guard) = Self::switch_header(stmt);
        if let Some(init) = init {
            self.statement(init, None);
        }
        let (symbol, assertion) = match guard {
            Some(g) if g.kind() == SHORT_VAR_DECL => {
                let mut lists = g.children().filter(|n| n.kind() == EXPR_LIST);
                let symbol = lists
                    .next()
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .and_then(tx0_syntax::SyntaxNode::first_token);
                (
                    symbol.filter(|t| t.text() != b"_").map(tx0_syntax::SyntaxToken::id),
                    lists.next().and_then(tx0_syntax::SyntaxNode::first_child),
                )
            }
            Some(g) => (None, g.first_child()),
            None => (None, None),
        };
        let operand =
            assertion.filter(|a| a.kind() == TYPE_ASSERT_EXPR).and_then(tx0_syntax::SyntaxNode::first_child);
        let Some(operand) = operand else {
            self.reads(stmt);
            return;
        };
        let value = self.expr(operand);
        let clauses: Vec<SyntaxNode<'a>> = stmt.children().filter(|n| n.kind() == CASE_CLAUSE).collect();
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = clauses.iter().map(|&c| self.new_block(c)).collect();
        let mut default = None;
        // The symbol is the operand asserted to the type of a clause with one type, and
        // the operand itself in other clauses.
        let mut single: Vec<Option<String>> = vec![None; clauses.len()];
        for (i, clause) in clauses.iter().enumerate() {
            if clause.child_token(DEFAULT_KW).is_some() {
                default = Some(bodies[i]);
                continue;
            }
            let types: Vec<SyntaxNode<'a>> =
                clause.child(TYPE_LIST).map(|l| l.children().collect()).unwrap_or_default();
            if let [ty] = types.as_slice()
                && !self.is_nil(*ty)
            {
                single[i] = Some(text(*ty));
            }
            for ty in types {
                let next = self.new_block(ty);
                let test = if self.is_nil(ty) {
                    let null = self.constant(Constant::Null, span(ty));
                    self.b.op(self.cur, OpKind::Eq, vec![value, null], span(ty))
                } else {
                    let sym = self.b.intern(&text(ty));
                    self.b.op(self.cur, OpKind::TypeIs(sym), vec![value], span(ty))
                };
                let branch =
                    Terminator::Branch { cond: test, then: Edge::to(bodies[i]), else_: Edge::to(next) };
                self.terminate(branch, span(ty));
                self.b.seal(next);
                self.cur = next;
            }
        }
        self.jump(default.unwrap_or(exit), at);
        self.clause_bodies(&clauses, &bodies, exit, label, |f, i| {
            if let Some(symbol) = symbol {
                let bound = match &single[i] {
                    Some(ty) => {
                        let sym = f.b.intern(ty);
                        f.b.op(f.cur, OpKind::TypeAssert(sym), vec![value], at)
                    }
                    None => value,
                };
                f.declare_local(symbol, bound, at);
            }
        });
    }

    fn is_nil(&self, ty: SyntaxNode<'_>) -> bool {
        ty.kind() == TYPE_NAME
            && ty.text() == b"nil"
            && matches!(self.shared.scopes.resolve_type_name(ty), Target::Builtin("nil"))
    }

    fn select(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        let at = span(stmt);
        let clauses: Vec<SyntaxNode<'a>> = stmt.children().filter(|n| n.kind() == COMM_CLAUSE).collect();
        // The channel of each receiving case. All channels and values to send are
        // evaluated on entering the statement, in order.
        let mut channels: Vec<Option<ValueId>> = vec![None; clauses.len()];
        let mut operands = Vec::new();
        for (i, clause) in clauses.iter().enumerate() {
            let Some(comm) = clause.first_child().filter(|_| clause.child_token(CASE_KW).is_some()) else {
                continue;
            };
            if comm.kind() == SEND_STMT {
                for part in comm.children() {
                    let value = self.expr(part);
                    operands.push(value);
                }
                continue;
            }
            let receive = if comm.kind() == EXPR_STMT {
                comm.first_child()
            } else {
                comm.children()
                    .filter(|n| n.kind() == EXPR_LIST)
                    .nth(1)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
            };
            let channel = receive
                .map(unparen)
                .filter(|r| r.kind() == UNARY_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if let Some(channel) = channel {
                let value = self.expr(channel);
                channels[i] = Some(value);
                operands.push(value);
            }
        }
        let chosen = self.b.intrinsic(self.cur, "go.select", operands, at);
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = clauses.iter().map(|&c| self.new_block(c)).collect();
        let mut arms = Vec::new();
        let mut default = None;
        for (i, clause) in clauses.iter().enumerate() {
            if clause.child_token(DEFAULT_KW).is_some() {
                default = Some(bodies[i]);
            } else {
                arms.push((Constant::Int(i64::try_from(i).unwrap_or(i64::MAX)), Edge::to(bodies[i])));
            }
        }
        let default = default.unwrap_or_else(|| {
            // Without a default case, select waits until a case can proceed.
            let block = self.b.new_block(at);
            self.b.terminate(block, Terminator::Unreachable, at);
            block
        });
        self.terminate(Terminator::Switch { on: chosen, arms, default: Edge::to(default) }, at);
        self.clause_bodies(&clauses, &bodies, exit, label, |f, i| {
            let (Some(channel), Some(comm)) = (channels[i], clauses[i].first_child()) else { return };
            let received = f.b.intrinsic(f.cur, "go.recv", vec![channel], span(comm));
            if comm.kind() == EXPR_STMT {
                return;
            }
            let decl = (comm.kind() == SHORT_VAR_DECL).then(|| comm.id());
            let Some(left) = comm.children().find(|n| n.kind() == EXPR_LIST) else { return };
            let targets: Vec<SyntaxNode<'a>> = left.children().collect();
            let lhs: Vec<Lhs> = targets.iter().map(|&t| f.lhs(t, decl)).collect();
            let mut values = vec![received];
            if lhs.len() > 1 {
                values.push(f.b.intrinsic(f.cur, "go.ok", vec![received], span(comm)));
            }
            for (lhs, value) in lhs.into_iter().zip(values) {
                f.assign(lhs, value, span(comm));
            }
        });
    }

    fn for_stmt(&mut self, stmt: SyntaxNode<'a>, label: Option<NodeId>) {
        let at = span(stmt);
        let header = stmt.first_child().filter(|n| n.kind() != BLOCK);
        let body = stmt.child(BLOCK);
        match header {
            Some(clause) if clause.kind() == RANGE_CLAUSE => self.range(clause, body, label, at),
            Some(clause) if clause.kind() == FOR_CLAUSE => {
                let [init, cond, post] = crate::syntax::for_clause(clause);
                if let Some(init) = init {
                    self.statement(init, None);
                }
                self.cycle(cond, post, body, label, at);
            }
            cond => self.cycle(cond, None, body, label, at),
        }
    }

    /// A loop with an optional condition and post statement.
    fn cycle(
        &mut self,
        cond: Option<SyntaxNode<'a>>,
        post: Option<SyntaxNode<'a>>,
        body: Option<SyntaxNode<'a>>,
        label: Option<NodeId>,
        at: Span,
    ) {
        let head = self.b.new_block(at);
        let start = self.b.new_block(at);
        let exit = self.b.new_block(at);
        let next = self.b.new_block(at);
        self.jump(head, at);
        self.cur = head;
        match cond {
            Some(cond) => self.cond(cond, start, exit),
            None => self.jump(start, at),
        }
        self.b.seal(start);
        self.cur = start;
        self.breakables.push(Breakable { label, exit, next: Some(next) });
        if let Some(body) = body {
            self.statements(body.children());
        }
        self.breakables.pop();
        self.jump(next, at);
        self.b.seal(next);
        self.cur = next;
        if let Some(post) = post {
            self.statement(post, None);
        }
        self.jump(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.cur = exit;
    }

    fn range(
        &mut self,
        clause: SyntaxNode<'a>,
        body: Option<SyntaxNode<'a>>,
        label: Option<NodeId>,
        at: Span,
    ) {
        let Some(over) = clause.children().last().filter(|n| n.kind() != EXPR_LIST) else {
            self.reads(clause);
            return;
        };
        let value = self.expr(over);
        let iterator = self.b.intrinsic(self.cur, "go.range", vec![value], at);
        let head = self.b.new_block(at);
        let start = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.jump(head, at);
        self.cur = head;
        let more = self.b.intrinsic(self.cur, "go.next", vec![iterator], at);
        self.terminate(Terminator::Branch { cond: more, then: Edge::to(start), else_: Edge::to(exit) }, at);
        self.b.seal(start);
        self.cur = start;
        if let Some(targets) = clause.child(EXPR_LIST) {
            let decl = clause.child_token(COLON_EQ).map(|_| clause.id());
            let targets: Vec<SyntaxNode<'a>> = targets.children().collect();
            let lhs: Vec<Lhs> = targets.iter().map(|&t| self.lhs(t, decl)).collect();
            for (i, lhs) in lhs.into_iter().enumerate() {
                let name = if i == 0 { "go.key" } else { "go.value" };
                let value = self.b.intrinsic(self.cur, name, vec![iterator], at);
                self.assign(lhs, value, at);
            }
        }
        self.breakables.push(Breakable { label, exit, next: Some(head) });
        if let Some(body) = body {
            self.statements(body.children());
        }
        self.breakables.pop();
        self.jump(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.cur = exit;
    }
}

/// Predeclared types, whose calls are conversions.
const BUILTIN_TYPES: [&str; 22] = [
    "any",
    "bool",
    "byte",
    "comparable",
    "complex128",
    "complex64",
    "error",
    "float32",
    "float64",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "rune",
    "string",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

// Expressions.
impl<'a> Fn<'a, '_, '_> {
    /// An opaque value that reads the local variables named inside `node`.
    fn reads(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let mut args = Vec::new();
        for name in node.descendants().filter(|n| n.kind() == NAME) {
            if let Target::Decl(d) = self.shared.scopes.resolve(name)
                && is_local(d.kind)
                && !d.package_level
            {
                args.push(self.read_local(d.name.id(), at));
            }
        }
        let what = self.node.tree().language().kind_name(node.kind());
        self.opaque(what, args, at)
    }

    /// The symbol of a package-level name of this package.
    fn global(&mut self, name: SyntaxNode<'_>) -> tx0_ir::Sym {
        let package = std::mem::take(&mut self.shared.package);
        let sym = self.qualified(package.as_bytes(), name.text());
        self.shared.package = package;
        sym
    }

    /// The symbol of `pkg.Member` when `pkg` is an import, with the import path.
    fn imported(&mut self, selector: SyntaxNode<'_>) -> Option<tx0_ir::Sym> {
        let (path, member) = self.shared.scopes.imported(selector)?;
        Some(self.qualified(path, member))
    }

    /// The symbol `qualifier.name`, built in a buffer that is kept between calls.
    fn qualified(&mut self, qualifier: &[u8], name: &[u8]) -> tx0_ir::Sym {
        let mut text = std::mem::take(&mut self.scratch);
        text.clear();
        text.push_str(&String::from_utf8_lossy(qualifier));
        text.push('.');
        text.push_str(&String::from_utf8_lossy(name));
        let sym = self.b.intern(&text);
        self.scratch = text;
        sym
    }

    fn expr(&mut self, node: SyntaxNode<'a>) -> ValueId {
        if self.b.exhausted() {
            return self.opaque("expression", Vec::new(), span(node));
        }
        if self.depth >= MAX_DEPTH {
            return self.reads(node);
        }
        self.depth += 1;
        let value = self.expr_inner(node);
        self.depth -= 1;
        value
    }

    fn expr_inner(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        match node.kind() {
            k if k == NAME => self.name(node),
            k if k == LITERAL => self.literal(node),
            k if k == PAREN_EXPR => match node.first_child() {
                Some(inner) => self.expr(inner),
                None => self.reads(node),
            },
            k if k == COMPOSITE_LIT => match node.child(LITERAL_VALUE) {
                Some(value) => {
                    let ty = node.first_child().filter(|t| t.kind() != LITERAL_VALUE);
                    self.composite(ty, value)
                }
                None => self.reads(node),
            },
            k if k == FUNC_LIT => self.closure(node),
            k if k == SELECTOR_EXPR => {
                if let Some(sym) = self.imported(node) {
                    return self.b.load(self.cur, Place::Global(sym), at);
                }
                let (Some(operand), Some(field)) = (node.first_child(), node.child_token(IDENT)) else {
                    return self.reads(node);
                };
                let base = self.expr(operand);
                let field = self.b.intern(&String::from_utf8_lossy(field.text()));
                self.b.load(self.cur, Place::Field { base, field }, at)
            }
            k if k == INDEX_EXPR => {
                let mut parts = node.children();
                let Some(operand) = parts.next() else { return self.reads(node) };
                let base = self.expr(operand);
                let key = parts.next().map(|k| self.expr(k));
                for extra in parts {
                    self.expr(extra);
                }
                self.b.load(self.cur, Place::Index { base, key }, at)
            }
            k if k == SLICE_EXPR => {
                let args: Vec<ValueId> = node.children().map(|n| self.expr(n)).collect();
                self.b.op(self.cur, OpKind::Slice, args, at)
            }
            k if k == TYPE_ASSERT_EXPR => {
                let mut parts = node.children();
                let Some(operand) = parts.next() else { return self.reads(node) };
                let value = self.expr(operand);
                let ty = parts.next().map_or_else(|| "type".to_owned(), text);
                let sym = self.b.intern(&ty);
                self.b.op(self.cur, OpKind::TypeAssert(sym), vec![value], at)
            }
            k if k == CALL_EXPR => {
                let mut results = self.call(node, 1);
                match results.pop() {
                    Some(value) => value,
                    None => self.constant(Constant::Zero, at),
                }
            }
            k if k == UNARY_EXPR => self.unary(node),
            k if k == BINARY_EXPR => self.binary(node),
            k if [
                TYPE_NAME,
                POINTER_TYPE,
                ARRAY_TYPE,
                SLICE_TYPE,
                MAP_TYPE,
                CHAN_TYPE,
                FUNC_TYPE,
                STRUCT_TYPE,
                INTERFACE_TYPE,
                PAREN_TYPE,
            ]
            .contains(&k) =>
            {
                // A type where a value could stand, as in an instantiation `f[int]`.
                self.constant(Constant::Zero, at)
            }
            _ => self.reads(node),
        }
    }

    fn name(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        match self.shared.scopes.resolve(node) {
            Target::Decl(d) if is_local(d.kind) && !d.package_level => self.read_local(d.name.id(), at),
            Target::Decl(d) if d.kind == DeclKind::Const => match d.value.map(unparen) {
                Some(value) if value.kind() == LITERAL => self.literal(value),
                _ => {
                    let sym = self.global(node);
                    self.b.load(self.cur, Place::Global(sym), at)
                }
            },
            Target::Decl(d) if d.kind == DeclKind::Func => {
                let sym = self.global(node);
                self.constant(Constant::Func(sym), at)
            }
            Target::Decl(d) if d.kind == DeclKind::Type || d.kind == DeclKind::TypeParam => {
                self.constant(Constant::Zero, at)
            }
            Target::Builtin("nil") => self.constant(Constant::Null, at),
            Target::Builtin("true") => self.constant(Constant::Bool(true), at),
            Target::Builtin("false") => self.constant(Constant::Bool(false), at),
            Target::Builtin(name) => {
                let sym = self.b.intern(name);
                self.constant(Constant::Func(sym), at)
            }
            Target::Import(_) => self.constant(Constant::Zero, at),
            Target::Decl(_) | Target::Unknown => {
                if node.text() == b"_" {
                    return self.constant(Constant::Zero, at);
                }
                let sym = self.global(node);
                self.b.load(self.cur, Place::Global(sym), at)
            }
        }
    }

    fn literal(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(token) = node.first_token() else { return self.reads(node) };
        let raw = token.text();
        let kind = token.kind();
        let constant = if kind == INT {
            int_value(raw)
                .map_or_else(|| Constant::Number(String::from_utf8_lossy(raw).into()), Constant::Int)
        } else if kind == STRING {
            match string_value(raw) {
                Some(bytes) => Constant::Str(bytes.into()),
                None => Constant::Zero,
            }
        } else if kind == RUNE {
            rune_value(raw)
                .map_or_else(|| Constant::Number(String::from_utf8_lossy(raw).into()), Constant::Int)
        } else {
            Constant::Number(String::from_utf8_lossy(raw).into())
        };
        self.constant(constant, at)
    }

    /// A composite literal: a fresh object with its elements stored into it. Keys of
    /// struct literals are fields; those of maps, slices and arrays are values.
    fn composite(&mut self, ty: Option<SyntaxNode<'a>>, value: SyntaxNode<'a>) -> ValueId {
        let at = span(value);
        let sym = ty.map(|t| self.b.intern(&text(t)));
        let object = self.b.alloc(self.cur, sym, ty.map_or(at, span));
        let keyed_by_value = ty.is_some_and(|t| [MAP_TYPE, SLICE_TYPE, ARRAY_TYPE].contains(&t.kind()));
        let mut index = 0;
        for element in value.children() {
            if element.kind() == KEYED_ELEMENT {
                let mut parts = element.children();
                let (Some(key), Some(item)) = (parts.next(), parts.next()) else {
                    self.reads(element);
                    continue;
                };
                let place = if key.kind() == NAME && !keyed_by_value {
                    let field = self.b.intern(&String::from_utf8_lossy(key.text()));
                    Place::Field { base: object, field }
                } else {
                    let key = self.element(key);
                    Place::Index { base: object, key: Some(key) }
                };
                let item = self.element(item);
                self.b.store(self.cur, place, item, span(element));
            } else {
                let item = self.element(element);
                let key = self.constant(Constant::Int(index), span(element));
                index += 1;
                self.b.store(self.cur, Place::Index { base: object, key: Some(key) }, item, span(element));
            }
        }
        object
    }

    fn element(&mut self, node: SyntaxNode<'a>) -> ValueId {
        if node.kind() == LITERAL_VALUE { self.composite(None, node) } else { self.expr(node) }
    }

    /// A function literal: its own body, and a closure of it here.
    fn closure(&mut self, node: SyntaxNode<'a>) -> ValueId {
        self.closures += 1;
        let path = format!("{}.func{}", self.path, self.closures);
        let (body, captures) = Fn::lower(&mut *self.shared, node, path.clone(), BodyKind::Closure);
        self.shared.out.push(LoweredBody { node: node.id(), body });
        let at = span(node);
        let values: Vec<ValueId> = captures
            .into_iter()
            .map(|(token, by_cell)| match (self.slot(token), by_cell) {
                (Slot::Cell(var), true) => self.b.read_var(var, self.cur),
                _ => self.read_local(token, at),
            })
            .collect();
        let func = self.b.intern(&format!("{}.{path}", self.shared.package));
        self.b.define(self.cur, at, |dst| Inst::MakeClosure { dst, func, captures: values })
    }

    fn unary(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let (Some(op), Some(operand)) = (crate::syntax::operator(node), node.first_child()) else {
            return self.reads(node);
        };
        let unary = |f: &mut Self, op: OpKind| {
            let value = f.expr(operand);
            f.b.op(f.cur, op, vec![value], at)
        };
        match op {
            k if k == MINUS => unary(self, OpKind::Neg),
            k if k == BANG => unary(self, OpKind::Not),
            k if k == CARET => unary(self, OpKind::BitNot),
            k if k == PLUS => self.expr(operand),
            k if k == STAR => {
                let pointer = self.expr(operand);
                self.b.load(self.cur, Place::Deref(pointer), at)
            }
            k if k == AMP => self.address(operand, at),
            k if k == ARROW => {
                let channel = self.expr(operand);
                self.b.intrinsic(self.cur, "go.recv", vec![channel], at)
            }
            _ => self.reads(node),
        }
    }

    /// `&operand`.
    fn address(&mut self, operand: SyntaxNode<'a>, at: Span) -> ValueId {
        let operand = unparen(operand);
        let kind = operand.kind();
        if kind == COMPOSITE_LIT {
            return self.expr(operand);
        }
        if kind == NAME
            && let Target::Decl(d) = self.shared.scopes.resolve(operand)
            && is_local(d.kind)
            && !d.package_level
            && let Slot::Cell(var) = self.slot(d.name.id())
        {
            return self.b.read_var(var, self.cur);
        }
        let args: Vec<ValueId> = if kind == SELECTOR_EXPR || kind == INDEX_EXPR {
            if kind == SELECTOR_EXPR && self.imported(operand).is_some() {
                Vec::new()
            } else {
                operand.children().map(|c| self.expr(c)).collect()
            }
        } else if kind == NAME {
            Vec::new()
        } else {
            vec![self.expr(operand)]
        };
        self.b.intrinsic(self.cur, "go.addr", args, at)
    }

    fn binary(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let op = crate::syntax::operator(node);
        if op == Some(AMP_AMP) || op == Some(PIPE_PIPE) {
            return self.boolean(node);
        }
        let kind = match op {
            Some(k) if k == PLUS => OpKind::Add,
            Some(k) if k == MINUS => OpKind::Sub,
            Some(k) if k == STAR => OpKind::Mul,
            Some(k) if k == SLASH => OpKind::Div,
            Some(k) if k == PERCENT => OpKind::Rem,
            Some(k) if k == AMP => OpKind::And,
            Some(k) if k == PIPE => OpKind::Or,
            Some(k) if k == CARET => OpKind::Xor,
            Some(k) if k == SHL => OpKind::Shl,
            Some(k) if k == SHR => OpKind::Shr,
            Some(k) if k == AMP_CARET => OpKind::AndNot,
            Some(k) if k == EQ_EQ => OpKind::Eq,
            Some(k) if k == BANG_EQ => OpKind::Ne,
            Some(k) if k == LT => OpKind::Lt,
            Some(k) if k == LT_EQ => OpKind::Le,
            Some(k) if k == GT => OpKind::Gt,
            Some(k) if k == GT_EQ => OpKind::Ge,
            _ => return self.reads(node),
        };
        let mut operands = node.children();
        let (Some(left), Some(right)) = (operands.next(), operands.next()) else { return self.reads(node) };
        let (left, right) = (self.expr(left), self.expr(right));
        self.b.op(self.cur, kind, vec![left, right], at)
    }

    /// The value of `a && b` or `a || b`, through branches.
    fn boolean(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let var = self.b.new_var("cond");
        let (yes, no, join) = (self.b.new_block(at), self.b.new_block(at), self.b.new_block(at));
        self.cond(node, yes, no);
        for (block, value) in [(yes, true), (no, false)] {
            self.b.seal(block);
            self.cur = block;
            let constant = self.constant(Constant::Bool(value), at);
            self.b.write_var(var, block, constant);
            self.jump(join, at);
        }
        self.b.seal(join);
        self.cur = join;
        self.b.read_var(var, join)
    }

    /// A call with `n` results.
    fn call(&mut self, node: SyntaxNode<'a>, n: usize) -> Vec<ValueId> {
        let at = span(node);
        let Some(callee) = node.first_child().map(unparen) else { return vec![self.reads(node); n] };
        let args: Vec<SyntaxNode<'a>> =
            node.child(ARG_LIST).map(|l| l.children().collect()).unwrap_or_default();
        let kind = callee.kind();
        let target = if kind == NAME { self.shared.scopes.resolve(callee) } else { Target::Unknown };
        if let Target::Builtin(name) = target {
            return self.builtin(name, &args, n, at);
        }
        let conversion = match target {
            Target::Decl(d) => d.kind == DeclKind::Type || d.kind == DeclKind::TypeParam,
            _ => {
                [
                    ARRAY_TYPE,
                    SLICE_TYPE,
                    MAP_TYPE,
                    CHAN_TYPE,
                    FUNC_TYPE,
                    POINTER_TYPE,
                    INTERFACE_TYPE,
                    PAREN_TYPE,
                ]
                .contains(&kind)
                    || (kind == UNARY_EXPR && self.names_type(callee))
            }
        };
        if conversion {
            let values: Vec<ValueId> = args.iter().map(|&a| self.expr(a)).collect();
            let sym = self.b.intern(&text(callee));
            let value = self.b.op(self.cur, OpKind::Convert(sym), values, at);
            return self.pad(vec![value], n, at);
        }
        let function = match kind {
            k if k == SELECTOR_EXPR => match self.imported(callee) {
                // The operand of `unsafe.Sizeof` and its siblings is not evaluated.
                Some(sym)
                    if ["unsafe.Sizeof", "unsafe.Alignof", "unsafe.Offsetof"]
                        .contains(&self.b.symbol(sym)) =>
                {
                    let name = self.b.symbol(sym).to_owned();
                    let value = self.b.intrinsic(self.cur, &name, Vec::new(), at);
                    return self.pad(vec![value], n, at);
                }
                Some(sym) => Callee::Static(sym),
                None => {
                    let (Some(operand), Some(member)) = (callee.first_child(), callee.child_token(IDENT))
                    else {
                        return vec![self.reads(node); n];
                    };
                    let receiver = self.expr(operand);
                    let selector = self.b.intern(&String::from_utf8_lossy(member.text()));
                    Callee::Virtual { receiver, selector }
                }
            },
            k if k == NAME => match target {
                Target::Decl(d) if is_local(d.kind) && !d.package_level => Callee::Value(self.name(callee)),
                Target::Decl(d) if d.kind == DeclKind::Var => Callee::Value(self.name(callee)),
                _ => Callee::Static(self.global(callee)),
            },
            _ => Callee::Value(self.expr(callee)),
        };
        let values: Vec<ValueId> = args.iter().map(|&a| self.expr(a)).collect();
        let unwind = self.handler.map(|(block, _)| Edge::to(block));
        let (next, results) = self.b.call(self.cur, function, values, n, unwind, at);
        self.cur = next;
        results
    }

    /// Whether `*T` in `(*T)(x)` names a type, which makes the call a conversion.
    fn names_type(&self, unary: SyntaxNode<'_>) -> bool {
        unary.child_token(STAR).is_some()
            && unary.first_child().map(unparen).is_some_and(|t| {
                t.kind() == SELECTOR_EXPR
                    || (t.kind() == NAME
                        && matches!(
                            self.shared.scopes.resolve(t),
                            Target::Decl(d) if d.kind == DeclKind::Type || d.kind == DeclKind::TypeParam
                        ))
            })
    }

    fn pad(&mut self, mut values: Vec<ValueId>, n: usize, at: Span) -> Vec<ValueId> {
        while values.len() < n {
            let first = values[0];
            let ok = self.b.intrinsic(self.cur, "go.ok", vec![first], at);
            values.push(ok);
        }
        values.truncate(n);
        values
    }

    fn builtin(&mut self, name: &'static str, args: &[SyntaxNode<'a>], n: usize, at: Span) -> Vec<ValueId> {
        match name {
            "panic" => {
                let value = match args.first() {
                    Some(&arg) => self.expr(arg),
                    None => self.constant(Constant::Null, at),
                };
                match self.handler {
                    Some((handler, _)) => {
                        self.terminate(Terminator::Goto(Edge { block: handler, args: vec![value] }), at);
                    }
                    None => self.terminate(Terminator::Throw(value), at),
                }
                self.dead();
                (0..n).map(|_| self.constant(Constant::Zero, at)).collect()
            }
            "new" | "make" => {
                let ty = args.first().map(|&t| self.b.intern(&text(t)));
                let object = self.b.alloc(self.cur, ty, at);
                let sizes: Vec<ValueId> = args.iter().skip(1).map(|&a| self.expr(a)).collect();
                if !sizes.is_empty() {
                    let mut operands = vec![object];
                    operands.extend(sizes);
                    self.effect("go.make", operands, at);
                }
                self.pad(vec![object], n.max(1), at).into_iter().take(n).collect()
            }
            _ if BUILTIN_TYPES.contains(&name) => {
                let values: Vec<ValueId> = args.iter().map(|&a| self.expr(a)).collect();
                let sym = self.b.intern(name);
                let value = self.b.op(self.cur, OpKind::Convert(sym), values, at);
                self.pad(vec![value], n, at)
            }
            _ => {
                let values: Vec<ValueId> = args.iter().map(|&a| self.expr(a)).collect();
                let value = self.b.intrinsic(self.cur, &format!("go.{name}"), values, at);
                self.pad(vec![value], n, at)
            }
        }
    }
}

/// The value of an integer literal, if it fits in an `i64`.
fn int_value(text: &[u8]) -> Option<i64> {
    let digits: String = String::from_utf8_lossy(text).chars().filter(|&c| c != '_').collect();
    let lower = digits.to_ascii_lowercase();
    let (radix, rest) = if let Some(rest) = lower.strip_prefix("0x") {
        (16, rest.to_owned())
    } else if let Some(rest) = lower.strip_prefix("0b") {
        (2, rest.to_owned())
    } else if let Some(rest) = lower.strip_prefix("0o") {
        (8, rest.to_owned())
    } else if lower.len() > 1 && lower.starts_with('0') {
        (8, lower[1..].to_owned())
    } else {
        (10, lower)
    };
    i64::from_str_radix(&rest, radix).ok()
}

/// The code point of a rune literal.
fn rune_value(text: &[u8]) -> Option<i64> {
    let inner = text.strip_prefix(b"'")?.strip_suffix(b"'")?;
    let bytes = match inner {
        b"\\'" => vec![b'\''],
        b"\"" => vec![b'"'],
        _ => {
            let mut quoted = vec![b'"'];
            quoted.extend_from_slice(inner);
            quoted.push(b'"');
            string_value(&quoted)?
        }
    };
    if let [byte] = bytes.as_slice() {
        return Some(i64::from(*byte));
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let mut chars = text.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(i64::from(u32::from(c)))
}
