//! Lowering Java code to the shared IR.
//!
//! [`Lowered::new`] turns every method, constructor, initializer and lambda of a file into
//! a [`Body`], including those of nested, local and anonymous classes. Local variables,
//! parameters, pattern variables, resources and the parameters of `catch` clauses become
//! SSA values. Java lets lambdas and inner classes read only variables that are never
//! assigned after their declaration, so captures are always passed by value. Fields are
//! places: instance fields of the class of `this` are [`Place::Field`] of the receiver,
//! static fields and names this file cannot resolve are [`Place::Global`], elements of
//! arrays are [`Place::Index`]. A method called on a receiver first reads the object the
//! receiver refers to, as [`Place::Deref`], since a call on `null` throws; that is how the
//! analyses learn that the receiver is not null after the call. Inside a `try` statement
//! with a handler that read is left out, since the exception would continue at the
//! handler, an edge the read cannot have.
//!
//! Control flow follows the statements: `if`, `while`, `do`, both forms of `for`, labels
//! with `break` and `continue`, `switch` statements and expressions with groups that fall
//! through or with arrows, `yield`, `return`, `throw`, `assert`, `synchronized` and the
//! short-circuit operators. A value that passed `x instanceof T` or a type pattern is
//! known not to be null: the test of the type is followed by a test against `null` whose
//! failing side cannot be reached. Exceptions are edges: inside a
//! `try` statement, every call and every `throw` may continue at the handler, which runs
//! the `catch` clause whose type matches or passes the exception on. A `finally` block is
//! lowered once for every way out of its `try` statement: after normal completion, after
//! an exception, which it throws again, and before each `return`, `break`, `continue` and
//! `yield` that leaves it. The resources of a `try` statement are closed the same way, in
//! reverse order. Calls of `Objects.requireNonNull` and the checks of common assertion
//! libraries throw unless their condition holds, which the lowering spells out as a
//! branch. Exceptions that do not come from calls or `throw`, such as a division by zero,
//! are not edges.
//!
//! Types are mostly not known: a call through a receiver is a virtual call by name,
//! `new T(...)` allocates and then calls `T.<init>`, and a cast is an assertion of the
//! type as written. A receiver that names a type rather than a value, as in
//! `Math.max(a, b)`, makes the call static. Whatever is not understood is lowered to an
//! opaque operation that reads the local variables inside it, and marks the body
//! [`BodyFlags::OPAQUE`]. Field initializers are not lowered.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::HashMap;
use std::rc::Rc;

use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, Inst, OpKind, ParamKind,
    Place, Span, Sym, Terminator, ValueId, Var,
};
use tx0_java::kind::*;
use tx0_rule::Context;
use tx0_syntax::{Element, NodeId, SyntaxNode, SyntaxTree, TokenId};

use crate::scope::{Scopes, Target, VarKind, this_class};
use crate::syntax::{Call, operation, unparen};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
/// It bounds the stack the lowering needs.
const MAX_DEPTH: u32 = 160;

/// Lambdas and classes within each other whose bodies are lowered, at most: each is lowered
/// within the body around it, and deeper ones are read as opaque so that they cannot
/// exhaust the stack.
const MAX_NESTED: u32 = 32;

/// How many statements a body may lower, counting each copy of a `finally` block, as a
/// multiple of the number of its tokens, before the rest is lowered as opaque.
const BUDGET_PER_TOKEN: usize = 8;

/// The bodies of one file.
#[derive(Debug, Default)]
pub struct Lowered {
    /// In the order of their syntax nodes: methods before the lambdas inside them.
    pub bodies: Vec<LoweredBody>,
}

/// A body with the syntax node it comes from: a `METHOD_DECL`, `CONSTRUCTOR_DECL`,
/// `COMPACT_CONSTRUCTOR_DECL`, `INITIALIZER` or `LAMBDA_EXPR`.
#[derive(Debug)]
pub struct LoweredBody {
    pub node: NodeId,
    pub body: Body,
}

impl Lowered {
    /// Lowers every body of a file.
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        lower_file(tree, &Scopes::new(tree))
    }

    /// Lowers every body of a file whose names are already resolved.
    #[must_use]
    pub fn with_scopes(tree: &SyntaxTree, scopes: &Scopes<'_>) -> Self {
        lower_file(tree, scopes)
    }

    /// The bodies of the file a rule is checking, lowered once for all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'_>) -> Rc<Self> {
        let scopes = Scopes::of(cx);
        cx.shared(|tree| lower_file(tree, &scopes))
    }

    /// The body lowered from a node.
    #[must_use]
    pub fn body(&self, node: NodeId) -> Option<&Body> {
        let i = self.bodies.binary_search_by_key(&node, |b| b.node).ok()?;
        Some(&self.bodies[i].body)
    }
}

fn lower_file(tree: &SyntaxTree, scopes: &Scopes<'_>) -> Lowered {
    let root = tree.root();
    let package = scopes.package().unwrap_or_default().to_owned();
    let mut shared = Shared { scopes, package, out: Vec::new(), builders: Vec::new(), nested: 0 };
    let mut captured = Vec::new();
    members(&mut shared, root, "", &mut captured);
    shared.out.sort_by_key(|b| b.node);
    Lowered { bodies: shared.out }
}

/// Lowers the bodies among the members of a class body, an enum body or a source file, and
/// those of the classes nested in them. The variables of enclosing bodies that they read
/// are added to `captured`.
fn members<'a>(
    shared: &mut Shared<'a, '_>,
    holder: SyntaxNode<'a>,
    prefix: &str,
    captured: &mut Vec<TokenId>,
) {
    for member in holder.children() {
        let kind = member.kind();
        if [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL].contains(&kind) {
            let name = crate::decl::name_text(member);
            let path = join(prefix, &name);
            for body in member.children().filter(|c| c.kind() == CLASS_BODY || c.kind() == ENUM_BODY) {
                members(shared, body, &path, captured);
            }
        } else if kind == ENUM_CONSTANT {
            if let Some(body) = member.child(CLASS_BODY) {
                let path = join(prefix, &crate::decl::name_text(member));
                members(shared, body, &path, captured);
            }
        } else if kind == METHOD_DECL || kind == CONSTRUCTOR_DECL || kind == COMPACT_CONSTRUCTOR_DECL {
            if member.child(BLOCK).is_none() {
                continue;
            }
            let static_ = crate::decl::has_modifier(member, STATIC_KW);
            let kind = if static_ { BodyKind::Function } else { BodyKind::Method };
            let path = join(prefix, &method_name(member));
            let (body, caps) = Fn::lower(shared, member, path, kind);
            shared.out.push(LoweredBody { node: member.id(), body });
            captured.extend(caps);
        } else if kind == INITIALIZER {
            let static_ = member.child_token(STATIC_KW).is_some();
            let (name, kind) =
                if static_ { ("<clinit>", BodyKind::ClassInit) } else { ("<init-block>", BodyKind::Method) };
            let path = join(prefix, name);
            let (body, caps) = Fn::lower(shared, member, path, kind);
            shared.out.push(LoweredBody { node: member.id(), body });
            captured.extend(caps);
        }
    }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}

/// `name(int,String)`: the name and the types of the parameters as written, which tells
/// overloads apart.
fn method_name(method: SyntaxNode<'_>) -> String {
    let name =
        if method.kind() == METHOD_DECL { crate::decl::name_text(method) } else { "<init>".to_owned() };
    let types: Vec<String> = method
        .child(PARAM_LIST)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
        .map(|p| crate::scope::type_child(p).map_or_else(String::new, text))
        .collect();
    format!("{name}({})", types.join(","))
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// The text of a node without whitespace and comments, for symbols such as type names.
fn text(node: SyntaxNode<'_>) -> String {
    let mut out = String::new();
    for token in node.tokens() {
        out.push_str(&String::from_utf8_lossy(token.text()));
    }
    out
}

fn is_local(kind: VarKind) -> bool {
    matches!(
        kind,
        VarKind::Local
            | VarKind::Parameter
            | VarKind::LambdaParameter
            | VarKind::CatchParameter
            | VarKind::Resource
            | VarKind::Pattern
    )
}

/// The smallest node of a tree that covers a span, for findings at the source of a value
/// or instruction.
#[must_use]
pub fn covering(tree: &SyntaxTree, span: Span) -> Option<SyntaxNode<'_>> {
    let mut node = tree.root();
    let contains = |n: SyntaxNode<'_>| n.text_range().start <= span.start && span.end <= n.text_range().end;
    if !contains(node) {
        return None;
    }
    while let Some(child) = node.children().find(|c| contains(*c)) {
        node = child;
    }
    Some(node)
}

/// What all bodies of a file share while they are lowered.
struct Shared<'a, 'r> {
    scopes: &'r Scopes<'a>,
    package: String,
    out: Vec<LoweredBody>,
    /// Builders of finished bodies, kept for their buffers. Bodies nest, so there can be
    /// several.
    builders: Vec<Builder>,
    /// Lambdas and classes in bodies around the one being lowered.
    nested: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Jump {
    Loop,
    Switch,
    /// A labeled statement that is not a loop or `switch`: only `break` with its label
    /// leaves it.
    Labeled,
}

/// A statement that `break` leaves, and `continue` continues if it is a loop.
#[derive(Clone, Copy, Debug)]
struct Breakable<'a> {
    kind: Jump,
    label: Option<&'a [u8]>,
    exit: BlockId,
    next: Option<BlockId>,
    /// The number of cleanups in force at the statement.
    cleanups: usize,
}

/// Code that runs when control leaves a `try` statement, however it leaves.
#[derive(Clone, Debug)]
enum Cleanup<'a> {
    Finally {
        block: SyntaxNode<'a>,
        handler: Option<BlockId>,
    },
    /// Closing the resources of a `try` statement, last first.
    Close {
        resources: Vec<ValueId>,
        handler: Option<BlockId>,
        at: Span,
    },
}

/// A `switch` expression that `yield` gives a value to.
#[derive(Clone, Copy, Debug)]
struct Yield {
    result: Var,
    exit: BlockId,
    cleanups: usize,
}

/// Where an assignment goes.
#[derive(Clone, Copy, Debug)]
enum Lhs {
    Local(TokenId),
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
    slots: HashMap<TokenId, Var>,
    captures: Vec<TokenId>,
    /// The receiver, in instance methods, constructors and initializers.
    this: Option<ValueId>,
    /// The class `this` refers to.
    class: Option<SyntaxNode<'a>>,
    breakables: Vec<Breakable<'a>>,
    cleanups: Vec<Cleanup<'a>>,
    yields: Vec<Yield>,
    handler: Option<BlockId>,
    lambdas: u32,
    classes: u32,
    depth: u32,
    budget: usize,
    /// Whether integer literals are being lowered for a `float` or `double` variable,
    /// where they are not integers.
    floating: bool,
}

impl<'a, 'r, 's> Fn<'a, 'r, 's> {
    /// Lowers a body. Returns it and the variables of enclosing bodies it reads, in the
    /// order of [`Body::captures`].
    fn lower(
        shared: &'s mut Shared<'a, 'r>,
        node: SyntaxNode<'a>,
        path: String,
        kind: BodyKind,
    ) -> (Body, Vec<TokenId>) {
        let key = FuncKey { package: shared.package.as_str().into(), path: path.as_str().into() };
        let tokens = node.token_ids().len();
        let b = match shared.builders.pop() {
            Some(mut b) => {
                b.reset(key.clone(), kind, span(node));
                b
            }
            None => Builder::new(key.clone(), kind, span(node)),
        };
        let mut f = Fn {
            shared,
            b,
            cur: BlockId::ENTRY,
            node,
            path,
            slots: HashMap::new(),
            captures: Vec::new(),
            this: None,
            class: this_class(node),
            breakables: Vec::new(),
            cleanups: Vec::new(),
            yields: Vec::new(),
            handler: None,
            lambdas: 0,
            classes: 0,
            depth: 0,
            budget: tokens.saturating_mul(BUDGET_PER_TOKEN).max(64),
            floating: false,
        };
        f.cur = f.b.entry();
        f.b.reserve(tokens / 2, tokens / 16);
        if !node.tree().errors().is_empty()
            && node.descendants().any(|n| n.kind() == tx0_syntax::SyntaxKind::ERROR)
        {
            f.b.set_flag(BodyFlags::SYNTAX_ERRORS);
            f.b.set_flag(BodyFlags::OPAQUE);
        }
        f.signature(kind);
        if node.kind() == LAMBDA_EXPR {
            match node.children().last() {
                Some(block) if block.kind() == BLOCK => f.statements(block),
                Some(expr) if expr.kind() != PARAM && expr.kind() != PARAM_LIST => {
                    let value = f.expr(expr);
                    f.terminate(Terminator::Return(vec![value]), span(expr));
                    f.dead();
                }
                _ => {}
            }
        } else if let Some(block) = node.child(BLOCK) {
            f.statements(block);
        }
        let end = Span::new(node.text_range().end, node.text_range().end);
        if node.kind() == COMPACT_CONSTRUCTOR_DECL {
            f.record_fields(end);
        }
        f.terminate(Terminator::Return(Vec::new()), end);
        let Fn { shared, mut b, captures, .. } = f;
        let body = if let Ok(body) = b.build() {
            body
        } else {
            b.reset(key, kind, span(node));
            b.set_flag(BodyFlags::OPAQUE);
            b.terminate(b.entry(), Terminator::Unreachable, span(node));
            b.build().unwrap_or_else(|_| unreachable!("a single terminated block"))
        };
        shared.builders.push(b);
        (body, captures)
    }

    // Blocks and variables.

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

    fn branch(&mut self, cond: ValueId, then: BlockId, otherwise: BlockId, at: Span) {
        self.terminate(Terminator::Branch { cond, then: Edge::to(then), else_: Edge::to(otherwise) }, at);
    }

    /// Continues in `block`, sealing it: every jump to it is already made.
    fn enter(&mut self, block: BlockId) {
        self.b.seal(block);
        self.cur = block;
    }

    fn opaque(&mut self, what: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.set_flag(BodyFlags::OPAQUE);
        let sym = self.b.intern(what);
        self.b.op(self.cur, OpKind::Opaque(sym), args, at)
    }

    fn constant(&mut self, value: Constant, at: Span) -> ValueId {
        self.b.constant(self.cur, value, at)
    }

    fn intrinsic(&mut self, name: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.intrinsic(self.cur, name, args, at)
    }

    fn effect(&mut self, name: &str, args: Vec<ValueId>, at: Span) {
        let name = self.b.intern(name);
        self.b.effect(self.cur, Inst::Intrinsic { dst: None, name, args }, at);
    }

    fn token_name(&self, token: TokenId) -> String {
        String::from_utf8_lossy(self.node.tree().token(token).text()).into_owned()
    }

    fn declare(&mut self, token: TokenId, value: ValueId) {
        let var = if let Some(var) = self.slots.get(&token) {
            *var
        } else {
            let name = self.token_name(token);
            let var = self.b.new_var(&name);
            self.slots.insert(token, var);
            var
        };
        self.b.write_var(var, self.cur, value);
    }

    /// The variable of a local, adding a capture if it belongs to an enclosing body.
    fn slot(&mut self, token: TokenId) -> Var {
        if let Some(var) = self.slots.get(&token) {
            return *var;
        }
        let name = self.token_name(token);
        let var = self.b.new_var(&name);
        if !self.node.token_ids().contains(&token.0) {
            let value = self.b.add_capture(&name, false, Span::default());
            self.b.write_var(var, BlockId::ENTRY, value);
            self.captures.push(token);
        }
        self.slots.insert(token, var);
        var
    }

    fn read_local(&mut self, token: TokenId) -> ValueId {
        let var = self.slot(token);
        self.b.read_var(var, self.cur)
    }

    fn assign_local(&mut self, token: TokenId, value: ValueId) {
        let var = self.slot(token);
        self.b.write_var(var, self.cur, value);
    }

    /// A compact constructor ends by assigning its parameters to the record's fields.
    fn record_fields(&mut self, at: Span) {
        let (Some(this), Some(record)) = (self.this, self.node.parent().and_then(SyntaxNode::parent)) else {
            return;
        };
        let names: Vec<TokenId> = record
            .child(RECORD_HEADER)
            .into_iter()
            .flat_map(SyntaxNode::children)
            .filter_map(|c| c.child(NAME).and_then(SyntaxNode::first_token))
            .map(tx0_syntax::SyntaxToken::id)
            .collect();
        for token in names {
            if !self.slots.contains_key(&token) {
                continue;
            }
            let value = self.read_local(token);
            let field = self.b.intern(&self.token_name(token));
            self.b.store(self.cur, Place::Field { base: this, field }, value, at);
        }
    }

    // Signatures.

    fn signature(&mut self, kind: BodyKind) {
        let node = self.node;
        let at = span(node);
        if kind == BodyKind::Method {
            self.this = Some(self.b.add_param("this", ParamKind::Receiver, at));
        }
        let params: Vec<SyntaxNode<'a>> = match node.kind() {
            k if k == COMPACT_CONSTRUCTOR_DECL => node
                .parent()
                .and_then(SyntaxNode::parent)
                .and_then(|r| r.child(RECORD_HEADER))
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|c| c.kind() == RECORD_COMPONENT)
                .collect(),
            k if k == LAMBDA_EXPR => match node.first_child() {
                Some(p) if p.kind() == PARAM => vec![p],
                Some(list) if list.kind() == PARAM_LIST => {
                    list.children().filter(|c| c.kind() == PARAM).collect()
                }
                _ => Vec::new(),
            },
            _ => node
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|c| c.kind() == PARAM)
                .collect(),
        };
        for param in params {
            let rest = param.child_token(DOT3).is_some();
            let kind = if rest { ParamKind::Rest } else { ParamKind::Positional };
            let Some(name) = param.child(NAME).and_then(SyntaxNode::first_token) else {
                self.b.add_param("_", kind, span(param));
                continue;
            };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let value = self.b.add_param(&text, kind, span(param));
            if text != "_" {
                self.declare(name.id(), value);
            }
        }
    }
}

// Statements.
impl<'a> Fn<'a, '_, '_> {
    fn statements(&mut self, block: SyntaxNode<'a>) {
        for stmt in block.children() {
            self.statement(stmt, None);
        }
    }

    fn statement(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        if self.depth >= MAX_DEPTH || self.budget == 0 {
            self.reads(stmt);
            return;
        }
        self.budget -= 1;
        self.depth += 1;
        self.statement_inner(stmt, label);
        self.depth -= 1;
    }

    fn statement_inner(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        let at = span(stmt);
        let kind = stmt.kind();
        match kind {
            k if k == BLOCK => self.labeled(label, at, |f| f.statements(stmt)),
            k if k == EMPTY_STMT => {}
            k if k == EXPR_STMT => {
                if let Some(expr) = stmt.first_child() {
                    self.expr(expr);
                }
            }
            k if k == LOCAL_VAR_DECL => self.local_var_decl(stmt),
            k if k == IF_STMT => self.labeled(label, at, |f| f.if_stmt(stmt)),
            k if k == WHILE_STMT => self.while_stmt(stmt, label),
            k if k == DO_STMT => self.do_stmt(stmt, label),
            k if k == FOR_STMT => self.for_stmt(stmt, label),
            k if k == FOREACH_STMT => self.foreach_stmt(stmt, label),
            k if k == LABELED_STMT => {
                let name = stmt.child(NAME).map(SyntaxNode::text);
                if let Some(inner) = stmt.children().find(|c| c.kind() != NAME) {
                    self.statement(inner, name);
                }
            }
            k if k == BREAK_STMT || k == CONTINUE_STMT => self.break_continue(stmt, k == BREAK_STMT),
            k if k == RETURN_STMT => {
                let value = stmt.first_child().map(|e| self.expr(e));
                self.run_cleanups(0);
                self.terminate(Terminator::Return(value.into_iter().collect()), at);
                self.dead();
            }
            k if k == THROW_STMT => {
                let value = match stmt.first_child() {
                    Some(e) => self.expr(e),
                    None => self.reads(stmt),
                };
                self.throw(value, at);
            }
            k if k == YIELD_STMT => {
                let value = match stmt.first_child() {
                    Some(e) => self.expr(e),
                    None => self.reads(stmt),
                };
                match self.yields.last().copied() {
                    Some(target) => {
                        self.b.write_var(target.result, self.cur, value);
                        self.run_cleanups(target.cleanups);
                        self.jump(target.exit, at);
                        self.dead();
                    }
                    None => {
                        self.opaque("yield", vec![value], at);
                    }
                }
            }
            k if k == ASSERT_STMT => self.assert_stmt(stmt),
            k if k == SWITCH_STMT => self.switch(stmt, label, None),
            k if k == SYNCHRONIZED_STMT => self.labeled(label, at, |f| {
                let monitor = match stmt.children().find(|c| c.kind() != BLOCK) {
                    Some(e) => f.expr(e),
                    None => f.constant(Constant::Zero, at),
                };
                f.effect("java.monitorenter", vec![monitor], at);
                if let Some(block) = stmt.child(BLOCK) {
                    f.statements(block);
                }
                f.effect("java.monitorexit", vec![monitor], at);
            }),
            k if k == TRY_STMT => self.labeled(label, at, |f| f.try_stmt(stmt)),
            k if [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL].contains(&k) => self.local_class(stmt),
            _ => {
                self.reads(stmt);
            }
        }
    }

    /// Lowers a statement that a label may name, so that `break` with the label leaves it.
    fn labeled(&mut self, label: Option<&'a [u8]>, at: Span, lower: impl FnOnce(&mut Self)) {
        let Some(label) = label else {
            lower(self);
            return;
        };
        let exit = self.b.new_block(at);
        let cleanups = self.cleanups.len();
        self.breakables.push(Breakable {
            kind: Jump::Labeled,
            label: Some(label),
            exit,
            next: None,
            cleanups,
        });
        lower(self);
        self.breakables.pop();
        self.jump(exit, at);
        self.enter(exit);
    }

    fn local_var_decl(&mut self, decl: SyntaxNode<'a>) {
        for declarator in decl.children().filter(|d| d.kind() == DECLARATOR) {
            let Some(name) = declarator.child(NAME).and_then(SyntaxNode::first_token) else { continue };
            let init = declarator.children().last().filter(|c| c.kind() != NAME && c.kind() != DIMS);
            if let Some(init) = init {
                let saved = self.floating;
                self.floating = is_floating(crate::scope::type_child(decl));
                let value = self.initializer(init);
                self.floating = saved;
                if name.text() != b"_" {
                    self.declare(name.id(), value);
                }
            } else {
                // Declared without a value: the variable exists, but reading it before an
                // assignment gives the undefined value.
                self.slot(name.id());
            }
        }
    }

    /// An initializer of a variable: an expression or an array initializer.
    fn initializer(&mut self, init: SyntaxNode<'a>) -> ValueId {
        if init.kind() == ARRAY_INIT { self.array_init(init, None) } else { self.expr(init) }
    }

    /// Leaves the body with an exception, or continues at the handler of an enclosing `try`.
    fn throw(&mut self, value: ValueId, at: Span) {
        match self.handler {
            Some(handler) => self.terminate(Terminator::Goto(Edge { block: handler, args: vec![value] }), at),
            None => self.terminate(Terminator::Throw(value), at),
        }
        self.dead();
    }

    /// Runs the cleanups above the given depth, innermost first, as a jump out of them does.
    fn run_cleanups(&mut self, depth: usize) {
        if self.cleanups.len() <= depth {
            return;
        }
        let saved = self.cleanups.clone();
        let saved_handler = self.handler;
        for i in (depth..saved.len()).rev() {
            self.cleanups.truncate(i);
            self.cleanup(&saved[i]);
        }
        self.cleanups = saved;
        self.handler = saved_handler;
    }

    fn cleanup(&mut self, cleanup: &Cleanup<'a>) {
        match cleanup {
            Cleanup::Finally { block, handler } => {
                self.handler = *handler;
                self.statements(*block);
            }
            Cleanup::Close { resources, handler, at } => {
                self.handler = *handler;
                let close = self.b.intern("close");
                for &resource in resources.iter().rev() {
                    let unwind = self.handler.map(Edge::to);
                    let callee = Callee::Virtual { receiver: resource, selector: close };
                    let (next, _) = self.b.call(self.cur, callee, Vec::new(), 1, unwind, *at);
                    self.cur = next;
                }
            }
        }
    }

    fn break_continue(&mut self, stmt: SyntaxNode<'a>, is_break: bool) {
        let at = span(stmt);
        let label =
            stmt.child_tokens().find(|t| NAME_TOKENS.contains(t.kind())).map(tx0_syntax::SyntaxToken::text);
        let target = self.breakables.iter().rev().find(|b| match label {
            Some(label) => b.label == Some(label) && (is_break || b.kind == Jump::Loop),
            None if is_break => b.kind != Jump::Labeled,
            None => b.kind == Jump::Loop,
        });
        let Some(&target) = target else {
            self.opaque("branch", Vec::new(), at);
            return;
        };
        let block = if is_break { Some(target.exit) } else { target.next };
        let Some(block) = block else {
            self.opaque("branch", Vec::new(), at);
            return;
        };
        self.run_cleanups(target.cleanups);
        self.jump(block, at);
        self.dead();
    }

    fn if_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut children = stmt.children();
        let (Some(condition), Some(then_stmt)) = (children.next(), children.next()) else {
            self.reads(stmt);
            return;
        };
        let otherwise_stmt = children.next();
        let then = self.b.new_block(span(then_stmt));
        let join = self.b.new_block(at);
        let otherwise = otherwise_stmt.map(|o| self.b.new_block(span(o)));
        self.cond(condition, then, otherwise.unwrap_or(join));
        self.enter(then);
        self.statement(then_stmt, None);
        self.jump(join, at);
        if let (Some(block), Some(node)) = (otherwise, otherwise_stmt) {
            self.enter(block);
            self.statement(node, None);
            self.jump(join, at);
        }
        self.enter(join);
    }

    /// Lowers a loop body with `break` leaving to `exit` and `continue` going to `next`.
    fn loop_body(
        &mut self,
        body: Option<SyntaxNode<'a>>,
        label: Option<&'a [u8]>,
        exit: BlockId,
        next: BlockId,
    ) {
        let cleanups = self.cleanups.len();
        self.breakables.push(Breakable { kind: Jump::Loop, label, exit, next: Some(next), cleanups });
        if let Some(body) = body {
            self.statement(body, None);
        }
        self.breakables.pop();
    }

    fn while_stmt(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        let at = span(stmt);
        let mut children = stmt.children();
        let (condition, body) = (children.next(), children.next());
        let (head, start, exit) = (self.b.new_block(at), self.b.new_block(at), self.b.new_block(at));
        self.jump(head, at);
        self.cur = head;
        match condition {
            Some(c) => self.cond(c, start, exit),
            None => self.jump(start, at),
        }
        self.enter(start);
        self.loop_body(body, label, exit, head);
        self.jump(head, at);
        self.b.seal(head);
        self.enter(exit);
    }

    fn do_stmt(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        let at = span(stmt);
        let mut children = stmt.children();
        let (body, condition) = (children.next(), children.next());
        let (start, next, exit) = (self.b.new_block(at), self.b.new_block(at), self.b.new_block(at));
        self.jump(start, at);
        self.cur = start;
        self.loop_body(body, label, exit, next);
        self.jump(next, at);
        self.enter(next);
        match condition {
            Some(c) => self.cond(c, start, exit),
            None => self.jump(start, at),
        }
        self.b.seal(start);
        self.enter(exit);
    }

    fn for_stmt(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        let at = span(stmt);
        let (mut init, mut condition, mut update, mut body) = (None, None, None, None);
        let mut semicolons = 0;
        let mut closed = false;
        for element in stmt.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON && !closed => semicolons += 1,
                Element::Token(t) if t.kind() == R_PAREN => closed = true,
                Element::Node(n) if closed => body = Some(n),
                Element::Node(n) if n.kind() == FOR_INIT => init = Some(n),
                Element::Node(n) if n.kind() == FOR_UPDATE => update = Some(n),
                Element::Node(n) if semicolons == 1 => condition = Some(n),
                _ => {}
            }
        }
        if let Some(init) = init {
            for part in init.children() {
                if part.kind() == LOCAL_VAR_DECL {
                    self.local_var_decl(part);
                } else {
                    self.expr(part);
                }
            }
        }
        let (head, start) = (self.b.new_block(at), self.b.new_block(at));
        let (next, exit) = (self.b.new_block(at), self.b.new_block(at));
        self.jump(head, at);
        self.cur = head;
        match condition {
            Some(c) => self.cond(c, start, exit),
            None => self.jump(start, at),
        }
        self.enter(start);
        self.loop_body(body, label, exit, next);
        self.jump(next, at);
        self.enter(next);
        if let Some(update) = update {
            for part in update.children() {
                self.expr(part);
            }
        }
        self.jump(head, at);
        self.b.seal(head);
        self.enter(exit);
    }

    fn foreach_stmt(&mut self, stmt: SyntaxNode<'a>, label: Option<&'a [u8]>) {
        let at = span(stmt);
        let mut children = stmt.children();
        let (decl, over, body) = (children.next(), children.next(), children.next());
        let Some(over) = over else {
            self.reads(stmt);
            return;
        };
        let collection = self.expr(over);
        let iterator = self.intrinsic("java.iterator", vec![collection], span(over));
        let (head, start, exit) = (self.b.new_block(at), self.b.new_block(at), self.b.new_block(at));
        self.jump(head, at);
        self.cur = head;
        let more = self.intrinsic("java.has_next", vec![iterator], at);
        self.branch(more, start, exit, at);
        self.enter(start);
        let element = self.intrinsic("java.next", vec![iterator], decl.map_or(at, span));
        let name = decl
            .and_then(|d| d.child(DECLARATOR))
            .and_then(|d| d.child(NAME))
            .and_then(SyntaxNode::first_token);
        if let Some(name) = name.filter(|n| n.text() != b"_") {
            self.declare(name.id(), element);
        }
        self.loop_body(body, label, exit, head);
        self.jump(head, at);
        self.b.seal(head);
        self.enter(exit);
    }

    fn assert_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut children = stmt.children();
        let Some(condition) = children.next() else { return };
        let message = children.next();
        // `assert false` marks code thought unreachable; with assertions off it runs on.
        let literal_false = unparen(condition).kind() == LITERAL
            && unparen(condition).first_token().is_some_and(|t| t.kind() == FALSE_KW);
        if literal_false {
            if let Some(m) = message {
                self.expr(m);
            }
            return;
        }
        let (pass, fail) = (self.b.new_block(at), self.b.new_block(at));
        self.cond(condition, pass, fail);
        self.enter(fail);
        let args = message.map(|m| self.expr(m)).into_iter().collect();
        let error = self.intrinsic("java.assertion_error", args, at);
        self.throw(error, at);
        self.enter(pass);
    }

    /// A class declared among statements: its bodies are lowered on their own, and here it
    /// reads the variables they capture.
    fn local_class(&mut self, decl: SyntaxNode<'a>) {
        if self.shared.nested >= MAX_NESTED {
            return;
        }
        self.classes += 1;
        let name = crate::decl::name_text(decl);
        let path = format!("{}.{}{name}", self.path, self.classes);
        let mut captured = Vec::new();
        self.shared.nested += 1;
        for body in decl.children().filter(|c| c.kind() == CLASS_BODY || c.kind() == ENUM_BODY) {
            members(&mut *self.shared, body, &path, &mut captured);
        }
        self.shared.nested -= 1;
        self.read_captures(captured, decl, span(decl));
    }

    /// Reads the variables that the bodies of a class capture, where the class is declared.
    /// A name in a class that extends another may stand for an inherited field, so name
    /// resolution leaves it open; a variable of this body with that name may be what it
    /// reads, and counts as read too.
    fn read_captures(&mut self, mut captured: Vec<TokenId>, class: SyntaxNode<'a>, at: Span) {
        let tree = self.node.tree();
        let mut open: Vec<&[u8]> = class
            .descendants()
            .filter(|n| n.kind() == NAME_REF && matches!(self.shared.scopes.resolve(*n), Target::Unknown))
            .map(SyntaxNode::text)
            .collect();
        if !open.is_empty() {
            open.sort_unstable();
            open.dedup();
            captured.extend(
                self.slots.keys().copied().filter(|t| open.binary_search(&tree.token(*t).text()).is_ok()),
            );
        }
        captured.sort_unstable();
        captured.dedup();
        if captured.is_empty() {
            return;
        }
        let values: Vec<ValueId> = captured.into_iter().map(|t| self.read_local(t)).collect();
        self.effect("java.capture", values, at);
    }
}

// Exceptions.
impl<'a> Fn<'a, '_, '_> {
    fn try_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let Some(block) = stmt.child(BLOCK) else {
            self.reads(stmt);
            return;
        };
        let catches: Vec<SyntaxNode<'a>> = stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
        let finally = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK));
        let resources: Vec<SyntaxNode<'a>> = stmt
            .child(RESOURCE_SPEC)
            .map(|s| s.children().filter(|c| c.kind() == RESOURCE).collect())
            .unwrap_or_default();
        let outer = self.handler;
        let exit = self.b.new_block(at);

        // An exception in the resources, the block or a catch clause runs the finally
        // block and is thrown again.
        let finally_handler = finally.map(|block| {
            let (handler, thrown) = self.b.new_handler_block(span(block));
            self.cleanups.push(Cleanup::Finally { block, handler: outer });
            self.handler = Some(handler);
            (handler, thrown, block)
        });
        let around_catches = self.handler;
        let catch_handler = (!catches.is_empty()).then(|| {
            let (handler, thrown) = self.b.new_handler_block(at);
            self.handler = Some(handler);
            (handler, thrown)
        });
        // Each resource, once open, is closed when control leaves, the later ones first:
        // an exception while opening the next one closes those opened before it.
        let mut opened: Vec<(BlockId, ValueId, Option<BlockId>)> = Vec::new();
        for resource in &resources {
            let value = match resource.children().last() {
                Some(init) if resource.child(NAME).is_some() => {
                    let value = self.expr(init);
                    if let Some(name) = resource.child(NAME).and_then(SyntaxNode::first_token) {
                        self.declare(name.id(), value);
                    }
                    value
                }
                Some(expr) => self.expr(expr),
                None => self.reads(*resource),
            };
            let around = self.handler;
            let (handler, thrown) = self.b.new_handler_block(at);
            self.cleanups.push(Cleanup::Close { resources: vec![value], handler: around, at });
            self.handler = Some(handler);
            opened.push((handler, thrown, around));
        }

        self.statements(block);

        while let Some((handler, thrown, around)) = opened.pop() {
            let cleanup = self.cleanups.pop().unwrap_or_else(|| unreachable!("pushed above"));
            self.handler = around;
            self.cleanup(&cleanup);
            let after = self.b.new_block(at);
            self.jump(after, at);
            self.enter(handler);
            self.cleanup(&cleanup);
            self.throw(thrown, at);
            self.enter(after);
            self.handler = around;
        }
        let normal = self.b.new_block(at);
        self.jump(normal, at);
        if let Some((handler, thrown)) = catch_handler {
            self.handler = around_catches;
            self.enter(handler);
            self.catch_dispatch(&catches, thrown, normal);
        }
        self.handler = outer;
        self.enter(normal);
        if let Some((handler, thrown, block)) = finally_handler {
            self.cleanups.pop();
            self.statements(block);
            self.jump(exit, at);
            self.enter(handler);
            self.statements(block);
            self.throw(thrown, at);
        } else {
            self.jump(exit, at);
        }
        self.enter(exit);
    }

    /// Chooses the `catch` clause for the exception `thrown` by its type, in order, and
    /// passes it on when none matches. Each clause continues at `normal`.
    fn catch_dispatch(&mut self, catches: &[SyntaxNode<'a>], thrown: ValueId, normal: BlockId) {
        let mut bodies = Vec::new();
        let mut caught_all = false;
        for clause in catches {
            let body = self.b.new_block(span(*clause));
            bodies.push(body);
            let ty = clause.child(PARAM).and_then(crate::scope::type_child);
            let alternatives: Vec<SyntaxNode<'a>> = match ty {
                Some(t) if t.kind() == UNION_TYPE => t.children().collect(),
                Some(t) => vec![t],
                None => Vec::new(),
            };
            for alternative in alternatives {
                let name = text(alternative);
                if name == "Throwable" || name == "java.lang.Throwable" {
                    caught_all = true;
                    self.jump(body, span(alternative));
                    break;
                }
                let next = self.b.new_block(span(alternative));
                let sym = self.b.intern(&name);
                let test = self.b.op(self.cur, OpKind::TypeIs(sym), vec![thrown], span(alternative));
                self.branch(test, body, next, span(alternative));
                self.enter(next);
            }
            if caught_all {
                break;
            }
        }
        if caught_all {
            self.dead();
        } else {
            self.throw(thrown, span(catches[0]));
        }
        for (clause, body) in catches.iter().zip(bodies) {
            self.enter(body);
            let at = span(*clause);
            if let Some(name) =
                clause.child(PARAM).and_then(|p| p.child(NAME)).and_then(SyntaxNode::first_token)
            {
                self.declare(name.id(), thrown);
            }
            if let Some(block) = clause.child(BLOCK) {
                self.statements(block);
            }
            self.jump(normal, at);
        }
        self.dead();
    }
}

// Switches.
impl<'a> Fn<'a, '_, '_> {
    /// A `switch` statement, or a `switch` expression when `result` is the variable that
    /// receives its value.
    fn switch(&mut self, node: SyntaxNode<'a>, label: Option<&'a [u8]>, result: Option<Var>) {
        let at = span(node);
        let selector_node = node.children().find(|c| c.kind() != SWITCH_BLOCK);
        let selector = match selector_node {
            Some(s) => self.expr(s),
            None => self.reads(node),
        };
        let entries: Vec<SyntaxNode<'a>> = node
            .child(SWITCH_BLOCK)
            .map(|b| b.children().filter(|c| c.kind() == SWITCH_GROUP || c.kind() == SWITCH_RULE).collect())
            .unwrap_or_default();
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = entries.iter().map(|&e| self.b.new_block(span(e))).collect();
        let mut default = None;
        for (i, entry) in entries.iter().enumerate() {
            let Some(label) = entry.child(SWITCH_LABEL) else { continue };
            if label.child_token(DEFAULT_KW).is_some() && label.children().next().is_none() {
                default = Some(bodies[i]);
                continue;
            }
            let guard = label.child(GUARD).and_then(SyntaxNode::first_child);
            // With a guard, the pattern's test leads to the guard, which leads to the body.
            let target = if guard.is_some() { self.b.new_block(span(label)) } else { bodies[i] };
            for item in label.children().filter(|c| c.kind() != GUARD) {
                let next = self.b.new_block(span(item));
                self.case_item(item, selector, target, next);
                self.enter(next);
            }
            if label.child_token(DEFAULT_KW).is_some() {
                default = Some(target);
            }
            if let Some(guard) = guard {
                let next = self.b.new_block(span(label));
                self.jump(next, span(label));
                self.enter(target);
                self.cond(guard, bodies[i], next);
                self.enter(next);
            }
        }
        match default {
            Some(block) => self.jump(block, at),
            None if result.is_some() => {
                // A switch expression covers every case; reaching here is an error.
                let error = self.intrinsic("java.match_error", vec![selector], at);
                self.throw(error, at);
            }
            None => self.jump(exit, at),
        }
        let cleanups = self.cleanups.len();
        if result.is_none() {
            self.breakables.push(Breakable { kind: Jump::Switch, label, exit, next: None, cleanups });
        }
        if let Some(result) = result {
            self.yields.push(Yield { result, exit, cleanups });
        }
        for (i, entry) in entries.iter().enumerate() {
            self.enter(bodies[i]);
            if entry.kind() == SWITCH_RULE {
                let Some(body) = entry.children().find(|c| c.kind() != SWITCH_LABEL) else {
                    self.jump(exit, span(*entry));
                    continue;
                };
                match (body.kind(), result) {
                    (k, Some(result)) if k == EXPR_STMT => {
                        let value = match body.first_child() {
                            Some(e) => self.expr(e),
                            None => self.reads(body),
                        };
                        self.b.write_var(result, self.cur, value);
                    }
                    _ => self.statement(body, None),
                }
                self.jump(exit, span(*entry));
            } else {
                for stmt in entry.children().filter(|c| c.kind() != SWITCH_LABEL) {
                    self.statement(stmt, None);
                }
                // A group falls through to the next one.
                let next = bodies.get(i + 1).copied().unwrap_or(exit);
                self.jump(next, span(*entry));
            }
        }
        if result.is_some() {
            self.yields.pop();
        } else {
            self.breakables.pop();
        }
        self.enter(exit);
    }

    /// Tests one item of a case label: a constant, `null`, `default` or a pattern.
    fn case_item(&mut self, item: SyntaxNode<'a>, selector: ValueId, then: BlockId, otherwise: BlockId) {
        let at = span(item);
        let kind = item.kind();
        if kind == TYPE_PATTERN || kind == RECORD_PATTERN || kind == UNNAMED_PATTERN {
            self.pattern_test(item, selector, then, otherwise);
            return;
        }
        if item.kind() == NAME_REF && matches!(self.shared.scopes.resolve(item), Target::Unknown) {
            // An enum constant: its value is not known here.
            let constant = self.intrinsic("java.case", Vec::new(), at);
            let equal = self.b.op(self.cur, OpKind::Eq, vec![selector, constant], at);
            self.branch(equal, then, otherwise, at);
            return;
        }
        let value = self.expr(item);
        let equal = self.b.op(self.cur, OpKind::Eq, vec![selector, value], at);
        self.branch(equal, then, otherwise, at);
    }

    /// Tests a value against a pattern, binding its variables on the way to `then`.
    fn pattern_test(&mut self, pattern: SyntaxNode<'a>, value: ValueId, then: BlockId, otherwise: BlockId) {
        let at = span(pattern);
        if pattern.kind() == UNNAMED_PATTERN {
            self.jump(then, at);
            return;
        }
        let ty = crate::scope::type_child(pattern);
        let matched = self.b.new_block(at);
        self.type_test(value, ty, matched, otherwise, at);
        self.enter(matched);
        self.bind_pattern(pattern, value);
        self.jump(then, at);
    }

    /// Branches on whether `value` has the type `ty`. A value that has it is not null,
    /// which the lowering spells out as a test whose `null` side cannot be reached, so that
    /// the side where the type does not match learns nothing about `null`.
    fn type_test(
        &mut self,
        value: ValueId,
        ty: Option<SyntaxNode<'a>>,
        then: BlockId,
        otherwise: BlockId,
        at: Span,
    ) {
        let sym = self.b.intern(&ty.map_or_else(|| "type".to_owned(), text));
        let is = self.b.op(self.cur, OpKind::TypeIs(sym), vec![value], at);
        let (matched, impossible) = (self.b.new_block(at), self.b.new_block(at));
        self.branch(is, matched, otherwise, at);
        self.enter(matched);
        let null = self.constant(Constant::Null, at);
        let present = self.b.op(self.cur, OpKind::Ne, vec![value, null], at);
        self.branch(present, then, impossible, at);
        self.enter(impossible);
        self.terminate(Terminator::Unreachable, at);
        self.dead();
    }

    /// Binds the variables of a pattern that has matched `value`.
    fn bind_pattern(&mut self, pattern: SyntaxNode<'a>, value: ValueId) {
        let at = span(pattern);
        if pattern.kind() == TYPE_PATTERN {
            if let Some(name) = pattern.child(NAME).and_then(SyntaxNode::first_token)
                && name.text() != b"_"
            {
                let bound = self.intrinsic("java.pattern", vec![value], at);
                self.declare(name.id(), bound);
            }
        } else if pattern.kind() == RECORD_PATTERN {
            let components =
                pattern.children().filter(|c| [TYPE_PATTERN, RECORD_PATTERN].contains(&c.kind()));
            for component in components {
                let part = self.intrinsic("java.component", vec![value], span(component));
                self.bind_pattern(component, part);
            }
        }
    }
}

// Expressions.
impl<'a> Fn<'a, '_, '_> {
    /// An opaque value that reads the local variables named inside `node`.
    fn reads(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let mut args = Vec::new();
        for name in node.descendants().filter(|n| n.kind() == NAME_REF) {
            if let Target::Variable(v) = self.shared.scopes.resolve(name)
                && is_local(v.kind)
            {
                args.push(self.read_local(v.name.id()));
            }
        }
        let what = self.node.tree().language().kind_name(node.kind());
        self.opaque(what, args, at)
    }

    fn expr(&mut self, node: SyntaxNode<'a>) -> ValueId {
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
            k if k == NAME_REF => self.name(node),
            k if k == LITERAL => self.literal(node),
            k if k == PAREN_EXPR => match node.first_child() {
                Some(inner) => self.expr(inner),
                None => self.reads(node),
            },
            k if k == THIS_EXPR => self.this(node),
            k if k == FIELD_ACCESS => self.field_access(node),
            k if k == ARRAY_ACCESS => {
                let mut parts = node.children();
                let (Some(array), Some(index)) = (parts.next(), parts.next()) else {
                    return self.reads(node);
                };
                let base = self.expr(array);
                let key = self.expr(index);
                self.b.load(self.cur, Place::Index { base, key: Some(key) }, at)
            }
            k if k == METHOD_CALL => self.call(node),
            k if k == NEW_EXPR => self.new_expr(node),
            k if k == NEW_ARRAY_EXPR => {
                let ty = node
                    .children()
                    .find(|c| c.kind() != DIM_EXPR && c.kind() != ARRAY_INIT && c.kind() != DIMS);
                let sizes: Vec<ValueId> = node
                    .children()
                    .filter(|c| c.kind() == DIM_EXPR)
                    .filter_map(SyntaxNode::first_child)
                    .map(|e| self.expr(e))
                    .collect();
                if let Some(init) = node.child(ARRAY_INIT) {
                    self.array_init(init, ty)
                } else {
                    let sym = ty.map(|t| self.b.intern(&text(t)));
                    let array = self.b.alloc(self.cur, sym, at);
                    let mut args = vec![array];
                    args.extend(sizes);
                    self.effect("java.array_size", args, at);
                    array
                }
            }
            k if k == ARRAY_INIT => self.array_init(node, None),
            k if k == ASSIGN_EXPR => self.assign(node),
            k if k == PREFIX_EXPR || k == POSTFIX_EXPR => self.unary(node),
            k if k == BINARY_EXPR => self.binary(node),
            k if k == CONDITIONAL_EXPR => self.conditional(node),
            k if k == INSTANCEOF_EXPR => {
                let Some(operand) = node.first_child() else { return self.reads(node) };
                let value = self.expr(operand);
                let pattern = node.children().nth(1);
                let ty = match pattern {
                    Some(p) if p.kind() == TYPE_PATTERN || p.kind() == RECORD_PATTERN => {
                        crate::scope::type_child(p)
                    }
                    other => other,
                };
                let sym = self.b.intern(&ty.map_or_else(|| "type".to_owned(), text));
                let is = self.b.op(self.cur, OpKind::TypeIs(sym), vec![value], at);
                if let Some(p) = pattern.filter(|p| p.kind() == TYPE_PATTERN || p.kind() == RECORD_PATTERN) {
                    self.bind_pattern(p, value);
                }
                is
            }
            k if k == CAST_EXPR => {
                let ty = node.children().next();
                let Some(operand) = node.children().nth(1) else { return self.reads(node) };
                let value = self.expr(operand);
                let name = ty.map_or_else(|| "type".to_owned(), text);
                let sym = self.b.intern(&name);
                let primitive = ty.is_some_and(|t| t.kind() == PRIMITIVE_TYPE);
                let op = if primitive { OpKind::Convert(sym) } else { OpKind::TypeAssert(sym) };
                self.b.op(self.cur, op, vec![value], at)
            }
            k if k == LAMBDA_EXPR => self.lambda(node),
            k if k == METHOD_REF => {
                let receiver = node.first_child().filter(|r| {
                    ![ARRAY_TYPE, CLASS_TYPE, PRIMITIVE_TYPE].contains(&r.kind()) && !self.names_type(*r)
                });
                let args = receiver.map(|r| self.expr(r)).into_iter().collect();
                self.intrinsic("java.method_ref", args, at)
            }
            k if k == CLASS_LITERAL => self.intrinsic("java.class", Vec::new(), at),
            k if k == SWITCH_EXPR => {
                let result = self.b.new_var("switch");
                self.switch(node, None, Some(result));
                self.b.read_var(result, self.cur)
            }
            k if k == SUPER_EXPR => self.this(node),
            _ => self.reads(node),
        }
    }

    fn this(&mut self, node: SyntaxNode<'a>) -> ValueId {
        match self.this {
            Some(this) if node.first_child().is_none() => this,
            _ => self.intrinsic("java.this", Vec::new(), span(node)),
        }
    }

    /// The receiver for a member of `owner`: `this` if it is the class of this body, or
    /// an object this body cannot name otherwise.
    fn receiver_for(&mut self, owner: Option<SyntaxNode<'a>>, at: Span) -> ValueId {
        match self.this {
            Some(this) if owner.is_some() && owner == self.class => this,
            _ => self.intrinsic("java.outer", Vec::new(), at),
        }
    }

    fn name(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        match self.place_of_name(node) {
            Lhs::Local(token) => self.read_local(token),
            Lhs::Place(place) => self.b.load(self.cur, place, at),
            Lhs::Opaque => self.reads(node),
        }
    }

    /// Where a simple name lives.
    fn place_of_name(&mut self, node: SyntaxNode<'a>) -> Lhs {
        let at = span(node);
        let name = String::from_utf8_lossy(node.text()).into_owned();
        match self.shared.scopes.resolve(node) {
            Target::Variable(v) if is_local(v.kind) => Lhs::Local(v.name.id()),
            Target::Variable(v) => {
                let in_interface = v.owner.is_some_and(|o| o.kind() == INTERFACE_DECL);
                if v.kind == VarKind::EnumConstant || v.has_modifier(STATIC_KW) || in_interface {
                    let owner_name = v.owner.map_or_else(String::new, |o| crate::decl::name_text(o));
                    Lhs::Place(Place::Global(self.b.intern(&join(&owner_name, &name))))
                } else {
                    let base = self.receiver_for(v.owner, at);
                    let field = self.b.intern(&name);
                    Lhs::Place(Place::Field { base, field })
                }
            }
            Target::Unknown => Lhs::Place(Place::Global(self.b.intern(&name))),
        }
    }

    /// Whether an expression names a type or package rather than a value, as `Math` in
    /// `Math.max(a, b)` or `java.util` in `java.util.List.of()`: a name that nothing in
    /// the file declares and that starts with an upper-case letter, or a qualified name
    /// whose parts are such names and lower-case package names.
    fn names_type(&self, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        if expr.kind() == NAME_REF {
            return matches!(self.shared.scopes.resolve(expr), Target::Unknown)
                && expr.text().first().is_some_and(u8::is_ascii_uppercase);
        }
        if expr.kind() == FIELD_ACCESS {
            let mut root = expr;
            while root.kind() == FIELD_ACCESS {
                match root.first_child() {
                    Some(inner) => root = inner,
                    None => return false,
                }
            }
            let last = expr.last_token().map(tx0_syntax::SyntaxToken::text).unwrap_or_default();
            return root.kind() == NAME_REF
                && matches!(self.shared.scopes.resolve(root), Target::Unknown)
                && last.first().is_some_and(u8::is_ascii_uppercase);
        }
        false
    }

    fn field_access(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        match self.field_place(node) {
            Lhs::Place(place) => self.b.load(self.cur, place, at),
            Lhs::Local(token) => self.read_local(token),
            Lhs::Opaque => self.reads(node),
        }
    }

    /// The place of `expr.name`, with the object evaluated.
    fn field_place(&mut self, node: SyntaxNode<'a>) -> Lhs {
        let Some(name) = node.last_token().filter(|t| NAME_TOKENS.contains(t.kind())) else {
            return Lhs::Opaque;
        };
        let Some(object) = node.first_child() else { return Lhs::Opaque };
        let field = String::from_utf8_lossy(name.text()).into_owned();
        if self.names_type(object) {
            return Lhs::Place(Place::Global(self.b.intern(&format!("{}.{field}", text(object)))));
        }
        if object.kind() == THIS_EXPR
            && object.first_child().is_none()
            && let Some(v) = self.shared.scopes.this_field(node)
            && (v.has_modifier(STATIC_KW) || v.kind == VarKind::EnumConstant)
        {
            let owner = v.owner.map_or_else(String::new, |o| crate::decl::name_text(o));
            return Lhs::Place(Place::Global(self.b.intern(&join(&owner, &field))));
        }
        let base = self.expr(object);
        let field = self.b.intern(&field);
        Lhs::Place(Place::Field { base, field })
    }

    fn literal(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(token) = node.first_token() else { return self.reads(node) };
        let raw = token.text();
        let kind = token.kind();
        let constant = match kind {
            k if k == TRUE_KW => Constant::Bool(true),
            k if k == FALSE_KW => Constant::Bool(false),
            k if k == NULL_KW => Constant::Null,
            k if k == INT_LITERAL && !self.floating => match crate::syntax::int_literal(raw) {
                Some((value, _)) => Constant::Int(value),
                None => Constant::Number(String::from_utf8_lossy(raw).into()),
            },
            k if k == CHAR_LITERAL => match char_value(raw) {
                Some(value) => Constant::Int(value),
                None => Constant::Number(String::from_utf8_lossy(raw).into()),
            },
            k if k == STRING_LITERAL => match crate::rules::support::string_value(node) {
                Some(text) => Constant::Str(text.into_bytes().into()),
                None => Constant::Zero,
            },
            k if k == TEXT_BLOCK => Constant::Zero,
            _ => Constant::Number(String::from_utf8_lossy(raw).into()),
        };
        self.constant(constant, at)
    }

    /// The elements of an array initializer, stored into a fresh array.
    fn array_init(&mut self, init: SyntaxNode<'a>, ty: Option<SyntaxNode<'a>>) -> ValueId {
        let at = span(init);
        let sym = ty.map(|t| self.b.intern(&text(t)));
        let array = self.b.alloc(self.cur, sym, at);
        for (i, element) in init.children().enumerate() {
            let value = self.initializer(element);
            let key = self.constant(Constant::Int(i64::try_from(i).unwrap_or(i64::MAX)), span(element));
            self.b.store(self.cur, Place::Index { base: array, key: Some(key) }, value, span(element));
        }
        array
    }

    /// Where an assignment to `target` goes, with the operands of the place evaluated.
    fn lhs(&mut self, target: SyntaxNode<'a>) -> Lhs {
        let target = unparen(target);
        let kind = target.kind();
        if kind == NAME_REF {
            return self.place_of_name(target);
        }
        if kind == FIELD_ACCESS {
            return self.field_place(target);
        }
        if kind == ARRAY_ACCESS {
            let mut parts = target.children();
            let (Some(array), Some(index)) = (parts.next(), parts.next()) else { return Lhs::Opaque };
            let base = self.expr(array);
            let key = self.expr(index);
            return Lhs::Place(Place::Index { base, key: Some(key) });
        }
        self.reads(target);
        Lhs::Opaque
    }

    fn read_lhs(&mut self, lhs: Lhs, at: Span) -> ValueId {
        match lhs {
            Lhs::Local(token) => self.read_local(token),
            Lhs::Place(place) => self.b.load(self.cur, place, at),
            Lhs::Opaque => self.opaque("assignment", Vec::new(), at),
        }
    }

    fn write_lhs(&mut self, lhs: Lhs, value: ValueId, at: Span) {
        match lhs {
            Lhs::Local(token) => self.assign_local(token, value),
            Lhs::Place(place) => self.b.store(self.cur, place, value, at),
            Lhs::Opaque => self.b.set_flag(BodyFlags::OPAQUE),
        }
    }

    fn assign(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(op) = operation(node) else { return self.reads(node) };
        let lhs = self.lhs(op.left);
        let saved = self.floating;
        self.floating = self.floating_target(op.left);
        let value = self.assign_value(op, lhs, at);
        self.floating = saved;
        value
    }

    /// Whether an assignment target is a local variable of a floating-point type.
    fn floating_target(&self, target: SyntaxNode<'a>) -> bool {
        match self.shared.scopes.resolve(unparen(target)) {
            Target::Variable(v) => !v.array && is_floating(v.ty),
            Target::Unknown => false,
        }
    }

    fn assign_value(&mut self, op: crate::syntax::Operation<'a>, lhs: Lhs, at: Span) -> ValueId {
        if op.operator == "=" {
            let value = self.initializer(op.right);
            self.write_lhs(lhs, value, at);
            return value;
        }
        let current = self.read_lhs(lhs, at);
        let operand = self.expr(op.right);
        let value = match binary_op(op.operator.trim_end_matches('=')) {
            Some(Binary::Op(kind)) => self.b.op(self.cur, kind, vec![current, operand], at),
            Some(Binary::Intrinsic(name)) => self.intrinsic(name, vec![current, operand], at),
            None => self.opaque("assignment", vec![current, operand], at),
        };
        self.write_lhs(lhs, value, at);
        value
    }

    fn unary(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(operand) = node.first_child() else { return self.reads(node) };
        let Some(op) = node.child_tokens().find(|t| t.kind() != tx0_syntax::SyntaxKind::ERROR) else {
            return self.reads(node);
        };
        let step = match op.kind() {
            k if k == PLUS2 => Some(OpKind::Add),
            k if k == MINUS2 => Some(OpKind::Sub),
            _ => None,
        };
        if let Some(step) = step {
            let lhs = self.lhs(operand);
            let current = self.read_lhs(lhs, at);
            let one = self.constant(Constant::Int(1), at);
            let value = self.b.op(self.cur, step, vec![current, one], at);
            self.write_lhs(lhs, value, at);
            return if node.kind() == PREFIX_EXPR { value } else { current };
        }
        let value = self.expr(operand);
        match op.kind() {
            k if k == MINUS => self.b.op(self.cur, OpKind::Neg, vec![value], at),
            k if k == BANG => self.b.op(self.cur, OpKind::Not, vec![value], at),
            k if k == TILDE => self.b.op(self.cur, OpKind::BitNot, vec![value], at),
            k if k == PLUS => value,
            _ => self.opaque("unary", vec![value], at),
        }
    }

    fn binary(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(op) = operation(node) else { return self.reads(node) };
        if op.operator == "&&" || op.operator == "||" {
            return self.boolean(node);
        }
        let left = self.expr(op.left);
        let right = self.expr(op.right);
        match binary_op(op.operator) {
            Some(Binary::Op(kind)) => self.b.op(self.cur, kind, vec![left, right], at),
            Some(Binary::Intrinsic(name)) => self.intrinsic(name, vec![left, right], at),
            None => self.opaque("binary", vec![left, right], at),
        }
    }

    /// The value of `a && b` or `a || b`, through branches.
    fn boolean(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let var = self.b.new_var("cond");
        let (yes, no, join) = (self.b.new_block(at), self.b.new_block(at), self.b.new_block(at));
        self.cond(node, yes, no);
        for (block, value) in [(yes, true), (no, false)] {
            self.enter(block);
            let constant = self.constant(Constant::Bool(value), at);
            self.b.write_var(var, block, constant);
            self.jump(join, at);
        }
        self.enter(join);
        self.b.read_var(var, join)
    }

    fn conditional(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let mut parts = node.children();
        let (Some(condition), Some(then), Some(otherwise)) = (parts.next(), parts.next(), parts.next())
        else {
            return self.reads(node);
        };
        let var = self.b.new_var("cond");
        let (yes, no, join) =
            (self.b.new_block(span(then)), self.b.new_block(span(otherwise)), self.b.new_block(at));
        self.cond(condition, yes, no);
        for (block, expr) in [(yes, then), (no, otherwise)] {
            self.enter(block);
            let value = self.expr(expr);
            self.b.write_var(var, self.cur, value);
            self.jump(join, at);
        }
        self.enter(join);
        self.b.read_var(var, join)
    }

    /// Branches to `then` if `cond` holds and to `otherwise` if not, evaluating `&&`,
    /// `||`, `!` and `instanceof` by branching.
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
        self.branch(value, then, otherwise, at);
    }

    fn short_circuit(&mut self, cond: SyntaxNode<'a>, then: BlockId, otherwise: BlockId) -> bool {
        if let Some(op) = operation(cond).filter(|_| cond.kind() == BINARY_EXPR)
            && (op.operator == "&&" || op.operator == "||")
        {
            let middle = self.b.new_block(span(op.right));
            if op.operator == "&&" {
                self.cond(op.left, middle, otherwise);
            } else {
                self.cond(op.left, then, middle);
            }
            self.enter(middle);
            self.cond(op.right, then, otherwise);
            return true;
        }
        if crate::syntax::negates(cond) {
            let Some(operand) = cond.first_child() else { return false };
            self.cond(operand, otherwise, then);
            return true;
        }
        if cond.kind() == INSTANCEOF_EXPR {
            let Some(operand) = cond.first_child() else { return false };
            let value = self.expr(operand);
            match cond.children().nth(1) {
                Some(p) if p.kind() == TYPE_PATTERN || p.kind() == RECORD_PATTERN => {
                    self.pattern_test(p, value, then, otherwise);
                }
                ty => self.type_test(value, ty, then, otherwise, span(cond)),
            }
            return true;
        }
        false
    }

    /// A method call. A check that throws unless its condition holds, as
    /// `Objects.requireNonNull(x)`, continues only where the condition holds.
    fn call(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let Some(call) = Call::of(node) else { return self.reads(node) };
        let name = String::from_utf8_lossy(call.name.text()).into_owned();
        let callee = match call.receiver {
            None => Callee::Static(self.b.intern(&name)),
            Some(r) if unparen(r).kind() == SUPER_EXPR => {
                Callee::Static(self.b.intern(&format!("super.{name}")))
            }
            Some(r) if self.names_type(r) => Callee::Static(self.b.intern(&format!("{}.{name}", text(r)))),
            Some(r) => {
                let receiver = self.expr(r);
                // Inside a `try` with a handler, a call on `null` would continue at the
                // handler, which a dereference without an edge cannot show.
                if self.handler.is_none() {
                    self.b.load(self.cur, Place::Deref(receiver), span(r));
                }
                let selector = self.b.intern(&name);
                Callee::Virtual { receiver, selector }
            }
        };
        let arg_nodes: Vec<SyntaxNode<'a>> = call.arguments().collect();
        let args: Vec<ValueId> = arg_nodes.iter().map(|&a| self.expr(a)).collect();
        let unwind = self.handler.map(Edge::to);
        let (next, results) = self.b.call(self.cur, callee, args.clone(), 1, unwind, at);
        self.cur = next;
        let result = results[0];
        let class = call
            .receiver
            .and_then(tx0_syntax::SyntaxNode::last_token)
            .map(|t| String::from_utf8_lossy(t.text()).into_owned());
        let check = check_kind(&name, class.as_deref());
        match (check, arg_nodes.first()) {
            (Some(Check::NotNull), Some(_)) => {
                let null = self.constant(Constant::Null, at);
                let present = self.b.op(self.cur, OpKind::Ne, vec![args[0], null], at);
                self.check(present, at);
            }
            (Some(Check::True), Some(_)) => self.check(args[0], at),
            (Some(Check::False), Some(_)) => {
                let negated = self.b.op(self.cur, OpKind::Not, vec![args[0]], at);
                self.check(negated, at);
            }
            _ => {}
        }
        result
    }

    /// Continues only where `holds` is true; elsewhere the check throws.
    fn check(&mut self, holds: ValueId, at: Span) {
        let (pass, fail) = (self.b.new_block(at), self.b.new_block(at));
        self.branch(holds, pass, fail, at);
        self.enter(fail);
        let error = self.intrinsic("java.check_failed", Vec::new(), at);
        self.throw(error, at);
        self.enter(pass);
    }

    fn new_expr(&mut self, node: SyntaxNode<'a>) -> ValueId {
        let at = span(node);
        let ty = node.child(CLASS_TYPE);
        let name = ty.map_or_else(|| "Object".to_owned(), text);
        if let Some(outer) = node.first_child().filter(|c| c.kind() != CLASS_TYPE && c.kind() != TYPE_ARGS) {
            self.expr(outer);
        }
        let sym = self.b.intern(&name);
        let object = self.b.alloc(self.cur, Some(sym), ty.map_or(at, span));
        let mut args = vec![object];
        for arg in node.child(ARG_LIST).into_iter().flat_map(SyntaxNode::children) {
            let value = self.expr(arg);
            args.push(value);
        }
        let ctor = self.b.intern(&format!("{name}.<init>"));
        let unwind = self.handler.map(Edge::to);
        let (next, _) = self.b.call(self.cur, Callee::Static(ctor), args, 1, unwind, at);
        self.cur = next;
        if let Some(body) = node.child(CLASS_BODY).filter(|_| self.shared.nested < MAX_NESTED) {
            self.classes += 1;
            let path = format!("{}.{}", self.path, self.classes);
            let mut captured = Vec::new();
            self.shared.nested += 1;
            members(&mut *self.shared, body, &path, &mut captured);
            self.shared.nested -= 1;
            self.read_captures(captured, body, span(body));
        }
        object
    }

    fn lambda(&mut self, node: SyntaxNode<'a>) -> ValueId {
        if self.shared.nested >= MAX_NESTED {
            return self.reads(node);
        }
        let at = span(node);
        self.lambdas += 1;
        let path = format!("{}.lambda{}", self.path, self.lambdas);
        self.shared.nested += 1;
        let (body, captures) = Fn::lower(&mut *self.shared, node, path.clone(), BodyKind::Closure);
        self.shared.nested -= 1;
        self.shared.out.push(LoweredBody { node: node.id(), body });
        let values: Vec<ValueId> = captures.into_iter().map(|t| self.read_local(t)).collect();
        let func = self.b.intern(&path);
        self.b.define(self.cur, at, |dst| Inst::MakeClosure { dst, func, captures: values })
    }
}

/// How a binary operator lowers.
enum Binary {
    Op(OpKind),
    /// An operation the shared analyses know only by name. Shifts lower so because Java
    /// shifts `int` values within 32 bits, which the shared constant folding does not.
    Intrinsic(&'static str),
}

fn binary_op(operator: &str) -> Option<Binary> {
    let kind = match operator {
        "+" => OpKind::Add,
        "-" => OpKind::Sub,
        "*" => OpKind::Mul,
        "/" => OpKind::Div,
        "%" => OpKind::Rem,
        "&" => OpKind::And,
        "|" => OpKind::Or,
        "^" => OpKind::Xor,
        "==" => OpKind::Eq,
        "!=" => OpKind::Ne,
        "<" => OpKind::Lt,
        "<=" => OpKind::Le,
        ">" => OpKind::Gt,
        ">=" => OpKind::Ge,
        "<<" => return Some(Binary::Intrinsic("java.shl")),
        ">>" => return Some(Binary::Intrinsic("java.shr")),
        ">>>" => return Some(Binary::Intrinsic("java.ushr")),
        _ => return None,
    };
    Some(Binary::Op(kind))
}

/// A call that throws unless a condition on its first argument holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    NotNull,
    True,
    False,
}

/// The checks of `java.util.Objects`, Guava's `Preconditions`, Spring's `Assert`, Apache
/// Commons' `Validate` and the assertions of `JUnit`, by the method's name and the last name
/// of the receiver, if any.
fn check_kind(name: &str, class: Option<&str>) -> Option<Check> {
    let not_null = matches!(
        (class, name),
        (Some("Objects") | None, "requireNonNull")
            | (Some("Preconditions") | None, "checkNotNull")
            | (Some("Assert" | "Validate"), "notNull")
            | (Some("Assert" | "Assertions") | None, "assertNotNull")
    );
    let holds = matches!(
        (class, name),
        (Some("Preconditions") | None, "checkArgument" | "checkState")
            | (Some("Assert"), "isTrue" | "state")
            | (Some("Validate"), "isTrue")
            | (Some("Assert" | "Assertions") | None, "assertTrue")
    );
    let fails = matches!((class, name), (Some("Assert" | "Assertions") | None, "assertFalse"));
    if not_null {
        Some(Check::NotNull)
    } else if holds {
        Some(Check::True)
    } else if fails {
        Some(Check::False)
    } else {
        None
    }
}

/// Whether a declared type is `float` or `double`, or their boxes.
fn is_floating(ty: Option<SyntaxNode<'_>>) -> bool {
    ty.is_some_and(|t| matches!(t.text(), b"float" | b"double" | b"Float" | b"Double"))
}

/// The value of a character literal, for the common escapes.
fn char_value(raw: &[u8]) -> Option<i64> {
    let inner = std::str::from_utf8(raw).ok()?.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut chars = inner.chars();
    let first = chars.next()?;
    if first != '\\' {
        return chars.next().is_none().then_some(i64::from(u32::from(first)));
    }
    let rest: String = chars.collect();
    let c = match rest.as_str() {
        "n" => '\n',
        "t" => '\t',
        "r" => '\r',
        "b" => '\u{8}',
        "f" => '\u{c}',
        "s" => ' ',
        "0" => '\0',
        "'" => '\'',
        "\"" => '"',
        "\\" => '\\',
        _ => return None,
    };
    Some(i64::from(u32::from(c)))
}

/// The symbol of a value's source variable, if it has one.
#[must_use]
pub fn value_name(body: &Body, value: ValueId) -> Option<Sym> {
    body.value(value).name
}
