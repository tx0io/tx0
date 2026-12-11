//! Lowering Python functions to the shared IR, for the analyses of values across calls.
//!
//! Every `def` of a file, at any depth, becomes a [`Body`], keyed by its path in the file:
//! `handler`, `UserView.get`, `outer.inner`. Code at the top level of a module or a class
//! and lambdas are not lowered. Local variables, parameters and the variables of
//! comprehensions are SSA values. A method's first parameter is its receiver, unless the
//! method is a `staticmethod`.
//!
//! Names the function does not bind are globals, [`Place::Global`], named by what they
//! refer to: an import by its qualified name (`flask.request`, `.db.find`), a builtin as
//! `builtins.open`, a variable of the module or of an enclosing function by its name. A
//! call of a name that a `def` or `class` of the file binds is a static call of its path
//! after a `:`, as `:helper` or `:Repo.find`; a call of an imported name is a static call
//! of the qualified name; a call through an attribute is a virtual call of the attribute
//! on the object, which for a module is the module's global. Keyword arguments, `*args`
//! and `**kwargs` are arguments after the positional ones, in the order written.
//!
//! Attributes are [`Place::Field`], subscripts [`Place::Index`]. Literals of lists,
//! tuples, sets and dicts allocate and store their elements; a comprehension runs its
//! clauses once, in order. Strings are constants; an f-string is the sum of its parts. A
//! test of membership in a literal of string constants compares with its first element, so
//! that analyses see the allow-list. Conditional expressions and `and`/`or` combine their
//! operands without branching.
//!
//! Control flow follows `if`, `while`, `for` with their `else` clauses, `break`,
//! `continue`, `return`, `raise`, `with` and `match`. A `try` statement continues at its
//! handlers from where its body starts and where it ends, and runs its `finally` clause
//! once, after all of them. What nests deeper than a limit is lowered as an opaque value.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::HashMap;

use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_python::kind::*;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::scope::{BindingKind, ScopeKind, Scopes, Target};
use crate::syntax::string_value;

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// A lowered `def`.
#[derive(Debug)]
pub(crate) struct LoweredBody {
    pub(crate) node: NodeId,
    pub(crate) body: Body,
    /// `Class.method`, `function`, `outer.inner`.
    pub(crate) path: String,
    /// The class the function is a method of, if it takes a receiver.
    pub(crate) class: Option<String>,
}

/// The paths of the definitions of a file and the qualified names of its imports.
pub(crate) struct Names {
    /// The path of each `def` and `class`, by node.
    paths: HashMap<NodeId, String>,
}

impl Names {
    fn new(tree: &SyntaxTree) -> Self {
        let mut paths = HashMap::new();
        let mut stack: Vec<(SyntaxNode<'_>, String)> = vec![(tree.root(), String::new())];
        while let Some((node, prefix)) = stack.pop() {
            for child in node.children() {
                let k = child.kind();
                if k == FUNCTION_DEF || k == CLASS_DEF {
                    let Some(name) = child.child_token(IDENT) else { continue };
                    let name = String::from_utf8_lossy(name.text());
                    let path = if prefix.is_empty() { name.into_owned() } else { format!("{prefix}.{name}") };
                    paths.insert(child.id(), path.clone());
                    stack.push((child, path));
                } else if k != LAMBDA_EXPR {
                    stack.push((child, prefix.clone()));
                }
            }
        }
        Self { paths }
    }

    pub(crate) fn path(&self, node: NodeId) -> Option<&str> {
        self.paths.get(&node).map(String::as_str)
    }
}

/// The qualified name an `IMPORT_ALIAS` binds: `os` for `import os.path`, `os.path` for
/// `import os.path as p`, `flask.request` for `from flask import request`, `.db.find` for
/// `from .db import find`.
pub(crate) fn import_qual(alias: SyntaxNode<'_>) -> Option<String> {
    let stmt = alias.parent()?;
    let text = |n: SyntaxNode<'_>| -> String {
        n.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect::<String>()
    };
    if stmt.kind() == IMPORT_STMT {
        let dotted = text(alias.child(DOTTED_NAME)?);
        if alias.child_token(AS_KW).is_some() {
            return Some(dotted);
        }
        return Some(dotted.split('.').next().unwrap_or(&dotted).to_owned());
    }
    if stmt.kind() != IMPORT_FROM_STMT {
        return None;
    }
    let mut module = String::new();
    for element in stmt.elements() {
        if let Some(token) = element.into_token() {
            match token.kind() {
                DOT => module.push('.'),
                ELLIPSIS => module.push_str("..."),
                IMPORT_KW => break,
                _ => {}
            }
        } else if let Some(node) = element.into_node()
            && node.kind() == DOTTED_NAME
        {
            module.push_str(&text(node));
        }
    }
    let name = alias.child_token(IDENT)?;
    let name = String::from_utf8_lossy(name.text());
    if module.ends_with('.') { Some(format!("{module}{name}")) } else { Some(format!("{module}.{name}")) }
}

/// What a lowering is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    /// Taint: only `def`s that make a call; `and`, `or` and conditional expressions combine
    /// their operands without branching, and `assert` is an expression.
    Taint,
    /// Nullness and other analyses of values: every `def`; `and`, `or` and conditional
    /// expressions branch, so that `x and x.y` reads `x.y` only where `x` is true, and
    /// `assert c` continues only where `c` holds.
    Values,
}

/// Lowers every `def` of a file that makes a call.
pub(crate) fn lower_file(tree: &SyntaxTree, scopes: &Scopes<'_>) -> (Vec<LoweredBody>, Names) {
    lower_file_as(tree, scopes, Mode::Taint)
}

/// Lowers the `def`s of a file for `mode`.
pub(crate) fn lower_file_as(tree: &SyntaxTree, scopes: &Scopes<'_>, mode: Mode) -> (Vec<LoweredBody>, Names) {
    let names = Names::new(tree);
    let mut out = Vec::new();
    for node in tree.root().descendants() {
        if node.kind() != FUNCTION_DEF {
            continue;
        }
        let Some(path) = names.path(node.id()) else { continue };
        let Some(block) = node.child(BLOCK) else { continue };
        if mode == Mode::Taint && !block.descendants().any(|d| d.kind() == CALL_EXPR) {
            continue;
        }
        let class = method_class(node, &names);
        let body = Fn::lower(scopes, &names, node, path, class.is_some(), mode);
        out.push(LoweredBody { node: node.id(), body, path: path.to_owned(), class });
    }
    (out, names)
}

/// The path of the class a `def` is a method of, if it takes a receiver: it is written
/// directly in the class body and is not a `staticmethod`.
fn method_class(def: SyntaxNode<'_>, names: &Names) -> Option<String> {
    let class = def.parent().filter(|b| b.kind() == BLOCK)?.parent().filter(|c| c.kind() == CLASS_DEF)?;
    let static_ = def
        .children()
        .filter(|d| d.kind() == DECORATOR)
        .any(|d| d.first_child().is_some_and(|e| e.kind() == NAME && e.text() == b"staticmethod"));
    if static_ {
        return None;
    }
    names.path(class.id()).map(str::to_owned)
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// What a name refers to, for the body being lowered.
#[derive(Clone, Debug)]
enum Role {
    Local(Var),
    /// A `def` or `class` of the file, by path.
    Def(String),
    /// An import, by qualified name.
    Import(String),
    Builtin(&'static str),
    /// A variable of the module or of an enclosing function, or a name bound nowhere.
    Global(String),
}

struct Fn<'s, 'a> {
    b: Builder,
    scopes: &'s Scopes<'a>,
    names: &'s Names,
    func: SyntaxNode<'a>,
    vars: HashMap<(NodeId, &'a [u8]), Var>,
    roles: HashMap<(NodeId, &'a [u8]), Role>,
    block: BlockId,
    /// Where `continue` and `break` go, innermost last.
    loops: Vec<(BlockId, BlockId)>,
    depth: u32,
    mode: Mode,
}

impl<'s, 'a> Fn<'s, 'a> {
    fn lower(
        scopes: &'s Scopes<'a>,
        names: &'s Names,
        def: SyntaxNode<'a>,
        path: &str,
        method: bool,
        mode: Mode,
    ) -> Body {
        let kind = if method { BodyKind::Method } else { BodyKind::Function };
        let b = Builder::new(FuncKey { package: "".into(), path: path.into() }, kind, span(def));
        let mut f = Fn {
            b,
            scopes,
            names,
            func: def,
            vars: HashMap::new(),
            roles: HashMap::new(),
            block: BlockId::ENTRY,
            loops: Vec::new(),
            depth: 0,
            mode,
        };
        f.params(def, method);
        if let Some(block) = def.child(BLOCK) {
            f.stmts(block);
        }
        if !f.b.is_terminated(f.block) {
            let none = f.b.constant(f.block, Constant::Null, span(def));
            f.b.terminate(f.block, Terminator::Return(vec![none]), span(def));
        }
        if let Ok(body) = f.b.finish() {
            body
        } else {
            // Not expected; an empty body keeps the analyses going.
            let mut b = Builder::new(FuncKey { package: "".into(), path: path.into() }, kind, span(def));
            b.set_flag(BodyFlags::OPAQUE);
            let none = b.constant(BlockId::ENTRY, Constant::Null, span(def));
            b.terminate(BlockId::ENTRY, Terminator::Return(vec![none]), span(def));
            b.finish().unwrap_or_else(|_| unreachable!("a body with one returning block is valid"))
        }
    }

    fn params(&mut self, def: SyntaxNode<'a>, method: bool) {
        let Some(list) = def.child(PARAMETERS) else { return };
        let mut first = true;
        for p in list.children() {
            let kind = match p.kind() {
                PARAM if first && method => ParamKind::Receiver,
                PARAM => ParamKind::Positional,
                STAR_PARAM | DOUBLE_STAR_PARAM => ParamKind::Rest,
                _ => continue,
            };
            first = false;
            let Some(ident) = p.child_token(IDENT) else { continue };
            let text = String::from_utf8_lossy(ident.text()).into_owned();
            let at = ident.text_range();
            let v = self.b.add_param(&text, kind, Span::new(at.start, at.end));
            let var = self.var(self.func.id(), ident.text());
            self.b.write_var(var, BlockId::ENTRY, v);
        }
    }

    fn var(&mut self, scope: NodeId, name: &'a [u8]) -> Var {
        if let Some(&v) = self.vars.get(&(scope, name)) {
            return v;
        }
        let v = self.b.new_var(&String::from_utf8_lossy(name));
        self.vars.insert((scope, name), v);
        v
    }

    /// Whether a scope is the function's own or a comprehension inside it.
    fn own_scope(&self, kind: ScopeKind, node: SyntaxNode<'_>) -> bool {
        if node == self.func {
            return true;
        }
        if kind != ScopeKind::Comprehension {
            return false;
        }
        let (inner, outer) = (node.text_range(), self.func.text_range());
        inner.start >= outer.start && inner.end <= outer.end
    }

    fn role(&mut self, name: SyntaxNode<'a>) -> Role {
        let Some(ident) = name.first_token() else { return Role::Global(String::new()) };
        match self.scopes.resolve(name) {
            Target::Variable(var) => {
                let key = (var.scope.node.id(), var.name);
                if let Some(r) = self.roles.get(&key) {
                    return r.clone();
                }
                let bindings: Vec<_> = self.scopes.bindings(var).collect();
                let def = bindings
                    .iter()
                    .find(|b| matches!(b.kind, BindingKind::Function | BindingKind::Class))
                    .and_then(|b| self.names.path(b.node.id()));
                let all_defs = !bindings.is_empty()
                    && bindings.iter().all(|b| matches!(b.kind, BindingKind::Function | BindingKind::Class));
                // A name bound only by imports is the import, also where a function imports
                // it itself (`from fastapi.responses import FileResponse` in a handler).
                let role = if all_defs && let Some(path) = def {
                    Role::Def(path.to_owned())
                } else if bindings.iter().all(|b| b.kind == BindingKind::Import)
                    && let Some(q) = bindings.first().and_then(|b| import_qual(b.node))
                {
                    Role::Import(q)
                } else if self.own_scope(var.scope.kind, var.scope.node) {
                    Role::Local(self.var(key.0, key.1))
                } else if var.scope.kind == ScopeKind::Module {
                    Role::Global(String::from_utf8_lossy(var.name).into_owned())
                } else {
                    let outer = self.names.path(var.scope.node.id()).unwrap_or("");
                    Role::Global(format!("{outer}:{}", String::from_utf8_lossy(var.name)))
                };
                self.roles.insert(key, role.clone());
                role
            }
            Target::Builtin(b) => Role::Builtin(b),
            Target::Unknown => Role::Global(String::from_utf8_lossy(ident.text()).into_owned()),
        }
    }

    // Blocks.

    fn new_block(&mut self, at: Span) -> BlockId {
        self.b.new_block(at)
    }

    fn goto(&mut self, target: BlockId, at: Span) {
        if !self.b.is_terminated(self.block) {
            self.b.terminate(self.block, Terminator::Goto(Edge::to(target)), at);
        }
    }

    /// Continues in a block no code reaches, after a jump.
    fn dead(&mut self, at: Span) {
        let block = self.new_block(at);
        self.b.seal(block);
        self.block = block;
    }

    fn choice(&mut self, at: Span) -> ValueId {
        self.b.intrinsic(self.block, "py.choice", Vec::new(), at)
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

    // Statements.

    fn stmts(&mut self, block: SyntaxNode<'a>) {
        for stmt in block.children() {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: SyntaxNode<'a>) {
        if self.depth >= MAX_DEPTH {
            self.b.set_flag(BodyFlags::OPAQUE);
            return;
        }
        self.depth += 1;
        self.stmt_inner(stmt);
        self.depth -= 1;
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of statement")]
    fn stmt_inner(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        match stmt.kind() {
            ASSERT_STMT if self.mode == Mode::Values => {
                if let Some(e) = stmt.first_child() {
                    let ok = self.new_block(at);
                    let fail = self.new_block(at);
                    self.cond(e, ok, fail, at);
                    self.b.seal(ok);
                    self.b.seal(fail);
                    self.block = fail;
                    let error = self.global("builtins.AssertionError", at);
                    self.b.terminate(fail, Terminator::Throw(error), at);
                    self.block = ok;
                }
            }
            EXPR_STMT if self.mode == Mode::Values && stmt.first_child().is_some_and(exits) => {
                if let Some(e) = stmt.first_child() {
                    let v = self.expr(e);
                    if !self.b.is_terminated(self.block) {
                        self.b.terminate(self.block, Terminator::Throw(v), at);
                    }
                    self.dead(at);
                }
            }
            EXPR_STMT | ASSERT_STMT => {
                if let Some(e) = stmt.first_child() {
                    self.expr(e);
                }
            }
            ASSIGN_STMT => {
                let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
                if let Some((value, targets)) = parts.split_last() {
                    let v = self.expr(*value);
                    for t in targets {
                        self.assign(*t, v);
                    }
                }
            }
            ANN_ASSIGN_STMT => {
                let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
                if stmt.child_token(EQ).is_some()
                    && let (Some(target), Some(value)) = (parts.first(), parts.get(2))
                {
                    let v = self.expr(*value);
                    self.assign(*target, v);
                }
            }
            AUG_ASSIGN_STMT => {
                let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
                if let [target, value] = parts.as_slice() {
                    let old = self.expr(*target);
                    let v = self.expr(*value);
                    let op = stmt
                        .child_tokens()
                        .find_map(|t| aug_op(t.kind()))
                        .unwrap_or(OpKind::Opaque(self.b.intern("augmented")));
                    let new = self.b.op(self.block, op, vec![old, v], at);
                    self.assign(*target, new);
                }
            }
            RETURN_STMT => {
                let v = match stmt.first_child() {
                    Some(e) => self.expr(e),
                    None => self.b.constant(self.block, Constant::Null, at),
                };
                if !self.b.is_terminated(self.block) {
                    self.b.terminate(self.block, Terminator::Return(vec![v]), at);
                }
                self.dead(at);
            }
            RAISE_STMT => {
                let v = match stmt.first_child() {
                    Some(e) => self.expr(e),
                    None => self.b.constant(self.block, Constant::Null, at),
                };
                if !self.b.is_terminated(self.block) {
                    self.b.terminate(self.block, Terminator::Throw(v), at);
                }
                self.dead(at);
            }
            BREAK_STMT | CONTINUE_STMT => {
                if let Some(&(head, exit)) = self.loops.last() {
                    let target = if stmt.kind() == BREAK_STMT { exit } else { head };
                    self.goto(target, at);
                    self.dead(at);
                }
            }
            IF_STMT => self.if_stmt(stmt),
            WHILE_STMT => self.while_stmt(stmt),
            FOR_STMT => self.for_stmt(stmt),
            TRY_STMT => self.try_stmt(stmt),
            WITH_STMT => {
                for item in stmt.children().filter(|c| c.kind() == WITH_ITEM) {
                    let mut parts = item.children();
                    let Some(e) = parts.next() else { continue };
                    let v = self.expr(e);
                    if let Some(target) = parts.next() {
                        let entered = self.b.intrinsic(self.block, "py.enter", vec![v], span(item));
                        self.assign(target, entered);
                    }
                }
                if let Some(block) = stmt.child(BLOCK) {
                    self.stmts(block);
                }
            }
            MATCH_STMT => self.match_stmt(stmt),
            IMPORT_STMT | IMPORT_FROM_STMT => {
                for alias in stmt.children().filter(|c| c.kind() == IMPORT_ALIAS) {
                    let Some(q) = import_qual(alias) else { continue };
                    let Some(local) =
                        alias.child_tokens().filter(|t| t.kind() == IDENT).last().or_else(|| {
                            alias
                                .child(DOTTED_NAME)
                                .and_then(|d| d.child_tokens().find(|t| t.kind() == IDENT))
                        })
                    else {
                        continue;
                    };
                    let scope = self.func.id();
                    let var = self.var(scope, local.text());
                    let sym = self.b.intern(&q);
                    let v = self.b.load(self.block, Place::Global(sym), span(alias));
                    self.b.write_var(var, self.block, v);
                }
            }
            _ => {}
        }
    }

    fn if_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut arms: Vec<(SyntaxNode<'a>, Option<SyntaxNode<'a>>)> = Vec::new();
        let mut otherwise = None;
        for clause in std::iter::once(stmt).chain(stmt.children()) {
            match clause.kind() {
                IF_STMT | ELIF_CLAUSE => {
                    if let Some(cond) = clause.first_child() {
                        arms.push((cond, clause.child(BLOCK)));
                    }
                }
                ELSE_CLAUSE => otherwise = clause.child(BLOCK),
                _ => {}
            }
        }
        let join = self.new_block(at);
        for (cond, block) in arms {
            let (then, else_) = if self.mode == Mode::Values {
                let then = self.new_block(at);
                let else_ = self.new_block(at);
                self.cond(cond, then, else_, at);
                (then, else_)
            } else {
                let c = self.expr(cond);
                let then = self.new_block(at);
                let else_ = self.new_block(at);
                self.branch(c, then, else_, at);
                (then, else_)
            };
            self.b.seal(then);
            self.b.seal(else_);
            self.block = then;
            if let Some(block) = block {
                self.stmts(block);
            }
            self.goto(join, at);
            self.block = else_;
        }
        if let Some(block) = otherwise {
            self.stmts(block);
        }
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
    }

    fn while_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let head = self.new_block(at);
        self.goto(head, at);
        self.block = head;
        let (body, other, exit) = match stmt.first_child() {
            Some(cond) if self.mode == Mode::Values => {
                let body = self.new_block(at);
                let other = self.new_block(at);
                let exit = self.new_block(at);
                self.cond(cond, body, other, at);
                (body, other, exit)
            }
            first => {
                let c = match first {
                    Some(cond) => self.expr(cond),
                    None => self.choice(at),
                };
                let body = self.new_block(at);
                let other = self.new_block(at);
                let exit = self.new_block(at);
                self.branch(c, body, other, at);
                (body, other, exit)
            }
        };
        self.b.seal(body);
        self.block = body;
        self.loops.push((head, exit));
        if let Some(block) = stmt.child(BLOCK) {
            self.stmts(block);
        }
        self.loops.pop();
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(other);
        self.block = other;
        if let Some(block) = stmt.child(ELSE_CLAUSE).and_then(|e| e.child(BLOCK)) {
            self.stmts(block);
        }
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
    }

    fn for_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut parts = stmt.children();
        let (Some(target), Some(iter)) = (parts.next(), parts.next()) else { return };
        let it = self.expr(iter);
        let head = self.new_block(at);
        self.goto(head, at);
        self.block = head;
        let more = self.b.intrinsic(self.block, "py.more", vec![it], at);
        let body = self.new_block(at);
        let other = self.new_block(at);
        let exit = self.new_block(at);
        self.branch(more, body, other, at);
        self.b.seal(body);
        self.block = body;
        let element = self.b.intrinsic(self.block, "py.next", vec![it], span(target));
        self.assign(target, element);
        self.loops.push((head, exit));
        if let Some(block) = stmt.child(BLOCK) {
            self.stmts(block);
        }
        self.loops.pop();
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(other);
        self.block = other;
        if let Some(block) = stmt.child(ELSE_CLAUSE).and_then(|e| e.child(BLOCK)) {
            self.stmts(block);
        }
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
    }

    fn try_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let body = self.new_block(at);
        let handlers = self.new_block(at);
        let c = self.choice(at);
        self.branch(c, body, handlers, at);
        self.b.seal(body);
        self.block = body;
        if let Some(block) = stmt.child(BLOCK) {
            self.stmts(block);
        }
        let join = self.new_block(at);
        let normal = self.new_block(at);
        let c = self.choice(at);
        self.branch(c, normal, handlers, at);
        self.b.seal(handlers);
        self.b.seal(normal);
        self.block = normal;
        if let Some(block) = stmt.child(ELSE_CLAUSE).and_then(|e| e.child(BLOCK)) {
            self.stmts(block);
        }
        self.goto(join, at);
        self.block = handlers;
        for clause in stmt.children().filter(|c| c.kind() == EXCEPT_CLAUSE) {
            let this = self.new_block(span(clause));
            let next = self.new_block(span(clause));
            let c = self.choice(at);
            self.branch(c, this, next, at);
            self.b.seal(this);
            self.b.seal(next);
            self.block = this;
            if let Some(types) = clause.children().find(|c| c.kind() != BLOCK) {
                self.expr(types);
            }
            if let Some(name) = clause.child_tokens().filter(|t| t.kind() == IDENT).last()
                && clause.child_token(AS_KW).is_some()
                && let Target::Variable(var) = self.scopes.resolve_token(name)
            {
                let var = self.var(var.scope.node.id(), var.name);
                let e = self.b.intrinsic(self.block, "py.caught", Vec::new(), span(clause));
                self.b.write_var(var, self.block, e);
            }
            if let Some(block) = clause.child(BLOCK) {
                self.stmts(block);
            }
            self.goto(join, at);
            self.block = next;
        }
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        if let Some(block) = stmt.child(FINALLY_CLAUSE).and_then(|e| e.child(BLOCK)) {
            self.stmts(block);
        }
    }

    fn match_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let Some(subject) = stmt.first_child() else { return };
        let v = self.expr(subject);
        let join = self.new_block(at);
        let cases: Vec<SyntaxNode<'a>> = stmt
            .child(MATCH_BLOCK)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|c| c.kind() == CASE_CLAUSE)
            .collect();
        for case in cases {
            let this = self.new_block(span(case));
            let next = self.new_block(span(case));
            let c = self.choice(at);
            self.branch(c, this, next, at);
            self.b.seal(this);
            self.b.seal(next);
            self.block = this;
            for pattern in case.descendants() {
                if !matches!(
                    pattern.kind(),
                    CAPTURE_PATTERN | AS_PATTERN | STAR_PATTERN | DOUBLE_STAR_PATTERN
                ) {
                    continue;
                }
                let Some(name) = pattern.child_tokens().filter(|t| t.kind() == IDENT).last() else {
                    continue;
                };
                if let Target::Variable(var) = self.scopes.resolve_token(name) {
                    let var = self.var(var.scope.node.id(), var.name);
                    let part = self.b.load(self.block, Place::Index { base: v, key: None }, span(pattern));
                    self.b.write_var(var, self.block, part);
                }
            }
            if let Some(guard) = case.child(GUARD).and_then(tx0_syntax::SyntaxNode::first_child) {
                self.expr(guard);
            }
            if let Some(block) = case.child(BLOCK) {
                self.stmts(block);
            }
            self.goto(join, at);
            self.block = next;
        }
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
    }

    // Assignment.

    fn assign(&mut self, target: SyntaxNode<'a>, value: ValueId) {
        let at = span(target);
        match target.kind() {
            NAME => match self.role(target) {
                Role::Local(var) => self.b.write_var(var, self.block, value),
                Role::Global(name) | Role::Import(name) | Role::Def(name) => {
                    let sym = self.b.intern(&name);
                    self.b.store(self.block, Place::Global(sym), value, at);
                }
                Role::Builtin(_) => {}
            },
            ATTRIBUTE_EXPR => {
                if let (Some(base), Some(field)) = (target.first_child(), target.child_token(IDENT)) {
                    let base = self.expr(base);
                    let field = self.b.intern(&String::from_utf8_lossy(field.text()));
                    self.b.store(self.block, Place::Field { base, field }, value, at);
                }
            }
            SUBSCRIPT_EXPR => {
                let mut parts = target.children();
                if let Some(base) = parts.next() {
                    let base = self.expr(base);
                    let key = parts.next().map(|k| self.expr(k));
                    self.b.store(self.block, Place::Index { base, key }, value, at);
                }
            }
            TUPLE_EXPR | LIST_EXPR => {
                for element in target.children() {
                    let part =
                        self.b.load(self.block, Place::Index { base: value, key: None }, span(element));
                    self.assign(element, part);
                }
            }
            PAREN_EXPR | STARRED_EXPR => {
                if let Some(inner) = target.first_child() {
                    self.assign(inner, value);
                }
            }
            _ => {}
        }
    }

    // Expressions.

    fn expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        if self.depth >= MAX_DEPTH {
            self.b.set_flag(BodyFlags::OPAQUE);
            let sym = self.b.intern("deep");
            return self.b.op(self.block, OpKind::Opaque(sym), Vec::new(), span(e));
        }
        self.depth += 1;
        let v = self.expr_inner(e);
        self.depth -= 1;
        v
    }

    fn opaque(&mut self, name: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        let sym = self.b.intern(name);
        self.b.op(self.block, OpKind::Opaque(sym), args, at)
    }

    fn global(&mut self, name: &str, at: Span) -> ValueId {
        let sym = self.b.intern(name);
        self.b.load(self.block, Place::Global(sym), at)
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expr_inner(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        match e.kind() {
            NAME => match self.role(e) {
                Role::Local(var) => self.b.read_var(var, self.block),
                Role::Def(path) => {
                    let sym = self.b.intern(&format!(":{path}"));
                    self.b.constant(self.block, Constant::Func(sym), at)
                }
                Role::Import(q) | Role::Global(q) => self.global(&q, at),
                Role::Builtin(name) => self.global(&format!("builtins.{name}"), at),
            },
            LITERAL => {
                let value = match e.first_token().map(|t| (t.kind(), t.text())) {
                    Some((TRUE_KW, _)) => Constant::Bool(true),
                    Some((FALSE_KW, _)) => Constant::Bool(false),
                    Some((INT, text)) => {
                        let text = String::from_utf8_lossy(text).replace('_', "");
                        text.parse::<i64>().map_or_else(|_| Constant::Number(text.into()), Constant::Int)
                    }
                    Some((FLOAT | IMAG, text)) => Constant::Number(String::from_utf8_lossy(text).into()),
                    _ => Constant::Null,
                };
                self.b.constant(self.block, value, at)
            }
            STRING_LIT => self.string(e),
            PAREN_EXPR | AWAIT_EXPR | STARRED_EXPR | DOUBLE_STARRED_EXPR => match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.b.alloc(self.block, None, at),
            },
            TUPLE_EXPR | LIST_EXPR | SET_EXPR => {
                let list = self.b.alloc(self.block, None, at);
                for element in e.children() {
                    let v = self.expr(element);
                    self.b.store(self.block, Place::Index { base: list, key: None }, v, span(element));
                }
                list
            }
            DICT_EXPR => {
                let dict = self.b.alloc(self.block, None, at);
                for entry in e.children() {
                    if entry.kind() == DICT_ENTRY {
                        let mut parts = entry.children();
                        let key = parts.next().map(|k| self.expr(k));
                        if let Some(value) = parts.next() {
                            let v = self.expr(value);
                            self.b.store(self.block, Place::Index { base: dict, key }, v, span(entry));
                        }
                    } else {
                        let v = self.expr(entry);
                        self.b.store(self.block, Place::Index { base: dict, key: None }, v, span(entry));
                    }
                }
                dict
            }
            LIST_COMP | SET_COMP | DICT_COMP | GENERATOR_EXPR => {
                let out = self.b.alloc(self.block, None, at);
                // The elements are evaluated only where every filter holds.
                let skip = (self.mode == Mode::Values).then(|| self.new_block(at));
                for clause in e.children() {
                    match clause.kind() {
                        COMP_FOR => {
                            let mut parts = clause.children();
                            if let (Some(target), Some(iter)) = (parts.next(), parts.next()) {
                                let it = self.expr(iter);
                                let element = self.b.intrinsic(self.block, "py.next", vec![it], span(target));
                                self.assign(target, element);
                            }
                        }
                        COMP_IF => {
                            if let Some(c) = clause.first_child() {
                                if let Some(skip) = skip {
                                    let then = self.new_block(at);
                                    self.cond(c, then, skip, at);
                                    self.b.seal(then);
                                    self.block = then;
                                } else {
                                    self.expr(c);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                for element in e.children().filter(|c| !matches!(c.kind(), COMP_FOR | COMP_IF)) {
                    if element.kind() == DICT_ENTRY {
                        let mut parts = element.children();
                        let key = parts.next().map(|k| self.expr(k));
                        if let Some(value) = parts.next() {
                            let v = self.expr(value);
                            self.b.store(self.block, Place::Index { base: out, key }, v, span(element));
                        }
                    } else {
                        let v = self.expr(element);
                        self.b.store(self.block, Place::Index { base: out, key: None }, v, span(element));
                    }
                }
                if let Some(skip) = skip {
                    self.goto(skip, at);
                    self.b.seal(skip);
                    self.block = skip;
                }
                out
            }
            ATTRIBUTE_EXPR => {
                let (Some(base), Some(field)) = (e.first_child(), e.child_token(IDENT)) else {
                    return self.opaque("attribute", Vec::new(), at);
                };
                let base = self.expr(base);
                let field = self.b.intern(&String::from_utf8_lossy(field.text()));
                self.b.load(self.block, Place::Field { base, field }, at)
            }
            SUBSCRIPT_EXPR => {
                let mut parts = e.children();
                let Some(base) = parts.next() else { return self.opaque("subscript", Vec::new(), at) };
                let base = self.expr(base);
                let key = parts.next().map(|k| self.expr(k));
                self.b.load(self.block, Place::Index { base, key }, at)
            }
            SLICE => {
                let parts: Vec<ValueId> = e.children().map(|p| self.expr(p)).collect();
                self.b.op(self.block, OpKind::Slice, parts, at)
            }
            CALL_EXPR => self.call(e),
            BINARY_EXPR => {
                let parts: Vec<SyntaxNode<'a>> = e.children().collect();
                let [l, r] = parts.as_slice() else { return self.opaque("binary", Vec::new(), at) };
                if self.mode == Mode::Values {
                    let logic = e.child_tokens().find_map(|t| match t.kind() {
                        AND_KW => Some(true),
                        OR_KW => Some(false),
                        _ => None,
                    });
                    if let Some(and) = logic {
                        return self.short_circuit(*l, *r, and, at);
                    }
                }
                let op = e.child_tokens().find_map(|t| binary_op(t.kind())).unwrap_or(OpKind::Or);
                let l = self.expr(*l);
                let r = self.expr(*r);
                self.b.op(self.block, op, vec![l, r], at)
            }
            UNARY_EXPR => {
                let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
                let v = self.expr(inner);
                let op = match e.first_token().map(tx0_syntax::SyntaxToken::kind) {
                    Some(NOT_KW) => OpKind::Not,
                    Some(MINUS) => OpKind::Neg,
                    Some(TILDE) => OpKind::BitNot,
                    _ => return v,
                };
                self.b.op(self.block, op, vec![v], at)
            }
            COMPARE_EXPR => self.compare(e),
            CONDITIONAL_EXPR if self.mode == Mode::Values => {
                let parts: Vec<SyntaxNode<'a>> = e.children().collect();
                match parts.as_slice() {
                    [a, c, b] => self.select(*c, *a, *b, at),
                    _ => self.opaque("conditional", Vec::new(), at),
                }
            }
            CONDITIONAL_EXPR => {
                let parts: Vec<SyntaxNode<'a>> = e.children().collect();
                let values: Vec<ValueId> = parts.iter().map(|p| self.expr(*p)).collect();
                match values.as_slice() {
                    [a, _, b] => self.b.op(self.block, OpKind::Or, vec![*a, *b], at),
                    _ => self.opaque("conditional", values, at),
                }
            }
            NAMED_EXPR => {
                let mut parts = e.children();
                let (Some(target), Some(value)) = (parts.next(), parts.next()) else {
                    return self.opaque("named", Vec::new(), at);
                };
                let v = self.expr(value);
                self.assign(target, v);
                v
            }
            YIELD_EXPR => {
                if let Some(inner) = e.first_child() {
                    self.expr(inner);
                }
                self.opaque("yield", Vec::new(), at)
            }
            _ => self.opaque("expression", Vec::new(), at),
        }
    }

    /// `l and r` or `l or r` with a branch: the result is `l` where it decides, else `r`.
    fn short_circuit(&mut self, l: SyntaxNode<'a>, r: SyntaxNode<'a>, and: bool, at: Span) -> ValueId {
        let result = self.b.new_var("<logic>");
        let left = self.expr(l);
        self.b.write_var(result, self.block, left);
        let right = self.new_block(at);
        let join = self.new_block(at);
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

    /// Branches on a condition: to `then` where it holds, else to `else_`. `and`, `or`
    /// and `not` become branches of their own, so that what each operand tells about
    /// values holds where the code continues. The targets are sealed by the caller.
    fn cond(&mut self, e: SyntaxNode<'a>, then: BlockId, else_: BlockId, at: Span) {
        let mut e = e;
        while e.kind() == PAREN_EXPR {
            match e.first_child() {
                Some(inner) => e = inner,
                None => break,
            }
        }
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
        if e.kind() == BINARY_EXPR {
            let parts: Vec<SyntaxNode<'a>> = e.children().collect();
            let logic = e.child_tokens().find_map(|t| match t.kind() {
                AND_KW => Some(true),
                OR_KW => Some(false),
                _ => None,
            });
            if let ([l, r], Some(and)) = (parts.as_slice(), logic) {
                let mid = self.new_block(at);
                if and {
                    self.cond(*l, mid, else_, at);
                } else {
                    self.cond(*l, then, mid, at);
                }
                self.b.seal(mid);
                self.block = mid;
                self.cond(*r, then, else_, at);
                return true;
            }
        }
        if e.kind() == UNARY_EXPR
            && e.first_token().map(tx0_syntax::SyntaxToken::kind) == Some(NOT_KW)
            && let Some(inner) = e.first_child()
        {
            self.cond(inner, else_, then, at);
            return true;
        }
        false
    }

    /// `a if c else b` with a branch.
    fn select(&mut self, c: SyntaxNode<'a>, a: SyntaxNode<'a>, b: SyntaxNode<'a>, at: Span) -> ValueId {
        let result = self.b.new_var("<select>");
        let then = self.new_block(at);
        let else_ = self.new_block(at);
        let join = self.new_block(at);
        self.cond(c, then, else_, at);
        self.b.seal(then);
        self.b.seal(else_);
        self.block = then;
        let v = self.expr(a);
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.block = else_;
        let v = self.expr(b);
        self.b.write_var(result, self.block, v);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    fn string(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        if e.first_child().is_none() {
            let bytes = string_value(e).map_or_else(|| e.text().to_vec(), |v| v.value);
            return self.b.constant(self.block, Constant::Str(bytes.into()), at);
        }
        let mut parts: Vec<ValueId> = Vec::new();
        let mut text: Vec<u8> = Vec::new();
        for element in e.elements() {
            if let Some(token) = element.into_token() {
                if token.kind() == STRING
                    && let Some((_, _, body)) = crate::syntax::string_parts(token.text())
                {
                    text.extend_from_slice(body);
                }
                continue;
            }
            let Some(node) = element.into_node() else { continue };
            if node.kind() != FSTRING && node.kind() != TSTRING {
                continue;
            }
            for piece in node.elements() {
                if let Some(token) = piece.into_token() {
                    if matches!(token.kind(), FSTRING_MIDDLE | TSTRING_MIDDLE) {
                        text.extend_from_slice(token.text());
                    }
                    continue;
                }
                let Some(field) = piece.into_node().filter(|n| n.kind() == REPLACEMENT_FIELD) else {
                    continue;
                };
                if !text.is_empty() {
                    let c = self.b.constant(self.block, Constant::Str(std::mem::take(&mut text).into()), at);
                    parts.push(c);
                } else if parts.is_empty() {
                    // The sum starts with a value: an empty constant keeps prefixes apart.
                    let c = self.b.constant(self.block, Constant::Str(Box::default()), at);
                    parts.push(c);
                }
                if let Some(inner) = field.children().find(|c| c.kind() != FORMAT_SPEC) {
                    let v = self.expr(inner);
                    parts.push(v);
                }
            }
        }
        if !text.is_empty() || parts.is_empty() {
            let c = self.b.constant(self.block, Constant::Str(text.into()), at);
            parts.push(c);
        }
        if parts.len() == 1 {
            return parts[0];
        }
        self.b.op(self.block, OpKind::Add, parts, at)
    }

    fn compare(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let parts: Vec<SyntaxNode<'a>> = e.children().collect();
        let (Some(&left), Some(&right)) = (parts.first(), parts.get(1)) else {
            return self.opaque("compare", Vec::new(), at);
        };
        let tokens: Vec<_> = e.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
        let negated = tokens.contains(&NOT_KW) || tokens.contains(&BANG_EQ);
        let membership = tokens.contains(&IN_KW);
        let l = self.expr(left);
        for extra in parts.iter().skip(2) {
            self.expr(*extra);
        }
        // `x in ("a", "b")`: compared with the first constant, for analyses of checks.
        if membership
            && matches!(right.kind(), TUPLE_EXPR | LIST_EXPR | SET_EXPR)
            && right.children().count() > 0
            && right.children().all(|c| c.kind() == STRING_LIT && c.first_child().is_none())
            && let Some(first) = right.first_child()
        {
            let c = self.string(first);
            let op = if negated { OpKind::Ne } else { OpKind::Eq };
            return self.b.op(self.block, op, vec![l, c], at);
        }
        // `x in ALLOWED_HOSTS`, `x not in self.KINDS`: membership in a constant named in
        // capitals, an allow-list as the literal one above.
        let named = match right.kind() {
            NAME => Some(right.text()),
            ATTRIBUTE_EXPR => right.child_token(IDENT).map(tx0_syntax::SyntaxToken::text),
            _ => None,
        };
        if membership
            && let Some(name) = named.filter(|n| {
                n.len() > 1 && n.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
            })
        {
            self.expr(right);
            let c = self.b.constant(self.block, Constant::Str(name.to_vec().into()), at);
            let op = if negated { OpKind::Ne } else { OpKind::Eq };
            return self.b.op(self.block, op, vec![l, c], at);
        }
        let r = self.expr(right);
        let op = match tokens.iter().find(|k| !matches!(**k, NOT_KW)) {
            Some(&LT) => OpKind::Lt,
            Some(&GT) => OpKind::Gt,
            Some(&LT_EQ) => OpKind::Le,
            Some(&GT_EQ) => OpKind::Ge,
            _ if negated => OpKind::Ne,
            _ => OpKind::Eq,
        };
        self.b.op(self.block, op, vec![l, r], at)
    }

    fn call(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        let callee =
            if callee.kind() == PAREN_EXPR { callee.first_child().unwrap_or(callee) } else { callee };
        let target = match callee.kind() {
            NAME => match self.role(callee) {
                Role::Def(path) => Callee::Static(self.b.intern(&format!(":{path}"))),
                Role::Import(q) => Callee::Static(self.b.intern(&q)),
                Role::Builtin(name) => Callee::Static(self.b.intern(&format!("builtins.{name}"))),
                Role::Global(name) => Callee::Static(self.b.intern(&name)),
                Role::Local(var) => Callee::Value(self.b.read_var(var, self.block)),
            },
            ATTRIBUTE_EXPR => match (callee.first_child(), callee.child_token(IDENT)) {
                (Some(base), Some(name)) => {
                    let receiver = self.expr(base);
                    let selector = self.b.intern(&String::from_utf8_lossy(name.text()));
                    Callee::Virtual { receiver, selector }
                }
                _ => Callee::Unknown(self.b.intern("call")),
            },
            _ => Callee::Value(self.expr(callee)),
        };
        let mut args = Vec::new();
        if let Some(list) = e.child(ARG_LIST) {
            for arg in list.children() {
                let v = match arg.kind() {
                    KEYWORD_ARG => match arg.first_child() {
                        Some(value) => self.expr(value),
                        None => continue,
                    },
                    _ => self.expr(arg),
                };
                // Keyword and unpacked arguments do not go to the parameter at their
                // position: analyses of values see them as unknown.
                let v = if self.mode == Mode::Values
                    && matches!(arg.kind(), KEYWORD_ARG | STARRED_EXPR | DOUBLE_STARRED_EXPR)
                {
                    self.b.intrinsic(self.block, "py.kwarg", vec![v], span(arg))
                } else {
                    v
                };
                args.push(v);
            }
        }
        if self.mode == Mode::Values
            && let Callee::Static(sym) = target
            && matches!(self.b.symbol(sym), "builtins.getattr" | "builtins.hasattr" | "builtins.isinstance")
            && let Some(&object) = args.first()
        {
            return self.unless_none(object, target, args, at);
        }
        let (block, dsts) = self.b.call(self.block, target, args, 1, None, at);
        self.block = block;
        dsts[0]
    }

    /// `getattr(x, ...)`, `hasattr(x, ...)`, `isinstance(x, ...)`: false where `x` is
    /// `None`, so that a true result tells that `x` is set; else the call.
    fn unless_none(&mut self, object: ValueId, target: Callee, args: Vec<ValueId>, at: Span) -> ValueId {
        let result = self.b.new_var("<unless-none>");
        let f = self.b.constant(self.block, Constant::Bool(false), at);
        self.b.write_var(result, self.block, f);
        let none = self.b.constant(self.block, Constant::Null, at);
        let test = self.b.op(self.block, OpKind::Eq, vec![object, none], at);
        let call = self.new_block(at);
        let join = self.new_block(at);
        self.branch(test, join, call, at);
        self.b.seal(call);
        self.block = call;
        let (block, dsts) = self.b.call(self.block, target, args, 1, None, at);
        self.block = block;
        self.b.write_var(result, self.block, dsts[0]);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }
}

fn aug_op(kind: tx0_syntax::SyntaxKind) -> Option<OpKind> {
    Some(match kind {
        PLUS_EQ => OpKind::Add,
        MINUS_EQ => OpKind::Sub,
        STAR_EQ | STAR_STAR_EQ | AT_EQ => OpKind::Mul,
        SLASH_EQ | SLASH_SLASH_EQ => OpKind::Div,
        PERCENT_EQ => OpKind::Rem,
        AMP_EQ => OpKind::And,
        PIPE_EQ => OpKind::Or,
        CARET_EQ => OpKind::Xor,
        SHL_EQ => OpKind::Shl,
        SHR_EQ => OpKind::Shr,
        _ => return None,
    })
}

fn binary_op(kind: tx0_syntax::SyntaxKind) -> Option<OpKind> {
    Some(match kind {
        PLUS => OpKind::Add,
        MINUS => OpKind::Sub,
        STAR | STAR_STAR | AT => OpKind::Mul,
        SLASH | SLASH_SLASH => OpKind::Div,
        PERCENT => OpKind::Rem,
        AMP => OpKind::And,
        PIPE | OR_KW | AND_KW => OpKind::Or,
        CARET => OpKind::Xor,
        SHL => OpKind::Shl,
        SHR => OpKind::Shr,
        _ => return None,
    })
}

/// Whether an expression is a call that ends the process, as `sys.exit(...)`.
fn exits(e: SyntaxNode<'_>) -> bool {
    e.kind() == CALL_EXPR
        && e.first_child()
            .is_some_and(|f| matches!(f.text(), b"sys.exit" | b"exit" | b"quit" | b"os._exit" | b"os.abort"))
}
