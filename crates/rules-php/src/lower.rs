//! Lowering PHP code to the shared IR, for the analyses of values across calls.
//!
//! Functions and methods become a [`Body`] each, and so does the code at the top level of
//! a file, which is where a script reads its request. Records name them by keys that are
//! the same in every file, since PHP finds functions and classes by name: `f|app\util\clean`
//! for a function, `m|app\repo::find` for a method, `main|path/file.php` for the top
//! level of a file. Names are lowercase, as PHP compares them without regard to case.
//!
//! Variables are SSA values, per body. The superglobals (`$_GET`, `$_POST`, ...) and the
//! variables a `global` statement names are globals, [`Place::Global`], named as written.
//! A call of a function is a static call of its name, as `php.mysqli_query` for a function
//! of the language and the extensions, which the models describe, and as its key for a
//! function the call may find in the project. `$this->m()` and `self::m()` call the method
//! of the class, `Name::m()` the method of the class the imports name, `new Name(...)` its
//! constructor; other method calls are virtual calls of the member on the object.
//!
//! `echo`, `print`, `exit`, `include` and `require`, `eval` and the backtick operator are
//! calls of `php.echo`, `php.include` and so on. Properties are [`Place::Field`], array
//! elements [`Place::Index`]; array literals allocate and store their elements. A string
//! with interpolation, a heredoc and `.` concatenation are sums of their parts. Closures and
//! arrow functions run where they are written, once or not at all. Casts to numbers and
//! booleans give values that carry nothing.
//!
//! Control flow follows `if`, the loops, `switch` with fall-through, `match`, `break`,
//! `continue`, `return`, `throw` and `try`, in both syntaxes.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::HashMap;

use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_php::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxTree};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// The variables PHP fills from the request and the environment in every scope.
pub(crate) const SUPERGLOBALS: [&str; 9] =
    ["$_GET", "$_POST", "$_REQUEST", "$_COOKIE", "$_FILES", "$_SERVER", "$_ENV", "$_SESSION", "$GLOBALS"];

/// A lowered body.
#[derive(Debug)]
pub(crate) struct LoweredBody {
    pub(crate) node: tx0_syntax::NodeId,
    pub(crate) body: Body,
    pub(crate) key: String,
    /// The class of a method that takes `$this`.
    pub(crate) class: Option<String>,
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// What the namespace and `use` declarations around code say about names.
#[derive(Clone, Debug, Default)]
pub(crate) struct Names {
    pub(crate) namespace: String,
    /// Imported classes by their alias, lowercase.
    pub(crate) uses: HashMap<String, String>,
}

impl Names {
    /// The fully qualified class a name written in code stands for, lowercase, without a
    /// leading backslash.
    pub(crate) fn class(&self, written: &str) -> String {
        let lower = written.to_ascii_lowercase();
        if let Some(abs) = lower.strip_prefix('\\') {
            return abs.to_owned();
        }
        let (first, rest) = lower.split_once('\\').map_or((lower.as_str(), None), |(f, r)| (f, Some(r)));
        if let Some(full) = self.uses.get(first) {
            return match rest {
                Some(r) => format!("{full}\\{r}"),
                None => full.clone(),
            };
        }
        if self.namespace.is_empty() { lower } else { format!("{}\\{lower}", self.namespace) }
    }
}

/// The names in force at the top of a file, and in every namespace of it: a file with
/// more than one namespace gets the imports of all of them, which is rare enough.
pub(crate) fn names(tree: &SyntaxTree) -> Names {
    let mut names = Names::default();
    for node in tree.root().descendants() {
        let k = node.kind();
        if k == NAMESPACE_DECL {
            if let Some(t) = node.child_tokens().find(|t| t.kind() == IDENT || t.kind() == QUALIFIED_NAME) {
                names.namespace = lossy(t.text()).to_ascii_lowercase();
            }
        } else if k == USE_ITEM
            && node.child_tokens().all(|t| t.kind() != FUNCTION_KW && t.kind() != CONST_KW)
        {
            let decl_kind = node.ancestors().find(|a| a.kind() == USE_DECL);
            if decl_kind
                .is_some_and(|d| d.child_tokens().any(|t| t.kind() == FUNCTION_KW || t.kind() == CONST_KW))
            {
                continue;
            }
            let Some(t) = node.child_tokens().find(|t| t.kind() == IDENT || t.kind() == QUALIFIED_NAME)
            else {
                continue;
            };
            let mut full = lossy(t.text()).to_ascii_lowercase();
            if let Some(group) = node.parent().filter(|p| p.kind() == USE_GROUP)
                && let Some(prefix) =
                    group.child_tokens().find(|t| t.kind() == IDENT || t.kind() == QUALIFIED_NAME)
            {
                full = format!("{}\\{full}", lossy(prefix.text()).to_ascii_lowercase());
            }
            let full = full.trim_start_matches('\\').to_owned();
            let alias = node.child(NAME).map_or_else(
                || full.rsplit('\\').next().unwrap_or(&full).to_owned(),
                |n| lossy(n.text()).to_ascii_lowercase(),
            );
            names.uses.insert(alias, full);
        }
    }
    names
}

fn is_class(kind: SyntaxKind) -> bool {
    kind == CLASS_DECL || kind == TRAIT_DECL || kind == ENUM_DECL || kind == INTERFACE_DECL
}

fn decl_name(node: SyntaxNode<'_>) -> Option<String> {
    node.child(NAME).map(|n| lossy(n.text()).to_ascii_lowercase())
}

/// The class a method is declared in, qualified.
pub(crate) fn class_of(method: SyntaxNode<'_>, names: &Names) -> Option<String> {
    let class = method.ancestors().find(|a| is_class(a.kind()) || a.kind() == ANON_CLASS)?;
    let name = decl_name(class)?;
    Some(if names.namespace.is_empty() { name } else { format!("{}\\{name}", names.namespace) })
}

/// Lowers the functions, methods and top level of a file.
pub(crate) fn lower_file(tree: &SyntaxTree, path: &str, names: &Names) -> Vec<LoweredBody> {
    let mut out = Vec::new();
    let root = tree.root();
    if root.descendants().any(|d| {
        let k = d.kind();
        (k == CALL_EXPR
            || k == ECHO_STMT
            || k == INCLUDE_EXPR
            || k == EVAL_EXPR
            || k == SHELL_EXEC
            || k == PRINT_EXPR)
            && !d.ancestors().any(|a| a.kind() == FUNCTION_DECL || a.kind() == METHOD_DECL)
    }) {
        let body = Fn::lower(names, root, None, None);
        out.push(LoweredBody { node: root.id(), body, key: format!("main|{path}"), class: None });
    }
    for node in root.descendants() {
        let k = node.kind();
        if k != FUNCTION_DECL && k != METHOD_DECL {
            continue;
        }
        let Some(block) = node.child(BLOCK) else { continue };
        let _ = block;
        let Some(name) = decl_name(node) else { continue };
        if k == FUNCTION_DECL {
            let key = if names.namespace.is_empty() {
                format!("f|{name}")
            } else {
                format!("f|{}\\{name}", names.namespace)
            };
            let body = Fn::lower(names, node, None, None);
            out.push(LoweredBody { node: node.id(), body, key, class: None });
        } else {
            let Some(class) = class_of(node, names) else { continue };
            let is_static =
                node.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == STATIC_KW));
            let receiver = (!is_static).then(|| class.clone());
            let body = Fn::lower(names, node, receiver.as_deref(), Some(&class));
            out.push(LoweredBody {
                node: node.id(),
                body,
                key: format!("m|{class}::{name}"),
                class: receiver,
            });
        }
    }
    out
}

struct Inline {
    result: Var,
    exit: BlockId,
}

struct Fn<'s, 'a> {
    b: Builder,
    names: &'s Names,
    /// The class of the method, for `self::` and `$this->`.
    class: Option<&'s str>,
    vars: HashMap<String, Var>,
    globals: Vec<String>,
    block: BlockId,
    breaks: Vec<BlockId>,
    continues: Vec<BlockId>,
    inline: Vec<Inline>,
    depth: u32,
    _tree: std::marker::PhantomData<&'a ()>,
}

impl<'s, 'a> Fn<'s, 'a> {
    fn lower(names: &'s Names, node: SyntaxNode<'a>, receiver: Option<&str>, class: Option<&'s str>) -> Body {
        let kind = if receiver.is_some() { BodyKind::Method } else { BodyKind::Function };
        let key = || FuncKey { package: "".into(), path: "".into() };
        let mut f = Fn {
            b: Builder::new(key(), kind, span(node)),
            names,
            class,
            vars: HashMap::new(),
            globals: Vec::new(),
            block: BlockId::ENTRY,
            breaks: Vec::new(),
            continues: Vec::new(),
            inline: Vec::new(),
            depth: 0,
            _tree: std::marker::PhantomData,
        };
        if receiver.is_some() {
            let v = f.b.add_param("$this", ParamKind::Receiver, span(node));
            let var = f.var("$this");
            f.b.write_var(var, BlockId::ENTRY, v);
        }
        if node.kind() == SOURCE_FILE {
            f.stmts(node);
        } else {
            for p in node
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
            {
                let Some(name) = p.child(VARIABLE).and_then(tx0_syntax::SyntaxNode::first_token) else {
                    continue;
                };
                let name = lossy(name.text());
                let v = f.b.add_param(&name, ParamKind::Positional, span(p));
                let var = f.var(&name);
                f.b.write_var(var, BlockId::ENTRY, v);
            }
            if let Some(block) = node.child(BLOCK) {
                f.stmts(block);
            }
        }
        if !f.b.is_terminated(f.block) {
            let null = f.b.constant(f.block, Constant::Null, span(node));
            f.b.terminate(f.block, Terminator::Return(vec![null]), span(node));
        }
        f.b.finish().unwrap_or_else(|_| {
            let mut b = Builder::new(key(), kind, span(node));
            b.set_flag(BodyFlags::OPAQUE);
            let null = b.constant(BlockId::ENTRY, Constant::Null, span(node));
            b.terminate(BlockId::ENTRY, Terminator::Return(vec![null]), span(node));
            b.finish().unwrap_or_else(|_| unreachable!("a body with one returning block is valid"))
        })
    }

    fn var(&mut self, name: &str) -> Var {
        if let Some(&v) = self.vars.get(name) {
            return v;
        }
        let v = self.b.new_var(name);
        self.vars.insert(name.to_owned(), v);
        v
    }

    fn is_global(&self, name: &str) -> bool {
        SUPERGLOBALS.contains(&name) || self.globals.iter().any(|g| g == name)
    }

    // Blocks.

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

    fn choice(&mut self, at: Span) -> ValueId {
        self.b.intrinsic(self.block, "php.choice", Vec::new(), at)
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

    /// A body of a control statement: a statement, a block or the statements of the
    /// alternative syntax.
    fn body(&mut self, node: SyntaxNode<'a>) {
        if node.kind() == COLON_BLOCK || node.kind() == BLOCK {
            self.stmts(node);
        } else {
            self.stmt(node);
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
        let k = stmt.kind();
        if k == EXPR_STMT {
            if let Some(e) = stmt.first_child() {
                self.expr(e);
            }
        } else if k == ECHO_STMT {
            let args: Vec<ValueId> = stmt.children().map(|e| self.expr(e)).collect();
            self.call_named("php.echo", args, at);
        } else if k == BLOCK || k == COLON_BLOCK || k == NAMESPACE_BODY {
            self.stmts(stmt);
        } else if k == NAMESPACE_DECL {
            if let Some(body) = stmt.child(NAMESPACE_BODY) {
                self.stmts(body);
            }
        } else if k == RETURN_STMT {
            let v = match stmt.first_child() {
                Some(e) => self.expr(e),
                None => self.b.constant(self.block, Constant::Null, at),
            };
            if let Some(inline) = self.inline.last() {
                let (result, exit) = (inline.result, inline.exit);
                let old = self.b.read_var(result, self.block);
                let joined = self.b.op(self.block, OpKind::Or, vec![old, v], at);
                self.b.write_var(result, self.block, joined);
                self.goto(exit, at);
            } else if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Return(vec![v]), at);
            }
            self.dead(at);
        } else if k == BREAK_STMT || k == CONTINUE_STMT {
            let target = if k == BREAK_STMT { self.breaks.last() } else { self.continues.last() };
            if let Some(&target) = target {
                self.goto(target, at);
                self.dead(at);
            }
        } else if k == GLOBAL_STMT {
            for v in stmt.children().filter(|v| v.kind() == VARIABLE) {
                if let Some(t) = v.first_token() {
                    self.globals.push(lossy(t.text()));
                }
            }
        } else if k == STATIC_STMT {
            for sv in stmt.children().filter(|s| s.kind() == STATIC_VAR) {
                let mut parts = sv.children();
                if let (Some(target), value) = (parts.next(), parts.next()) {
                    let v = match value {
                        Some(e) => self.expr(e),
                        None => self.b.constant(self.block, Constant::Null, at),
                    };
                    self.assign(target, v);
                }
            }
        } else if k == IF_STMT {
            self.if_stmt(stmt);
        } else if k == WHILE_STMT || k == DO_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let (cond, body) = if k == WHILE_STMT {
                (parts.first().copied(), parts.get(1).copied())
            } else {
                (parts.get(1).copied(), parts.first().copied())
            };
            self.looping(at, None, cond, None, body);
        } else if k == FOR_STMT {
            if let Some(init) = stmt.child(FOR_INIT) {
                for e in init.children() {
                    self.expr(e);
                }
            }
            let cond = stmt.child(FOR_COND).and_then(|c| c.children().last());
            let update = stmt.child(FOR_UPDATE);
            let body = stmt
                .children()
                .find(|c| !matches!(c.kind(), k if k == FOR_INIT || k == FOR_COND || k == FOR_UPDATE));
            self.looping(at, None, cond, update, body);
        } else if k == FOREACH_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let has_key = stmt.child_tokens().any(|t| t.kind() == FAT_ARROW);
            let Some(&iter) = parts.first() else { return };
            let it = self.expr(iter);
            let (key, value, body) = if has_key {
                (parts.get(1).copied(), parts.get(2).copied(), parts.get(3).copied())
            } else {
                (None, parts.get(1).copied(), parts.get(2).copied())
            };
            self.looping(at, Some((key, value, it)), None, None, body);
        } else if k == SWITCH_STMT {
            self.switch(stmt);
        } else if k == TRY_STMT {
            self.try_stmt(stmt);
        } else if k == UNSET_STMT {
            for e in stmt.children() {
                let none = self.b.constant(self.block, Constant::Null, at);
                self.assign(e, none);
            }
        } else if k == DECLARE_STMT {
            for s in stmt.children().filter(|c| c.kind() != DECLARE_ITEM) {
                self.body(s);
            }
        }
    }

    fn if_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let mut arms: Vec<(SyntaxNode<'a>, Option<SyntaxNode<'a>>)> = Vec::new();
        let mut otherwise = None;
        for clause in std::iter::once(stmt).chain(stmt.children()) {
            let k = clause.kind();
            if k == IF_STMT && clause == stmt || k == ELSEIF_CLAUSE {
                let mut parts =
                    clause.children().filter(|c| c.kind() != ELSEIF_CLAUSE && c.kind() != ELSE_CLAUSE);
                if let Some(cond) = parts.next() {
                    arms.push((cond, parts.next()));
                }
            } else if k == ELSE_CLAUSE {
                otherwise = clause.first_child();
            }
        }
        let join = self.b.new_block(at);
        for (cond, body) in arms {
            let c = self.expr(cond);
            let then = self.b.new_block(at);
            let else_ = self.b.new_block(at);
            self.branch(c, then, else_, at);
            self.b.seal(then);
            self.b.seal(else_);
            self.block = then;
            if let Some(body) = body {
                self.body(body);
            }
            self.goto(join, at);
            self.block = else_;
        }
        if let Some(body) = otherwise {
            self.body(body);
        }
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
    }

    fn looping(
        &mut self,
        at: Span,
        each: Option<(Option<SyntaxNode<'a>>, Option<SyntaxNode<'a>>, ValueId)>,
        cond: Option<SyntaxNode<'a>>,
        update: Option<SyntaxNode<'a>>,
        body: Option<SyntaxNode<'a>>,
    ) {
        let head = self.b.new_block(at);
        self.goto(head, at);
        self.block = head;
        let c = match (cond, each) {
            (Some(cond), _) => self.expr(cond),
            (None, Some((_, _, it))) => self.b.intrinsic(self.block, "php.more", vec![it], at),
            (None, None) => self.choice(at),
        };
        let inner = self.b.new_block(at);
        let next = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.branch(c, inner, exit, at);
        self.b.seal(inner);
        self.block = inner;
        if let Some((key, value, it)) = each {
            if let Some(key) = key {
                let k = self.b.intrinsic(self.block, "php.key", vec![it], span(key));
                self.assign(key, k);
            }
            if let Some(value) = value {
                let v = self.b.intrinsic(self.block, "php.next", vec![it], span(value));
                self.assign(value, v);
            }
        }
        self.breaks.push(exit);
        self.continues.push(next);
        if let Some(body) = body {
            self.body(body);
        }
        self.breaks.pop();
        self.continues.pop();
        self.goto(next, at);
        self.b.seal(next);
        self.block = next;
        if let Some(update) = update {
            for e in update.children() {
                self.expr(e);
            }
        }
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.block = exit;
    }

    fn switch(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let Some(subject) = stmt.first_child() else { return };
        let v = self.expr(subject);
        let clauses: Vec<SyntaxNode<'a>> = stmt
            .child(SWITCH_BODY)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|c| c.kind() == CASE_CLAUSE)
            .collect();
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = clauses.iter().map(|c| self.b.new_block(span(*c))).collect();
        let mut default = None;
        for (i, clause) in clauses.iter().enumerate() {
            if clause.child_tokens().any(|t| t.kind() == DEFAULT_KW) {
                default = Some(bodies[i]);
                continue;
            }
            let next = self.b.new_block(at);
            let c = match clause.first_child() {
                Some(test) => {
                    let t = self.expr(test);
                    self.b.op(self.block, OpKind::Eq, vec![v, t], span(*clause))
                }
                None => self.choice(at),
            };
            self.branch(c, bodies[i], next, at);
            self.b.seal(next);
            self.block = next;
        }
        self.goto(default.unwrap_or(exit), at);
        self.breaks.push(exit);
        self.continues.push(exit);
        for (i, clause) in clauses.iter().enumerate() {
            self.b.seal(bodies[i]);
            self.block = bodies[i];
            let skip = usize::from(!clause.child_tokens().any(|t| t.kind() == DEFAULT_KW));
            for s in clause.children().skip(skip) {
                self.stmt(s);
            }
            let fall = bodies.get(i + 1).copied().unwrap_or(exit);
            self.goto(fall, at);
        }
        self.breaks.pop();
        self.continues.pop();
        self.b.seal(exit);
        self.block = exit;
    }

    fn try_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let body = self.b.new_block(at);
        let handlers = self.b.new_block(at);
        let c = self.choice(at);
        self.branch(c, body, handlers, at);
        self.b.seal(body);
        self.block = body;
        if let Some(block) = stmt.child(BLOCK) {
            self.stmts(block);
        }
        let join = self.b.new_block(at);
        let c = self.choice(at);
        self.branch(c, join, handlers, at);
        self.b.seal(handlers);
        self.block = handlers;
        for clause in stmt.children().filter(|c| c.kind() == CATCH_CLAUSE) {
            let this = self.b.new_block(span(clause));
            let next = self.b.new_block(span(clause));
            let c = self.choice(at);
            self.branch(c, this, next, at);
            self.b.seal(this);
            self.b.seal(next);
            self.block = this;
            if let Some(var) = clause.child(VARIABLE) {
                let e = self.b.intrinsic(self.block, "php.caught", Vec::new(), span(clause));
                self.assign(var, e);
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
        if let Some(block) = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK)) {
            self.stmts(block);
        }
    }

    // Assignment.

    fn assign(&mut self, target: SyntaxNode<'a>, value: ValueId) {
        let at = span(target);
        let k = target.kind();
        if k == VARIABLE {
            let Some(t) = target.first_token() else { return };
            let name = lossy(t.text());
            if self.is_global(&name) {
                let sym = self.b.intern(&name);
                self.b.store(self.block, Place::Global(sym), value, at);
            } else {
                let var = self.var(&name);
                self.b.write_var(var, self.block, value);
            }
        } else if k == PROPERTY_FETCH || k == STATIC_PROPERTY {
            let Some(base) = target.first_child() else { return };
            let base = self.expr(base);
            let field = Self::member_name(target);
            let field = self.b.intern(&field);
            self.b.store(self.block, Place::Field { base, field }, value, at);
        } else if k == INDEX_EXPR {
            let mut parts = target.children();
            if let Some(base) = parts.next() {
                let base = self.expr(base);
                let key = parts.next().map(|k| self.expr(k));
                self.b.store(self.block, Place::Index { base, key }, value, at);
            }
        } else if k == ARRAY_EXPR || k == LIST_EXPR {
            for element in target.children().filter(|e| e.kind() == ARRAY_ELEMENT) {
                let Some(inner) = element.children().last() else { continue };
                let part = self.b.load(self.block, Place::Index { base: value, key: None }, span(element));
                self.assign(inner, part);
            }
        } else if k == PAREN_EXPR
            && let Some(inner) = target.first_child()
        {
            self.assign(inner, value);
        }
    }

    // Expressions.

    fn expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        if self.depth >= MAX_DEPTH {
            self.b.set_flag(BodyFlags::OPAQUE);
            return self.opaque("deep", Vec::new(), span(e));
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

    fn call_named(&mut self, name: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        let callee = Callee::Static(self.b.intern(name));
        let (block, dsts) = self.b.call(self.block, callee, args, 1, None, at);
        self.block = block;
        dsts[0]
    }

    /// The name of a member after `->` or `::`, as written; `?` for a computed one.
    fn member_name(node: SyntaxNode<'_>) -> String {
        let mut after = false;
        for element in node.elements() {
            match element {
                tx0_syntax::Element::Token(t)
                    if t.kind() == ARROW || t.kind() == NULLSAFE_ARROW || t.kind() == COLON2 =>
                {
                    after = true;
                }
                tx0_syntax::Element::Token(t) if after => return lossy(t.text()),
                tx0_syntax::Element::Node(n) if after && n.kind() == VARIABLE => return lossy(n.text()),
                tx0_syntax::Element::Node(_) if after => return "?".to_owned(),
                _ => {}
            }
        }
        "?".to_owned()
    }

    fn args(&mut self, call: SyntaxNode<'a>) -> Vec<ValueId> {
        let mut args = Vec::new();
        if let Some(list) = call.child(ARG_LIST) {
            for arg in list.children() {
                let inner = if arg.kind() == NAMED_ARG || arg.kind() == SPREAD_ARG {
                    arg.children().last()
                } else {
                    Some(arg)
                };
                if let Some(inner) = inner {
                    args.push(self.expr(inner));
                }
            }
        }
        args
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expr_inner(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        if k == VARIABLE {
            let Some(t) = e.first_token() else { return self.opaque("variable", Vec::new(), at) };
            let name = lossy(t.text());
            if self.is_global(&name) {
                let sym = self.b.intern(&name);
                return self.b.load(self.block, Place::Global(sym), at);
            }
            let var = self.var(&name);
            return self.b.read_var(var, self.block);
        }
        if k == LITERAL {
            let value = match e.first_token().map(|t| (t.kind(), t.text())) {
                Some((TRUE_KW, _)) => Constant::Bool(true),
                Some((FALSE_KW, _)) => Constant::Bool(false),
                Some((INT, text)) => {
                    let text = lossy(text).replace('_', "");
                    text.parse::<i64>().map_or_else(|_| Constant::Number(text.into()), Constant::Int)
                }
                Some((FLOAT, text)) => Constant::Number(lossy(text).into()),
                Some((STRING, _)) => {
                    let s = crate::syntax::string_value(e).unwrap_or_default();
                    Constant::Str(s.into_bytes().into())
                }
                _ => Constant::Null,
            };
            return self.b.constant(self.block, value, at);
        }
        if k == INTERPOLATED_STRING || k == HEREDOC || k == SHELL_EXEC {
            let mut parts = Vec::new();
            for element in e.elements() {
                match element {
                    tx0_syntax::Element::Token(t) if t.kind() == STRING_FRAGMENT => {
                        let c = self.b.constant(self.block, Constant::Str(t.text().to_vec().into()), at);
                        parts.push(c);
                    }
                    tx0_syntax::Element::Node(n) => {
                        if parts.is_empty() {
                            parts.push(self.b.constant(self.block, Constant::Str(Box::default()), at));
                        }
                        let inner = if n.kind() == INTERPOLATION { n.first_child() } else { Some(n) };
                        if let Some(inner) = inner {
                            parts.push(self.expr(inner));
                        }
                    }
                    tx0_syntax::Element::Token(_) => {}
                }
            }
            let s = match parts.len() {
                0 => self.b.constant(self.block, Constant::Str(Box::default()), at),
                1 => parts[0],
                _ => self.b.op(self.block, OpKind::Add, parts, at),
            };
            if k == SHELL_EXEC {
                return self.call_named("php.shell_exec", vec![s], at);
            }
            return s;
        }
        if k == PAREN_EXPR || k == CLONE_EXPR {
            return match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.opaque("expression", Vec::new(), at),
            };
        }
        if k == CAST_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("cast", Vec::new(), at) };
            let v = self.expr(inner);
            let cast = e.first_token().map(|t| lossy(t.text()).to_ascii_lowercase()).unwrap_or_default();
            if ["int", "integer", "float", "double", "bool", "boolean", "real"]
                .iter()
                .any(|c| cast.contains(c))
            {
                return self.opaque("number", Vec::new(), at);
            }
            return v;
        }
        if k == ARRAY_EXPR {
            let list = self.b.alloc(self.block, None, at);
            for element in e.children().filter(|c| c.kind() == ARRAY_ELEMENT) {
                let parts: Vec<SyntaxNode<'a>> = element.children().collect();
                let has_key = element.child_tokens().any(|t| t.kind() == FAT_ARROW);
                let (key, value) = if has_key && parts.len() == 2 {
                    (Some(parts[0]), parts[1])
                } else {
                    let Some(&v) = parts.last() else { continue };
                    (None, v)
                };
                let key = key.map(|k| self.expr(k));
                let v = self.expr(value);
                self.b.store(self.block, Place::Index { base: list, key }, v, span(element));
            }
            return list;
        }
        if k == PROPERTY_FETCH || k == STATIC_PROPERTY {
            let Some(base) = e.first_child() else { return self.opaque("property", Vec::new(), at) };
            let base = self.expr(base);
            let field = Self::member_name(e);
            let field = self.b.intern(&field);
            return self.b.load(self.block, Place::Field { base, field }, at);
        }
        if k == INDEX_EXPR {
            let mut parts = e.children();
            let Some(base) = parts.next() else { return self.opaque("index", Vec::new(), at) };
            let base = self.expr(base);
            let key = parts.next().map(|k| self.expr(k));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        if k == CLASS_CONST || k == NAME_EXPR {
            return self.opaque("constant", Vec::new(), at);
        }
        if k == CALL_EXPR {
            return self.call(e);
        }
        if k == METHOD_CALL {
            let Some(base) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
            let name = Self::member_name(e).to_ascii_lowercase();
            let is_this = base.kind() == VARIABLE && base.text() == b"$this";
            let receiver = self.expr(base);
            let args = self.args(e);
            let callee = match (is_this, self.class) {
                (true, Some(class)) => {
                    let mut all = vec![receiver];
                    all.extend(args);
                    let callee = Callee::Static(self.b.intern(&format!("m|{class}::{name}")));
                    let (block, dsts) = self.b.call(self.block, callee, all, 1, None, at);
                    self.block = block;
                    return dsts[0];
                }
                _ => Callee::Virtual { receiver, selector: self.b.intern(&name) },
            };
            let (block, dsts) = self.b.call(self.block, callee, args, 1, None, at);
            self.block = block;
            return dsts[0];
        }
        if k == STATIC_CALL {
            let Some(base) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
            let name = Self::member_name(e).to_ascii_lowercase();
            let written = lossy(base.text());
            let lower = written.to_ascii_lowercase();
            let class = match lower.as_str() {
                "self" | "static" => self.class.map(str::to_owned),
                "parent" => None,
                _ if base.kind() == NAME_EXPR => Some(self.names.class(&written)),
                _ => None,
            };
            let args = self.args(e);
            let symbol = match class {
                Some(c) => format!("m|{c}::{name}"),
                None => format!("m|?::{name}"),
            };
            return self.call_named(&symbol, args, at);
        }
        if k == NEW_EXPR {
            let class =
                e.first_child().filter(|c| c.kind() == NAME_EXPR).map(|c| self.names.class(&lossy(c.text())));
            let args = self.args(e);
            return match class {
                Some(c) => self.call_named(&format!("n|{c}"), args, at),
                None => self.opaque("new", args, at),
            };
        }
        if k == PRINT_EXPR || k == EXIT_EXPR {
            let args: Vec<ValueId> = e.children().map(|c| self.expr(c)).collect();
            let name = if k == PRINT_EXPR { "php.echo" } else { "php.exit" };
            return self.call_named(name, args, at);
        }
        if k == INCLUDE_EXPR || k == EVAL_EXPR {
            let args: Vec<ValueId> = e.children().map(|c| self.expr(c)).collect();
            let name = if k == INCLUDE_EXPR { "php.include" } else { "php.eval" };
            return self.call_named(name, args, at);
        }
        if k == ISSET_EXPR || k == EMPTY_EXPR || k == INSTANCEOF_EXPR {
            for c in e.children() {
                self.expr(c);
            }
            return self.opaque("check", Vec::new(), at);
        }
        if k == THROW_EXPR {
            let v = match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.b.constant(self.block, Constant::Null, at),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Throw(v), at);
            }
            self.dead(at);
            return self.opaque("throw", Vec::new(), at);
        }
        if k == CLOSURE || k == ARROW_FN {
            return self.function_value(e);
        }
        if k == ASSIGN_EXPR {
            let Some(op) = crate::syntax::operation(e) else { return self.opaque("assign", Vec::new(), at) };
            let value = self.expr(op.right);
            let operator = String::from_utf8_lossy(op.op.text()).into_owned();
            let value = match operator.as_str() {
                "=" => value,
                ".=" => {
                    let old = self.expr(op.left);
                    self.b.op(self.block, OpKind::Add, vec![old, value], at)
                }
                "??=" => {
                    let old = self.expr(op.left);
                    self.b.op(self.block, OpKind::Or, vec![old, value], at)
                }
                other => {
                    let old = self.expr(op.left);
                    let kind = binary_op(other.trim_end_matches('=')).unwrap_or(OpKind::Add);
                    self.b.op(self.block, kind, vec![old, value], at)
                }
            };
            self.assign(op.left, value);
            return value;
        }
        if k == BINARY_EXPR {
            let Some(op) = crate::syntax::operation(e) else { return self.opaque("binary", Vec::new(), at) };
            let l = self.expr(op.left);
            let r = self.expr(op.right);
            let kind = match String::from_utf8_lossy(op.op.text()).to_ascii_lowercase().as_str() {
                "." => OpKind::Add,
                "==" | "===" => OpKind::Eq,
                "!=" | "!==" | "<>" => OpKind::Ne,
                "<" => OpKind::Lt,
                ">" => OpKind::Gt,
                "<=" => OpKind::Le,
                ">=" => OpKind::Ge,
                "&&" | "||" | "??" | "and" | "or" | "xor" | "?:" => OpKind::Or,
                other => match binary_op(other) {
                    Some(k) => k,
                    None => return self.opaque("binary", Vec::new(), at),
                },
            };
            if matches!(
                kind,
                OpKind::Sub | OpKind::Mul | OpKind::Div | OpKind::Rem | OpKind::Shl | OpKind::Shr
            ) {
                // Arithmetic gives numbers.
                return self.opaque("number", Vec::new(), at);
            }
            return self.b.op(self.block, kind, vec![l, r], at);
        }
        if k == PREFIX_EXPR || k == POSTFIX_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
            let v = self.expr(inner);
            let token = e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
            return match token {
                Some(BANG) => self.b.op(self.block, OpKind::Not, vec![v], at),
                Some(AT) => v,
                _ => self.opaque("number", Vec::new(), at),
            };
        }
        if k == CONDITIONAL_EXPR {
            let values: Vec<ValueId> = e.children().map(|p| self.expr(p)).collect();
            return match values.as_slice() {
                [_, a, b] | [a, b] => self.b.op(self.block, OpKind::Or, vec![*a, *b], at),
                _ => self.opaque("conditional", values, at),
            };
        }
        if k == MATCH_EXPR {
            let mut out = Vec::new();
            for (i, part) in e.children().enumerate() {
                if i == 0 {
                    self.expr(part);
                } else if part.kind() == MATCH_ARM
                    && let Some(value) = part.children().last()
                {
                    out.push(self.expr(value));
                }
            }
            return if out.is_empty() {
                self.opaque("match", Vec::new(), at)
            } else {
                self.b.op(self.block, OpKind::Or, out, at)
            };
        }
        if k == YIELD_EXPR || k == YIELD_FROM_EXPR {
            for c in e.children() {
                self.expr(c);
            }
            return self.opaque("yield", Vec::new(), at);
        }
        self.opaque("expression", Vec::new(), at)
    }

    fn call(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        if callee.kind() == NAME_EXPR {
            let written = lossy(callee.text());
            let lower = written.to_ascii_lowercase();
            let args = self.args(e);
            // A function of the language, or of the project, which the second phase finds.
            let name = lower.trim_start_matches('\\');
            let symbol = if name.contains('\\') {
                format!("f|{name}")
            } else if self.names.namespace.is_empty() {
                format!("php.{name}")
            } else {
                format!("f|{}\\{name}|php.{name}", self.names.namespace)
            };
            return self.call_named(&symbol, args, at);
        }
        let target = self.expr(callee);
        let args = self.args(e);
        let (block, dsts) = self.b.call(self.block, Callee::Value(target), args, 1, None, at);
        self.block = block;
        dsts[0]
    }

    fn function_value(&mut self, func: SyntaxNode<'a>) -> ValueId {
        let at = span(func);
        let run = self.b.new_block(at);
        let skip = self.b.new_block(at);
        let exit = self.b.new_block(at);
        let c = self.choice(at);
        self.branch(c, run, skip, at);
        self.b.seal(run);
        self.b.seal(skip);
        let result = self.b.new_var("<result>");
        let none = self.b.constant(self.block, Constant::Null, at);
        self.block = run;
        self.b.write_var(result, self.block, none);
        for p in func
            .child(PARAM_LIST)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|p| p.kind() == PARAM)
        {
            if let Some(var) = p.child(VARIABLE) {
                let v = self.b.intrinsic(self.block, "php.param", Vec::new(), span(p));
                self.assign(var, v);
            }
        }
        self.inline.push(Inline { result, exit });
        let (breaks, continues) = (std::mem::take(&mut self.breaks), std::mem::take(&mut self.continues));
        if let Some(block) = func.child(BLOCK) {
            self.stmts(block);
        } else if func.kind() == ARROW_FN
            && let Some(body) = func.children().last()
        {
            let v = self.expr(body);
            let old = self.b.read_var(result, self.block);
            let joined = self.b.op(self.block, OpKind::Or, vec![old, v], at);
            self.b.write_var(result, self.block, joined);
        }
        self.breaks = breaks;
        self.continues = continues;
        self.inline.pop();
        self.goto(exit, at);
        self.block = skip;
        self.b.write_var(result, self.block, none);
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
        self.b.read_var(result, self.block)
    }
}

fn binary_op(op: &str) -> Option<OpKind> {
    Some(match op {
        "+" => OpKind::Add,
        "-" => OpKind::Sub,
        "*" | "**" => OpKind::Mul,
        "/" => OpKind::Div,
        "%" => OpKind::Rem,
        "&" => OpKind::And,
        "|" => OpKind::Or,
        "^" => OpKind::Xor,
        "<<" => OpKind::Shl,
        ">>" => OpKind::Shr,
        _ => return None,
    })
}
