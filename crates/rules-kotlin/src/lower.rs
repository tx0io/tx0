//! Lowering Kotlin functions to the shared IR, for the analyses of values across calls.
//!
//! Functions at the top level, in classes and objects, and getters with a body become a
//! [`Body`] each, keyed by the package and their path: `fetch`, `UserRepo.find`,
//! `UserRepo.name.get`. Members of a companion object are named as members of the class,
//! `User.of`, as calls name them. A member of a class takes the receiver as its first
//! parameter, and so does an extension function. Lambdas, anonymous functions and object
//! expressions are fresh objects whose code is not lowered; constructors and `init` blocks
//! are not lowered.
//!
//! Locals, parameters and loop variables are SSA values. A name that is no local is a
//! property of the class when the class declares one by that name ([`Place::Field`] of
//! the receiver), else a global named as written. `a.b` reads [`Place::Field`] of `a`,
//! `a[i]` [`Place::Index`]. A name that starts with an upper-case letter and is no local or
//! property names a type or object: `System.out` is a global, `System.getProperty(...)` a
//! static call of the text as written, and `Foo(...)` allocates and calls `Foo.<init>`. A
//! function called without a receiver is a virtual call on the receiver when the class
//! declares it, a static call of `:name` when the file declares it at the top level (the
//! `:` marks a function of this file). Other calls on a value are virtual calls by name,
//! whose receiver analyses treat as dereferenced, except the extensions on nullable
//! receivers of the standard library (`let`, `also`, `run`, `apply`, `takeIf`,
//! `takeUnless`, `orEmpty`, `toString`, `isNullOrEmpty`, `isNullOrBlank`), which are static
//! calls of `kotlin.<name>` with the receiver as their first argument.
//!
//! What matters for nullness is spelled out: `a?.b` and `a?.f()` leave the whole safe-call
//! chain with `null` where `a` is null; `a ?: b` branches on null, also when `b` returns or
//! throws; `&&`, `||`, `if`, `when` and `try` branch; `x == null` and `x === null` compare
//! with null; `x is T` holds only where `x` is not null; `x!!` is the intrinsic
//! `kt.nonnull`, an assertion; `x as? T` is the intrinsic `kt.as_safe`, whose result
//! nothing is known of; `requireNotNull(x)`, `checkNotNull(x)`, `require(c)`, `check(c)`
//! and `assert(c)` continue only where their condition holds; `error(...)` and `TODO()`
//! throw; `x.isNullOrEmpty()` and `isNullOrBlank()` are true where `x` is null. A local
//! declared with a type that is not nullable, `val s: String = f()`, is checked at run time:
//! its value is asserted not null.
//!
//! Inside a `try` with `catch` clauses, every call may continue at the handler, which runs
//! one of the clauses; a `finally` block runs once after it. What is not understood, and
//! what nests deeper than a limit, is an opaque value and marks the body
//! [`BodyFlags::OPAQUE`].

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_kotlin::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::syntax::{function_body, has_modifier, if_branches, if_condition, operator, return_type, unparen};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// How many statements and expressions a body may lower, as a multiple of its nodes.
const BUDGET_PER_NODE: usize = 8;

/// Extensions of the standard library that accept a null receiver.
const NULLABLE_RECEIVER: &[&str] = &[
    "let",
    "also",
    "run",
    "apply",
    "takeIf",
    "takeUnless",
    "orEmpty",
    "toString",
    "isNullOrEmpty",
    "isNullOrBlank",
];

/// How a parameter or result is declared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Declared {
    /// `T?`.
    Nullable,
    /// A type without `?`.
    NonNull,
    /// No declared type.
    Unknown,
}

/// What a function's declaration says about nullness.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Signature {
    pub params: Vec<Declared>,
    pub ret: Declared,
}

/// The bodies of one file.
#[derive(Debug, Default)]
pub struct Lowered {
    /// In the order of their syntax nodes.
    pub bodies: Vec<LoweredBody>,
}

/// A lowered function.
#[derive(Debug)]
pub struct LoweredBody {
    pub node: NodeId,
    pub body: Body,
    /// The path within the package: `UserRepo.find`.
    pub path: String,
    /// The class, for members.
    pub class: Option<String>,
    pub signature: Signature,
}

impl Lowered {
    /// Lowers every function of a file.
    #[must_use]
    pub fn new(tree: &SyntaxTree) -> Self {
        lower_file(tree)
    }

    /// The bodies of the file a rule is checking, lowered once for all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'_>) -> Rc<Self> {
        cx.shared(lower_file)
    }

    /// The body lowered from a node.
    #[must_use]
    pub fn body(&self, node: NodeId) -> Option<&Body> {
        let i = self.bodies.binary_search_by_key(&node, |b| b.node).ok()?;
        Some(&self.bodies[i].body)
    }
}

/// What names in the bodies of a file or class can refer to.
#[derive(Debug, Default)]
struct Names {
    /// Properties of the class.
    props: HashSet<Vec<u8>>,
    /// Functions of the class.
    methods: HashSet<Vec<u8>>,
    /// Functions at the top level of the file.
    top: HashSet<Vec<u8>>,
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}

fn decl_name(decl: SyntaxNode<'_>) -> Option<&[u8]> {
    decl.child(NAME).map(SyntaxNode::text)
}

fn lower_file(tree: &SyntaxTree) -> Lowered {
    let root = tree.root();
    let package = root
        .child(PACKAGE_HEADER)
        .and_then(|h| h.child(QUALIFIED_NAME))
        .map(|q| lossy(q.text()).split_whitespace().collect::<String>())
        .unwrap_or_default();
    let mut top = HashSet::new();
    for d in root.children().filter(|d| d.kind() == FUN_DECL) {
        if let Some(n) = decl_name(d) {
            top.insert(n.to_vec());
        }
    }
    let mut out = Vec::new();
    let file_names = Names { top: top.clone(), ..Names::default() };
    for d in root.children() {
        if d.kind() == FUN_DECL {
            lower_fun(d, &package, "", false, &file_names, &mut out);
        } else if d.kind() == CLASS_DECL || d.kind() == OBJECT_DECL {
            class(d, &package, "", &top, &mut out);
        }
    }
    out.sort_by_key(|b| b.node);
    Lowered { bodies: out }
}

fn class(
    decl: SyntaxNode<'_>,
    package: &str,
    prefix: &str,
    top: &HashSet<Vec<u8>>,
    out: &mut Vec<LoweredBody>,
) {
    let companion = decl.kind() == OBJECT_DECL && has_modifier(decl, COMPANION_KW);
    let path = if companion {
        prefix.to_owned()
    } else {
        join(prefix, &decl_name(decl).map_or_else(|| "Companion".to_owned(), lossy))
    };
    let object = decl.kind() == OBJECT_DECL;
    let mut names = Names { top: top.clone(), ..Names::default() };
    if let Some(ctor) = decl.child(PRIMARY_CONSTRUCTOR).and_then(|c| c.child(PARAM_LIST)) {
        for p in ctor.children().filter(|p| p.kind() == PARAM) {
            if (p.child_token(VAL_KW).is_some() || p.child_token(VAR_KW).is_some())
                && let Some(n) = decl_name(p)
            {
                names.props.insert(n.to_vec());
            }
        }
    }
    let Some(body) = decl.child(CLASS_BODY) else { return };
    for m in body.children() {
        match m.kind() {
            k if k == PROPERTY_DECL => {
                if let Some(n) = decl_name(m) {
                    names.props.insert(n.to_vec());
                }
            }
            k if k == FUN_DECL => {
                if let Some(n) = decl_name(m) {
                    names.methods.insert(n.to_vec());
                }
            }
            _ => {}
        }
    }
    for m in body.children() {
        let k = m.kind();
        if k == FUN_DECL {
            lower_fun(m, package, &path, !object && !companion, &names, out);
        } else if k == PROPERTY_DECL {
            for accessor in m.children().filter(|a| a.kind() == PROPERTY_ACCESSOR) {
                if accessor.child_token(GET_KW).is_none() {
                    continue;
                }
                let Some(b) = function_body(accessor) else { continue };
                let name = decl_name(m).map(lossy).unwrap_or_default();
                let p = format!("{}.get", join(&path, &name));
                let ret = declared(crate::syntax::declared_type(m));
                let lowered = Fn::lower(
                    package,
                    &p,
                    BodyKind::Method,
                    !object && !companion,
                    None,
                    b,
                    accessor,
                    &names,
                );
                out.push(LoweredBody {
                    node: accessor.id(),
                    body: lowered,
                    path: p,
                    class: (!object && !companion).then(|| path.clone()),
                    signature: Signature { params: Vec::new(), ret },
                });
            }
        } else if k == CLASS_DECL || k == OBJECT_DECL {
            class(m, package, &path, top, out);
        }
    }
}

fn declared(ty: Option<SyntaxNode<'_>>) -> Declared {
    match ty {
        Some(t) if t.kind() == NULLABLE_TYPE => Declared::Nullable,
        Some(_) => Declared::NonNull,
        None => Declared::Unknown,
    }
}

fn lower_fun(
    decl: SyntaxNode<'_>,
    package: &str,
    class: &str,
    member: bool,
    names: &Names,
    out: &mut Vec<LoweredBody>,
) {
    let Some(body) = function_body(decl) else { return };
    let name = decl_name(decl).map(lossy).unwrap_or_default();
    let path = join(class, &name);
    let extension = decl.child(RECEIVER_TYPE).is_some();
    let receiver = member || extension;
    let kind = if has_modifier(decl, SUSPEND_KW) {
        BodyKind::Async
    } else if receiver {
        BodyKind::Method
    } else {
        BodyKind::Function
    };
    let params = decl.child(PARAM_LIST);
    let param_decls: Vec<Declared> = params
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
        .map(|p| declared(crate::syntax::declared_type(p)))
        .collect();
    let ret = if decl.child(BLOCK).is_some() && return_type(decl).is_none() {
        Declared::NonNull
    } else {
        declared(return_type(decl))
    };
    let lowered = Fn::lower(package, &path, kind, receiver, params, body, decl, names);
    out.push(LoweredBody {
        node: decl.id(),
        body: lowered,
        path,
        class: member.then(|| class.to_owned()),
        signature: Signature { params: param_decls, ret },
    });
}

#[derive(Clone, Copy)]
struct Jumps {
    brk: BlockId,
    cont: BlockId,
}

struct Fn<'s, 'a> {
    b: Builder,
    names: &'s Names,
    this: Option<ValueId>,
    block: BlockId,
    scopes: Vec<HashMap<&'a [u8], Var>>,
    jumps: Vec<Jumps>,
    handlers: Vec<BlockId>,
    chains: Vec<(BlockId, Var)>,
    depth: u32,
    budget: usize,
}

fn span(node: SyntaxNode<'_>) -> Span {
    let r = node.text_range();
    Span::new(r.start, r.end)
}

impl<'s, 'a> Fn<'s, 'a> {
    #[allow(clippy::too_many_arguments, reason = "the parts of a function")]
    fn lower(
        package: &str,
        path: &str,
        kind: BodyKind,
        receiver: bool,
        params: Option<SyntaxNode<'a>>,
        body: SyntaxNode<'a>,
        node: SyntaxNode<'a>,
        names: &'s Names,
    ) -> Body {
        let key = || FuncKey { package: package.into(), path: path.into() };
        let nodes = node.descendants().count().max(1);
        let mut f = Fn {
            b: Builder::new(key(), kind, span(node)),
            names,
            this: None,
            block: BlockId::ENTRY,
            scopes: vec![HashMap::new()],
            jumps: Vec::new(),
            handlers: Vec::new(),
            chains: Vec::new(),
            depth: 0,
            budget: nodes * BUDGET_PER_NODE,
        };
        if receiver {
            f.this = Some(f.b.add_param("this", ParamKind::Receiver, span(node)));
        }
        for p in params.into_iter().flat_map(SyntaxNode::children).filter(|p| p.kind() == PARAM) {
            let name = decl_name(p).unwrap_or(b"_");
            let v = f.b.add_param(&lossy(name), ParamKind::Positional, span(p));
            f.bind(name, v);
        }
        if body.kind() == BLOCK {
            f.stmts(body);
        } else {
            let v = f.expr(body);
            if !f.b.is_terminated(f.block) {
                f.b.terminate(f.block, Terminator::Return(vec![v]), span(body));
            }
        }
        if !f.b.is_terminated(f.block) {
            f.b.terminate(f.block, Terminator::Return(Vec::new()), span(node));
        }
        if let Ok(body) = f.b.finish() {
            body
        } else {
            let mut b = Builder::new(key(), kind, span(node));
            b.set_flag(BodyFlags::OPAQUE);
            b.terminate(BlockId::ENTRY, Terminator::Return(Vec::new()), span(node));
            b.finish().unwrap_or_else(|_| unreachable!("a body with one returning block is valid"))
        }
    }

    fn bind(&mut self, name: &'a [u8], value: ValueId) {
        let var = self.b.new_var(&lossy(name));
        self.b.write_var(var, self.block, value);
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, var);
        }
    }

    fn local(&self, name: &[u8]) -> Option<Var> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }

    fn goto(&mut self, target: BlockId, at: Span) {
        if !self.b.is_terminated(self.block) {
            self.b.terminate(self.block, Terminator::Goto(Edge::to(target)), at);
        }
    }

    fn dead(&mut self, at: Span) {
        let block = self.b.new_block(at);
        self.b.seal(block);
        self.block = block;
    }

    fn branch(&mut self, cond: ValueId, then: BlockId, else_: BlockId, at: Span) {
        if !self.b.is_terminated(self.block) {
            self.b.terminate(
                self.block,
                Terminator::Branch { cond, then: Edge::to(then), else_: Edge::to(else_) },
                at,
            );
        }
    }

    fn choice(&mut self, at: Span) -> ValueId {
        self.b.intrinsic(self.block, "kt.choice", Vec::new(), at)
    }

    fn opaque(&mut self, name: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.set_flag(BodyFlags::OPAQUE);
        let sym = self.b.intern(name);
        self.b.op(self.block, OpKind::Opaque(sym), args, at)
    }

    fn null(&mut self, at: Span) -> ValueId {
        self.b.constant(self.block, Constant::Null, at)
    }

    fn unit(&mut self, at: Span) -> ValueId {
        self.b.constant(self.block, Constant::Zero, at)
    }

    fn throw(&mut self, value: Option<ValueId>, at: Span) {
        let v = match value {
            Some(v) => v,
            None => self.global("kotlin.Exception", at),
        };
        if !self.b.is_terminated(self.block) {
            self.b.terminate(self.block, Terminator::Throw(v), at);
        }
        self.dead(at);
    }

    /// Throws unless `cond` holds.
    fn require(&mut self, cond: ValueId, at: Span) {
        let ok = self.b.new_block(at);
        let fail = self.b.new_block(at);
        self.branch(cond, ok, fail, at);
        self.b.seal(ok);
        self.b.seal(fail);
        self.block = fail;
        self.throw(None, at);
        self.block = ok;
    }

    fn global(&mut self, name: &str, at: Span) -> ValueId {
        let sym = self.b.intern(name);
        self.b.load(self.block, Place::Global(sym), at)
    }

    // Statements.

    /// The statements of a block; its value is that of its last statement.
    fn stmts(&mut self, block: SyntaxNode<'a>) -> ValueId {
        self.scopes.push(HashMap::new());
        let mut last = None;
        for stmt in crate::syntax::statements(block) {
            last = Some(self.stmt(stmt));
        }
        self.scopes.pop();
        match last {
            Some(v) => v,
            None => self.unit(span(block)),
        }
    }

    /// A body of a branch or loop: a block, or one statement.
    fn body_value(&mut self, node: SyntaxNode<'a>) -> ValueId {
        if node.kind() == BLOCK {
            self.stmts(node)
        } else {
            self.scopes.push(HashMap::new());
            let v = self.stmt(node);
            self.scopes.pop();
            v
        }
    }

    fn stmt(&mut self, stmt: SyntaxNode<'a>) -> ValueId {
        let at = span(stmt);
        if self.depth >= MAX_DEPTH || self.budget == 0 {
            return self.opaque("deep", Vec::new(), at);
        }
        self.budget -= 1;
        self.depth += 1;
        let v = self.stmt_inner(stmt);
        self.depth -= 1;
        v
    }

    fn stmt_inner(&mut self, stmt: SyntaxNode<'a>) -> ValueId {
        let at = span(stmt);
        let k = stmt.kind();
        if k == PROPERTY_DECL {
            let init = crate::syntax::initializer(stmt);
            let mut v = match init {
                Some(e) => self.expr(e),
                None => self.b.constant(self.block, Constant::Undef, at),
            };
            if crate::syntax::declared_type(stmt).is_some_and(|t| t.kind() != NULLABLE_TYPE) && init.is_some()
            {
                v = self.b.intrinsic(self.block, "kt.nonnull", vec![v], at);
            }
            if let Some(name) = decl_name(stmt) {
                self.bind(name, v);
            } else if let Some(d) = stmt.child(DESTRUCTURING) {
                for entry in d.children().filter(|e| e.kind() == DESTRUCTURING_ENTRY) {
                    let part = self.b.load(self.block, Place::Index { base: v, key: None }, at);
                    if let Some(n) = decl_name(entry) {
                        self.bind(n, part);
                    }
                }
            }
            return self.unit(at);
        }
        if k == FUN_DECL || k == CLASS_DECL || k == OBJECT_DECL || k == TYPEALIAS_DECL {
            return self.unit(at);
        }
        if k == ASSIGNMENT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { return self.opaque("assign", Vec::new(), at) };
            let op = operator(stmt).map(tx0_syntax::SyntaxToken::kind);
            let mut v = self.expr(*value);
            if op != Some(EQ) {
                let old = self.expr(*target);
                v = self.b.op(self.block, OpKind::Add, vec![old, v], at);
            }
            self.assign(*target, v);
            return self.unit(at);
        }
        if k == WHILE_STMT || k == DO_WHILE_STMT {
            let close = stmt.child_token(R_PAREN).map_or(0, |t| t.text_range().end);
            let open = stmt.child_token(L_PAREN).map_or(0, |t| t.text_range().start);
            let cond = stmt.children().find(|c| c.text_range().start > open && c.text_range().end <= close);
            let body = stmt.children().find(|c| Some(*c) != cond);
            self.looping(cond, body, k == DO_WHILE_STMT, at);
            return self.unit(at);
        }
        if k == FOR_STMT {
            self.for_stmt(stmt);
            return self.unit(at);
        }
        self.expr(stmt)
    }

    fn assign(&mut self, target: SyntaxNode<'a>, value: ValueId) {
        let at = span(target);
        let target = unparen(target);
        let k = target.kind();
        if k == NAME_REF {
            let text = target.text();
            if let Some(var) = self.local(text) {
                self.b.write_var(var, self.block, value);
                return;
            }
            let field = self.b.intern(&lossy(text));
            match self.this {
                Some(this) if self.names.props.contains(text) => {
                    self.b.store(self.block, Place::Field { base: this, field }, value, at);
                }
                _ => self.b.store(self.block, Place::Global(field), value, at),
            }
        } else if k == DOT_EXPR || k == SAFE_EXPR {
            let (Some(base), Some(name)) = (target.first_child(), target.last_token()) else { return };
            let base = self.expr(base);
            let field = self.b.intern(&lossy(name.text()));
            self.b.store(self.block, Place::Field { base, field }, value, at);
        } else if k == INDEX_EXPR {
            let mut parts = target.children();
            let Some(base) = parts.next() else { return };
            let base = self.expr(base);
            let key = parts.next().map(|k| self.expr(k));
            self.b.store(self.block, Place::Index { base, key }, value, at);
        }
    }

    fn looping(
        &mut self,
        cond: Option<SyntaxNode<'a>>,
        body: Option<SyntaxNode<'a>>,
        test_after: bool,
        at: Span,
    ) {
        let head = self.b.new_block(at);
        let body_block = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.goto(if test_after { body_block } else { head }, at);
        self.block = head;
        if let Some(c) = cond {
            self.cond(c, body_block, exit, at);
        } else {
            let c = self.choice(at);
            self.branch(c, body_block, exit, at);
        }
        self.b.seal(body_block);
        self.block = body_block;
        self.jumps.push(Jumps { brk: exit, cont: head });
        if let Some(body) = body {
            self.body_value(body);
        }
        self.jumps.pop();
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.block = exit;
    }

    fn for_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let close = stmt.child_token(R_PAREN).map_or(0, |t| t.text_range().end);
        let var = stmt.children().find(|c| c.kind() == PARAM || c.kind() == DESTRUCTURING);
        let iterable = stmt.children().filter(|c| Some(*c) != var && c.text_range().end <= close).last();
        let body = stmt.children().find(|c| c.text_range().start >= close);
        let collection = match iterable {
            Some(e) => self.expr(e),
            None => self.opaque("for", Vec::new(), at),
        };
        self.scopes.push(HashMap::new());
        let head = self.b.new_block(at);
        let body_block = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.goto(head, at);
        self.block = head;
        let c = self.choice(at);
        self.branch(c, body_block, exit, at);
        self.b.seal(body_block);
        self.block = body_block;
        let element = self.b.intrinsic(self.block, "kt.element", vec![collection], at);
        if let Some(v) = var {
            if let Some(n) = decl_name(v) {
                self.bind(n, element);
            } else {
                for entry in v.children().filter(|e| e.kind() == DESTRUCTURING_ENTRY || e.kind() == PARAM) {
                    if let Some(n) = decl_name(entry) {
                        let part = self.b.intrinsic(self.block, "kt.element", vec![element], at);
                        self.bind(n, part);
                    }
                }
            }
        }
        self.jumps.push(Jumps { brk: exit, cont: head });
        if let Some(body) = body {
            self.body_value(body);
        }
        self.jumps.pop();
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.block = exit;
        self.scopes.pop();
    }

    // Expressions.

    fn expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        if self.depth >= MAX_DEPTH || self.budget == 0 {
            return self.opaque("deep", Vec::new(), at);
        }
        self.budget -= 1;
        self.depth += 1;
        let v = self.expr_inner(e);
        self.depth -= 1;
        v
    }

    /// Whether an expression names a type or object rather than a value.
    fn names_type(&self, e: SyntaxNode<'_>) -> bool {
        // A loop rather than recursion: member chains can be thousands of links deep.
        let mut e = unparen(e);
        while e.kind() == DOT_EXPR {
            if !e.last_token().is_some_and(|t| t.text().first().is_some_and(u8::is_ascii_uppercase)) {
                return false;
            }
            let Some(base) = e.first_child() else { return false };
            e = unparen(base);
        }
        if e.kind() != NAME_REF {
            return false;
        }
        let text = e.text();
        self.local(text).is_none()
            && !self.names.props.contains(text)
            && text.first().is_some_and(u8::is_ascii_uppercase)
    }

    fn name_value(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let text = e.text();
        if let Some(var) = self.local(text) {
            return self.b.read_var(var, self.block);
        }
        if let Some(this) = self.this
            && self.names.props.contains(text)
        {
            let field = self.b.intern(&lossy(text));
            return self.b.load(self.block, Place::Field { base: this, field }, at);
        }
        self.global(&lossy(text), at)
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expr_inner(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        if chain_top(e) {
            return self.chain(e);
        }
        if k == LITERAL {
            let value = match e.first_token().map(|t| (t.kind(), t.text())) {
                Some((NULL_KW, _)) => Constant::Null,
                Some((TRUE_KW, _)) => Constant::Bool(true),
                Some((FALSE_KW, _)) => Constant::Bool(false),
                Some((INT_LITERAL, t)) => {
                    let t = lossy(t).replace('_', "");
                    t.parse::<i64>().map_or_else(|_| Constant::Number(t.into()), Constant::Int)
                }
                Some((_, t)) => Constant::Number(lossy(t).into()),
                None => Constant::Zero,
            };
            return self.b.constant(self.block, value, at);
        }
        if k == STRING_TEMPLATE {
            // A literal without templates or escapes keeps its text.
            let text = e.text();
            if e.first_child().is_none()
                && text.len() >= 2
                && text.starts_with(b"\"")
                && text.ends_with(b"\"")
                && !text.starts_with(b"\"\"\"")
                && !text.contains(&b'\\')
                && !text.contains(&b'$')
            {
                let inner = text[1..text.len() - 1].to_vec().into_boxed_slice();
                return self.b.constant(self.block, Constant::Str(inner), at);
            }
            for t in e.children() {
                if let Some(inner) = t.first_child() {
                    self.expr(inner);
                }
            }
            return self.b.constant(self.block, Constant::Str(Box::default()), at);
        }
        if k == NAME_REF {
            return self.name_value(e);
        }
        if k == THIS_EXPR || k == SUPER_EXPR {
            return match self.this {
                Some(v) => v,
                None => self.global("this", at),
            };
        }
        if k == PAREN_EXPR || k == LABELED_EXPR || k == ANNOTATED_EXPR {
            return match e.children().filter(|c| c.kind() != LABEL && c.kind() != ANNOTATION).last() {
                Some(inner) => self.expr(inner),
                None => self.opaque("paren", Vec::new(), at),
            };
        }
        if k == DOT_EXPR || k == SAFE_EXPR || k == INDEX_EXPR {
            return self.access(e);
        }
        if k == CALL_EXPR {
            return self.call(e);
        }
        if k == LAMBDA_EXPR
            || k == ANON_FUN
            || k == OBJECT_LITERAL
            || k == CALLABLE_REF
            || k == COLLECTION_LITERAL
        {
            return self.b.alloc(self.block, None, at);
        }
        if k == POSTFIX_EXPR || k == PREFIX_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
            let token = e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
            let v = self.expr(inner);
            return match token {
                Some(BANG2) => self.b.intrinsic(self.block, "kt.nonnull", vec![v], at),
                Some(BANG) => self.b.op(self.block, OpKind::Not, vec![v], at),
                Some(MINUS) => self.b.op(self.block, OpKind::Neg, vec![v], at),
                Some(PLUS2 | MINUS2) => {
                    let one = self.b.constant(self.block, Constant::Int(1), at);
                    let new = self.b.op(self.block, OpKind::Add, vec![v, one], at);
                    self.assign(inner, new);
                    new
                }
                _ => v,
            };
        }
        if k == BINARY_EXPR {
            return self.binary(e);
        }
        if k == IS_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("is", Vec::new(), at) };
            let v = self.expr(inner);
            let negated = e.child_token(NOT_IS).is_some();
            let m = self.type_test(v, e, at);
            return if negated { self.b.op(self.block, OpKind::Not, vec![m], at) } else { m };
        }
        if k == AS_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("as", Vec::new(), at) };
            let v = self.expr(inner);
            return if e.child_token(AS_SAFE).is_some() {
                self.b.intrinsic(self.block, "kt.as_safe", vec![v], at)
            } else {
                v
            };
        }
        if k == IF_EXPR {
            return self.if_expr(e);
        }
        if k == WHEN_EXPR {
            return self.when_expr(e);
        }
        if k == TRY_EXPR {
            return self.try_expr(e);
        }
        if k == RETURN_EXPR {
            let values = match e.children().find(|c| c.kind() != LABEL) {
                Some(inner) => vec![self.expr(inner)],
                None => Vec::new(),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Return(values), at);
            }
            self.dead(at);
            return self.b.constant(self.block, Constant::Undef, at);
        }
        if k == THROW_EXPR {
            let v = e.first_child().map(|inner| self.expr(inner));
            self.throw(v, at);
            return self.b.constant(self.block, Constant::Undef, at);
        }
        if k == BREAK_EXPR || k == CONTINUE_EXPR {
            match self.jumps.last().copied() {
                Some(j) => self.goto(if k == BREAK_EXPR { j.brk } else { j.cont }, at),
                None => self.b.set_flag(BodyFlags::OPAQUE),
            }
            self.dead(at);
            return self.b.constant(self.block, Constant::Undef, at);
        }
        let mut args = Vec::new();
        for child in e.children() {
            if !crate::syntax::is_type(child.kind()) {
                args.push(self.expr(child));
            }
        }
        self.opaque("expression", args, at)
    }

    /// Branches on a condition: to `then` where it holds, else to `else_`. `&&`, `||` and
    /// `!` become branches of their own, so that what each operand tells about values
    /// holds where the code continues. The targets are sealed by the caller.
    fn cond(&mut self, e: SyntaxNode<'a>, then: BlockId, else_: BlockId, at: Span) {
        let e = unparen(e);
        if self.depth < MAX_DEPTH {
            self.depth += 1;
            let done = self.cond_logic(e, then, else_, at);
            self.depth -= 1;
            if done {
                return;
            }
        }
        let c = self.expr(e);
        self.branch(c, then, else_, at);
    }

    fn cond_logic(&mut self, e: SyntaxNode<'a>, then: BlockId, else_: BlockId, at: Span) -> bool {
        let logic = if e.kind() == BINARY_EXPR {
            match (operator(e).map(tx0_syntax::SyntaxToken::kind), crate::syntax::operands(e)) {
                (Some(AMP2), Some((l, r))) => Some((l, r, true)),
                (Some(PIPE2), Some((l, r))) => Some((l, r, false)),
                _ => None,
            }
        } else {
            None
        };
        if let Some((l, r, and)) = logic {
            let mid = self.b.new_block(at);
            if and {
                self.cond(l, mid, else_, at);
            } else {
                self.cond(l, then, mid, at);
            }
            self.b.seal(mid);
            self.block = mid;
            self.cond(r, then, else_, at);
            return true;
        }
        if e.kind() == PREFIX_EXPR
            && e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind) == Some(BANG)
            && let Some(inner) = e.first_child()
        {
            self.cond(inner, else_, then, at);
            return true;
        }
        false
    }

    /// `v is T` as a value true only where `v` is not null.
    fn type_test(&mut self, v: ValueId, holder: SyntaxNode<'a>, at: Span) -> ValueId {
        let result = self.b.new_var("<is>");
        let f = self.b.constant(self.block, Constant::Bool(false), at);
        self.b.write_var(result, self.block, f);
        let null = self.null(at);
        let set = self.b.op(self.block, OpKind::Ne, vec![v, null], at);
        let then = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.branch(set, then, join, at);
        self.b.seal(then);
        self.block = then;
        let ty = holder
            .children()
            .find(|c| crate::syntax::is_type(c.kind()))
            .map_or_else(String::new, |t| lossy(t.text()));
        let sym = self.b.intern(&ty);
        let m = self.b.op(self.block, OpKind::TypeIs(sym), vec![v], at);
        self.b.write_var(result, self.block, m);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    fn binary(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some((l, r)) = crate::syntax::operands(e) else { return self.opaque("binary", Vec::new(), at) };
        let op = operator(e);
        let kind = op.map(tx0_syntax::SyntaxToken::kind);
        match kind {
            Some(AMP2) => return self.short_circuit(l, r, true, at),
            Some(PIPE2) => return self.short_circuit(l, r, false, at),
            Some(ELVIS) => return self.elvis(l, r, at),
            _ => {}
        }
        let lv = self.expr(l);
        let rv = self.expr(r);
        let opk = match kind {
            Some(EQ2 | EQ3) => OpKind::Eq,
            Some(NEQ | NEQ2) => OpKind::Ne,
            Some(LT) => OpKind::Lt,
            Some(GT) => OpKind::Gt,
            Some(LT_EQ) => OpKind::Le,
            Some(GT_EQ) => OpKind::Ge,
            Some(PLUS) => OpKind::Add,
            Some(MINUS) => OpKind::Sub,
            Some(STAR) => OpKind::Mul,
            Some(SLASH) => OpKind::Div,
            Some(PERCENT) => OpKind::Rem,
            Some(t) if NAME_TOKENS.contains(t) => {
                // An infix call: `a to b`, `x shl 2`.
                let name = op.map(|t| lossy(t.text())).unwrap_or_default();
                let selector = self.b.intern(&name);
                return self.call_with(Callee::Virtual { receiver: lv, selector }, vec![rv], at);
            }
            _ => return self.b.intrinsic(self.block, "kt.binary", vec![lv, rv], at),
        };
        self.b.op(self.block, opk, vec![lv, rv], at)
    }

    fn short_circuit(&mut self, l: SyntaxNode<'a>, r: SyntaxNode<'a>, and: bool, at: Span) -> ValueId {
        let result = self.b.new_var("<logic>");
        let left = self.expr(l);
        self.b.write_var(result, self.block, left);
        let right = self.b.new_block(at);
        let join = self.b.new_block(at);
        if and {
            self.branch(left, right, join, at);
        } else {
            self.branch(left, join, right, at);
        }
        self.b.seal(right);
        self.block = right;
        let v = self.expr(r);
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    /// `l ?: r`: `l` where it is not null, else `r`.
    fn elvis(&mut self, l: SyntaxNode<'a>, r: SyntaxNode<'a>, at: Span) -> ValueId {
        let result = self.b.new_var("<elvis>");
        let left = self.expr(l);
        self.b.write_var(result, self.block, left);
        let null = self.null(at);
        let test = self.b.op(self.block, OpKind::Eq, vec![left, null], at);
        let right = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.branch(test, right, join, at);
        self.b.seal(right);
        self.block = right;
        let v = self.expr(r);
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    fn if_expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(cond) = if_condition(e) else { return self.opaque("if", Vec::new(), at) };
        let (then_node, else_node) = if_branches(e);
        let result = self.b.new_var("<if>");
        let then = self.b.new_block(at);
        let else_ = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.cond(cond, then, else_, at);
        self.b.seal(then);
        self.b.seal(else_);
        self.block = then;
        let v = match then_node {
            Some(n) => self.body_value(n),
            None => self.unit(at),
        };
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.block = else_;
        let v = match else_node {
            Some(n) => self.body_value(n),
            None => self.unit(at),
        };
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    fn when_expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        self.scopes.push(HashMap::new());
        let subject = e.child(WHEN_SUBJECT).and_then(tx0_syntax::SyntaxNode::first_child).map(|s| {
            if s.kind() == PROPERTY_DECL {
                self.stmt(s);
                match decl_name(s).and_then(|n| self.local(n)) {
                    Some(v) => self.b.read_var(v, self.block),
                    None => self.unit(at),
                }
            } else {
                self.expr(s)
            }
        });
        let result = self.b.new_var("<when>");
        let join = self.b.new_block(at);
        let mut exhaustive = false;
        for entry in e.children().filter(|c| c.kind() == WHEN_ENTRY) {
            let conditions: Vec<SyntaxNode<'a>> =
                entry.children().filter(|c| c.kind() == WHEN_CONDITION).collect();
            let body =
                entry.children().filter(|c| c.kind() != WHEN_CONDITION && c.kind() != WHEN_GUARD).last();
            let run = self.b.new_block(at);
            let skip = self.b.new_block(at);
            if conditions.is_empty() {
                exhaustive = true;
                self.goto(run, at);
            } else {
                // One condition is tested precisely; several are a choice.
                let c = if conditions.len() == 1 {
                    self.condition(subject, conditions[0], at)
                } else {
                    for c in &conditions {
                        self.condition(subject, *c, at);
                    }
                    self.choice(at)
                };
                self.branch(c, run, skip, at);
            }
            self.b.seal(run);
            self.b.seal(skip);
            self.block = run;
            if let Some(guard) = entry.child(WHEN_GUARD).and_then(tx0_syntax::SyntaxNode::first_child) {
                self.expr(guard);
            }
            let v = match body {
                Some(b) => self.body_value(b),
                None => self.unit(at),
            };
            self.b.write_var(result, self.block, v);
            self.goto(join, at);
            self.block = skip;
            if exhaustive {
                break;
            }
        }
        if !self.b.is_terminated(self.block) {
            let u = self.unit(at);
            self.b.write_var(result, self.block, u);
            self.goto(join, at);
        }
        self.b.seal(join);
        self.block = join;
        self.scopes.pop();
        self.b.read_var(result, self.block)
    }

    fn condition(&mut self, subject: Option<ValueId>, c: SyntaxNode<'a>, at: Span) -> ValueId {
        let is = c.child_token(IS_KW).is_some() || c.child_token(NOT_IS).is_some();
        if is {
            let Some(v) = subject else { return self.choice(at) };
            let m = self.type_test(v, c, at);
            return if c.child_token(NOT_IS).is_some() {
                self.b.op(self.block, OpKind::Not, vec![m], at)
            } else {
                m
            };
        }
        if c.child_token(IN_KW).is_some() || c.child_token(NOT_IN).is_some() {
            if let Some(inner) = c.first_child() {
                self.expr(inner);
            }
            return self.choice(at);
        }
        let Some(inner) = c.first_child() else { return self.choice(at) };
        let v = self.expr(inner);
        match subject {
            Some(s) => self.b.op(self.block, OpKind::Eq, vec![s, v], at),
            None => v,
        }
    }

    fn try_expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let catches: Vec<SyntaxNode<'a>> = e.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
        let finally = e.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK));
        let result = self.b.new_var("<try>");
        let after = self.b.new_block(at);
        let handler = if catches.is_empty() { None } else { Some(self.b.new_handler_block(at)) };
        if let Some((h, _)) = handler {
            self.handlers.push(h);
        }
        let v = match e.child(BLOCK) {
            Some(b) => self.stmts(b),
            None => self.unit(at),
        };
        if handler.is_some() {
            self.handlers.pop();
        }
        self.b.write_var(result, self.block, v);
        self.goto(after, at);
        if let Some((h, thrown)) = handler {
            self.b.seal(h);
            self.block = h;
            let count = catches.len();
            for (i, clause) in catches.into_iter().enumerate() {
                let run = self.b.new_block(at);
                let skip = self.b.new_block(at);
                if i + 1 < count {
                    let c = self.choice(at);
                    self.branch(c, run, skip, at);
                } else {
                    self.goto(run, at);
                    self.b.terminate(skip, Terminator::Throw(thrown), at);
                }
                self.b.seal(run);
                self.b.seal(skip);
                self.block = run;
                self.scopes.push(HashMap::new());
                if let Some(n) = clause.child(PARAM).and_then(decl_name) {
                    self.bind(n, thrown);
                }
                let v = match clause.child(BLOCK) {
                    Some(b) => self.stmts(b),
                    None => self.unit(at),
                };
                self.scopes.pop();
                self.b.write_var(result, self.block, v);
                self.goto(after, at);
                self.block = skip;
            }
        }
        self.b.seal(after);
        self.block = after;
        let v = self.b.read_var(result, self.block);
        if let Some(finally) = finally {
            self.stmts(finally);
        }
        v
    }

    fn access(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        let Some(base_node) = e.first_child() else { return self.opaque("access", Vec::new(), at) };
        if k == INDEX_EXPR {
            let base = self.expr(base_node);
            let key = e.children().nth(1).map(|k| self.expr(k));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        let Some(name) = e.last_token() else { return self.opaque("access", Vec::new(), at) };
        if k == DOT_EXPR && self.names_type(base_node) {
            let q = format!("{}.{}", compact(base_node), lossy(name.text()));
            return self.global(&q, at);
        }
        let base = self.expr(base_node);
        self.chain_test(e, base, at);
        let field = self.b.intern(&lossy(name.text()));
        self.b.load(self.block, Place::Field { base, field }, at)
    }

    fn call_with(&mut self, callee: Callee, args: Vec<ValueId>, at: Span) -> ValueId {
        let unwind = self.handlers.last().map(|&h| Edge::to(h));
        let (block, dsts) = self.b.call(self.block, callee, args, 1, unwind, at);
        self.block = block;
        dsts[0]
    }

    fn args(&mut self, e: SyntaxNode<'a>) -> Vec<ValueId> {
        let mut out = Vec::new();
        for arg in e.child(ARG_LIST).into_iter().flat_map(SyntaxNode::children).filter(|a| a.kind() == ARG) {
            if let Some(v) = arg.children().last() {
                out.push(self.expr(v));
            }
        }
        for lambda in e
            .children()
            .filter(|c| matches!(c.kind(), k if k == LAMBDA_EXPR || k == LABELED_EXPR || k == ANNOTATED_EXPR))
        {
            out.push(self.expr(lambda));
        }
        out
    }

    #[allow(clippy::too_many_lines, reason = "one arm per form of call")]
    fn call(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        let callee = unparen(callee);
        let ck = callee.kind();
        if ck == NAME_REF {
            let name = callee.text();
            let text = lossy(name);
            if let Some(var) = self.local(name) {
                let f = self.b.read_var(var, self.block);
                let args = self.args(e);
                return self.call_with(Callee::Value(f), args, at);
            }
            match text.as_str() {
                "requireNotNull" | "checkNotNull" => {
                    let args = self.args(e);
                    let Some(&x) = args.first() else { return self.opaque("call", args, at) };
                    let null = self.null(at);
                    let set = self.b.op(self.block, OpKind::Ne, vec![x, null], at);
                    self.require(set, at);
                    return x;
                }
                "require" | "check" | "assert" => {
                    let args = self.args(e);
                    let Some(&c) = args.first() else { return self.opaque("call", args, at) };
                    self.require(c, at);
                    return self.unit(at);
                }
                "error" | "TODO" => {
                    self.args(e);
                    self.throw(None, at);
                    return self.b.constant(self.block, Constant::Undef, at);
                }
                _ => {}
            }
            let args = self.args(e);
            if self.names.methods.contains(name)
                && let Some(this) = self.this
            {
                let selector = self.b.intern(&text);
                return self.call_with(Callee::Virtual { receiver: this, selector }, args, at);
            }
            if self.names.top.contains(name) || self.names.methods.contains(name) {
                let sym = self.b.intern(&format!(":{text}"));
                return self.call_with(Callee::Static(sym), args, at);
            }
            if name.first().is_some_and(u8::is_ascii_uppercase) {
                let obj = self.b.alloc(self.block, None, at);
                let sym = self.b.intern(&format!("{text}.<init>"));
                self.call_with(Callee::Static(sym), args, at);
                return obj;
            }
            let sym = self.b.intern(&text);
            return self.call_with(Callee::Static(sym), args, at);
        }
        if ck == DOT_EXPR || ck == SAFE_EXPR {
            let (Some(base), Some(name)) = (callee.first_child(), callee.last_token()) else {
                return self.opaque("call", Vec::new(), at);
            };
            let selector_text = lossy(name.text());
            if ck == DOT_EXPR && self.names_type(base) {
                let q = format!("{}.{selector_text}", compact(base));
                let args = self.args(e);
                let sym = self.b.intern(&q);
                return self.call_with(Callee::Static(sym), args, at);
            }
            let receiver = self.expr(base);
            self.chain_test(callee, receiver, at);
            if NULLABLE_RECEIVER.contains(&selector_text.as_str()) {
                if selector_text == "isNullOrEmpty" || selector_text == "isNullOrBlank" {
                    return self.is_null_or(receiver, &selector_text, at);
                }
                let mut args = vec![receiver];
                args.extend(self.args(e));
                let sym = self.b.intern(&format!("kotlin.{selector_text}"));
                return self.call_with(Callee::Static(sym), args, at);
            }
            let args = self.args(e);
            let selector = self.b.intern(&selector_text);
            return self.call_with(Callee::Virtual { receiver, selector }, args, at);
        }
        let f = self.expr(callee);
        let args = self.args(e);
        self.call_with(Callee::Value(f), args, at)
    }

    /// `x.isNullOrEmpty()`: true where `x` is null, else what the call says.
    fn is_null_or(&mut self, x: ValueId, name: &str, at: Span) -> ValueId {
        let result = self.b.new_var("<isnull>");
        let t = self.b.constant(self.block, Constant::Bool(true), at);
        self.b.write_var(result, self.block, t);
        let null = self.null(at);
        let test = self.b.op(self.block, OpKind::Eq, vec![x, null], at);
        let rest = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.branch(test, join, rest, at);
        self.b.seal(rest);
        self.block = rest;
        let sym = self.b.intern(&format!("kotlin.{name}"));
        let v = self.call_with(Callee::Static(sym), vec![x], at);
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    fn chain(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let exit = self.b.new_block(at);
        let result = self.b.new_var("<chain>");
        self.chains.push((exit, result));
        let v = if e.kind() == CALL_EXPR {
            self.call(e)
        } else if e.kind() == POSTFIX_EXPR {
            match e.first_child() {
                Some(i) => {
                    let v = self.expr(i);
                    self.b.intrinsic(self.block, "kt.nonnull", vec![v], at)
                }
                None => self.opaque("postfix", Vec::new(), at),
            }
        } else {
            self.access(e)
        };
        self.chains.pop();
        self.b.write_var(result, self.block, v);
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
        self.b.read_var(result, self.block)
    }

    fn chain_test(&mut self, node: SyntaxNode<'a>, value: ValueId, at: Span) {
        if node.kind() != SAFE_EXPR {
            return;
        }
        let Some(&(exit, result)) = self.chains.last() else { return };
        let null = self.null(at);
        let test = self.b.op(self.block, OpKind::Eq, vec![value, null], at);
        let on_null = self.b.new_block(at);
        let go = self.b.new_block(at);
        self.branch(test, on_null, go, at);
        self.b.seal(on_null);
        self.b.seal(go);
        self.block = on_null;
        // The `null` of a safe call is the null side of a test, not one written in the
        // code: an empty span says so to null flow.
        let n = self.null(Span::new(at.start, at.start));
        self.b.write_var(result, self.block, n);
        self.goto(exit, at);
        self.block = go;
    }
}

/// The text of a qualified name without whitespace.
fn compact(node: SyntaxNode<'_>) -> String {
    lossy(node.text()).split_whitespace().collect()
}

fn is_link(k: tx0_syntax::SyntaxKind) -> bool {
    k == DOT_EXPR || k == SAFE_EXPR || k == INDEX_EXPR || k == CALL_EXPR
}

fn is_bang(n: SyntaxNode<'_>) -> bool {
    n.kind() == POSTFIX_EXPR && n.child_token(BANG2).is_some()
}

/// Whether a node is the outermost link of a chain with a safe call in it.
fn chain_top(e: SyntaxNode<'_>) -> bool {
    if !is_link(e.kind()) && !is_bang(e) {
        return false;
    }
    let continues = e.parent().is_some_and(|p| {
        (is_link(p.kind()) || is_bang(p)) && p.first_child().is_some_and(|c| c.id() == e.id())
    });
    if continues {
        return false;
    }
    let mut node = Some(e);
    while let Some(n) = node.filter(|n| is_link(n.kind()) || is_bang(*n)) {
        if n.kind() == SAFE_EXPR {
            return true;
        }
        node = n.first_child();
    }
    false
}
