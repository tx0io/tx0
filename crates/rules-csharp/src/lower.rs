//! Lowering C# members to the shared IR, for the analyses of values across calls.
//!
//! Methods, constructors, operators, conversions and the accessors of properties and
//! indexers with a body become a [`Body`] each, keyed by the namespace and their path:
//! `Orders.OrderService.Find`, `Orders.OrderService.<init>`, `Orders.User.Name.get`. An
//! instance member takes the receiver as its first parameter; a `set` or `init` accessor
//! takes `value`. Lambdas, anonymous methods and local functions are not lowered: a lambda
//! is a fresh object, and calls of local functions are unknown. Top-level statements are
//! not lowered.
//!
//! Locals, parameters, pattern variables, `foreach`, `using` and `catch` variables are SSA
//! values. A name that is no local is a field or property of the type when the type
//! declares one by that name ([`Place::Field`] of the receiver, or [`Place::Global`] for a
//! static one), else a global named as written. `a.P` reads [`Place::Field`] of `a`, and
//! `a[i]` [`Place::Index`]. A name that starts with an upper-case letter and is no local,
//! field or property names a type: `string.Empty`, `Console.Out` are globals, and calls
//! through it, `Environment.GetEnvironmentVariable(...)`, are static calls of the text as
//! written. A method called without a receiver is a virtual call on the receiver when the
//! type declares it as an instance method, a static call of `:Type.Method` when it
//! declares it static (the `:` marks a function of this file). Other calls on a value are
//! virtual calls by name; analyses treat the receiver as dereferenced. `new T(...)`
//! allocates and calls `T.<init>`; its value is the allocation.
//!
//! What matters for nullness is spelled out: `a?.b`, `a?.M()` and `a?[i]` leave the whole
//! conditional access with `null` where `a` is null; `??` and `??=` branch on null; `&&`,
//! `||` and `?:` branch; `x is null`, `x is not null`, `x == null` compare with null; type
//! patterns (`x is T t`, `x is {}`) hold only where `x` is not null; `x!` is the intrinsic
//! `cs.nonnull` of `x`, an assertion; `x as T` is the intrinsic `cs.as`, whose result
//! nothing is known of; `string.IsNullOrEmpty(x)` and `IsNullOrWhiteSpace` are true where
//! `x` is null; `ArgumentNullException.ThrowIfNull(x)`, `Debug.Assert(c)` and
//! `x ?? throw ...` continue only where their condition holds; `ReferenceEquals(a, b)`
//! compares. `await e` is the value of `e`, and the sites of awaited calls are listed, so
//! that what an `async` method returns applies to its awaited result. Variables passed as
//! `out` or `ref` hold an unknown value after the call.
//!
//! Inside a `try` with `catch` clauses, every call may continue at the handler, which runs
//! one of the clauses; a `finally` block runs once after the statement. A `switch` runs one
//! of its sections; a section with a `case null` runs where the value is null. What is
//! not understood, and what nests deeper than a limit, is an opaque value and marks the
//! body [`BodyFlags::OPAQUE`].

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use tx0_csharp::kind::*;
use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::syntax::{has_modifier, has_word_modifier, operation, unparen};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// How many statements and expressions a body may lower, as a multiple of its tokens.
const BUDGET_PER_TOKEN: usize = 8;

/// How a parameter or result is declared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Declared {
    /// `T?`.
    Nullable,
    /// A type without `?` where nullable reference types are enabled.
    NonNull,
    /// No type, or a reference type where the nullable context is not known to be enabled.
    Unknown,
}

/// The nullable context of a member, from the `#nullable` directives before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NullableContext {
    Enabled,
    Disabled,
    /// No directive in the file; the project's setting decides.
    Unknown,
}

/// What a member's declaration says about nullness.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Signature {
    pub params: Vec<Declared>,
    pub ret: Declared,
    pub context: NullableContext,
}

/// The bodies of one file.
#[derive(Debug, Default)]
pub struct Lowered {
    /// In the order of their syntax nodes.
    pub bodies: Vec<LoweredBody>,
}

/// A lowered member.
#[derive(Debug)]
pub struct LoweredBody {
    pub node: NodeId,
    pub body: Body,
    /// The path within the namespace: `OrderService.Find`.
    pub path: String,
    /// The type, for instance members.
    pub class: Option<String>,
    pub signature: Signature,
    /// The sites of calls whose result is awaited.
    pub awaited: HashSet<u32>,
    /// The type declares more methods of this name, which calls are not told apart from.
    pub overloaded: bool,
}

impl Lowered {
    /// Lowers every member of a file.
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

/// The members of a type that names in its bodies can refer to.
#[derive(Debug, Default)]
pub(crate) struct TypeInfo {
    /// Fields and properties, with whether they are static.
    pub(crate) fields: HashMap<Vec<u8>, bool>,
    /// Methods, with whether they are static.
    pub(crate) methods: HashMap<Vec<u8>, bool>,
    /// Methods declared more than once, with or without a body.
    pub(crate) overloaded: HashSet<Vec<u8>>,
}

const TYPES: [tx0_syntax::SyntaxKind; 4] = [CLASS_DECL, STRUCT_DECL, RECORD_DECL, INTERFACE_DECL];

fn lower_file(tree: &SyntaxTree) -> Lowered {
    let mut out = Vec::new();
    let text = tree.text();
    walk(tree.root(), "", "", text, &mut out);
    out.sort_by_key(|b| b.node);
    Lowered { bodies: out }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Walks namespaces and types, lowering the members of each type.
fn walk(node: SyntaxNode<'_>, namespace: &str, prefix: &str, text: &[u8], out: &mut Vec<LoweredBody>) {
    for child in node.children() {
        let k = child.kind();
        if k == NAMESPACE_DECL || k == FILE_SCOPED_NAMESPACE_DECL {
            let name = child.child(QUALIFIED_NAME).map(|n| lossy(n.text())).unwrap_or_default();
            let ns = join(namespace, &name);
            if let Some(body) = child.child(NAMESPACE_BODY) {
                walk(body, &ns, "", text, out);
            } else {
                walk(child, &ns, "", text, out);
            }
        } else if TYPES.contains(&k) {
            let name = crate::syntax::name_text(child);
            let path = join(prefix, &name);
            let info = type_info(child);
            for member in crate::syntax::members(child) {
                lower_member(member, namespace, &path, &info, text, out);
            }
            if let Some(body) = child.child(TYPE_BODY) {
                walk(body, namespace, &path, text, out);
            }
        }
    }
}

pub(crate) fn type_info(ty: SyntaxNode<'_>) -> TypeInfo {
    let mut info = TypeInfo::default();
    // A record's positional parameters are properties.
    if let Some(list) = ty.child(PARAM_LIST) {
        for p in list.children().filter(|p| p.kind() == PARAM) {
            if let Some(n) = p.child(NAME) {
                info.fields.insert(n.text().to_vec(), false);
            }
        }
    }
    for member in crate::syntax::members(ty) {
        let k = member.kind();
        let static_ = has_modifier(member, STATIC_KW) || has_modifier(member, CONST_KW);
        if k == FIELD_DECL || k == EVENT_FIELD_DECL {
            for d in member.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                if let Some(n) = d.child(NAME) {
                    info.fields.insert(n.text().to_vec(), static_);
                }
            }
        } else if k == PROPERTY_DECL || k == EVENT_DECL {
            if let Some(n) = member.child(NAME) {
                info.fields.insert(n.text().to_vec(), static_);
            }
        } else if k == METHOD_DECL
            && let Some(n) = member.child(NAME)
        {
            if info.methods.contains_key(n.text()) {
                info.overloaded.insert(n.text().to_vec());
            }
            let e = info.methods.entry(n.text().to_vec()).or_insert(static_);
            *e = *e && static_;
        }
    }
    info
}

/// The nullable context at an offset, from the last `#nullable` directive before it.
fn context_at(text: &[u8], offset: u32) -> NullableContext {
    let before = &text[..(offset as usize).min(text.len())];
    let needle = b"#nullable";
    let Some(at) = before.windows(needle.len()).rposition(|w| w == needle) else {
        return NullableContext::Unknown;
    };
    let rest = &before[at + needle.len()..];
    let word: Vec<u8> = rest
        .iter()
        .skip_while(|c| c.is_ascii_whitespace())
        .take_while(|c| c.is_ascii_alphabetic())
        .copied()
        .collect();
    match word.as_slice() {
        b"enable" => NullableContext::Enabled,
        b"disable" => NullableContext::Disabled,
        _ => NullableContext::Unknown,
    }
}

/// How a type is declared, in a context.
fn declared(ty: Option<SyntaxNode<'_>>, context: NullableContext) -> Declared {
    match ty {
        Some(t) if t.kind() == NULLABLE_TYPE => Declared::Nullable,
        Some(t) if t.kind() == PREDEFINED_TYPE && t.text() != b"string" && t.text() != b"object" => {
            Declared::NonNull
        }
        Some(_) if context == NullableContext::Enabled => Declared::NonNull,
        _ => Declared::Unknown,
    }
}

/// The type of a declaration: its first child that is a type.
pub(crate) fn type_node(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.children().find(|c| {
        matches!(c.kind(), k if k == PREDEFINED_TYPE || k == NAMED_TYPE || k == NULLABLE_TYPE || k == ARRAY_TYPE
            || k == TUPLE_TYPE || k == POINTER_TYPE || k == REF_TYPE)
    })
}

fn lower_member(
    member: SyntaxNode<'_>,
    namespace: &str,
    class: &str,
    info: &TypeInfo,
    text: &[u8],
    out: &mut Vec<LoweredBody>,
) {
    let k = member.kind();
    let static_ = has_modifier(member, STATIC_KW);
    let context = context_at(text, member.text_range().start);
    let params = member.child(PARAM_LIST).or_else(|| member.child(BRACKETED_PARAM_LIST));
    let param_decls: Vec<Declared> = params
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
        .map(|p| declared(type_node(p), context))
        .collect();
    let mut emit = |node: SyntaxNode<'_>, name: String, body: SyntaxNode<'_>, setter: bool, ret: Declared| {
        let path = join(class, &name);
        let receiver = !static_ && k != OPERATOR_DECL && k != CONVERSION_DECL;
        let async_ = has_word_modifier(member, "async");
        let iterator = body.descendants().any(|d| d.kind() == YIELD_STMT);
        let kind = if iterator {
            BodyKind::Generator
        } else if async_ {
            BodyKind::Async
        } else if receiver {
            BodyKind::Method
        } else {
            BodyKind::Function
        };
        let mut params_out = param_decls.clone();
        if setter {
            params_out.push(ret);
        }
        let (lowered, awaited) =
            Fn::lower(namespace, &path, kind, receiver, params, setter, body, node, info);
        out.push(LoweredBody {
            node: node.id(),
            body: lowered,
            path,
            class: receiver.then(|| class.to_owned()),
            signature: Signature {
                params: params_out,
                ret: if setter { Declared::Unknown } else { ret },
                context,
            },
            awaited,
            overloaded: k == METHOD_DECL
                && info.overloaded.contains(crate::syntax::name_text(member).as_bytes()),
        });
    };
    let ret = declared(type_node(member), context);
    if k == METHOD_DECL || k == OPERATOR_DECL || k == CONVERSION_DECL {
        if let Some(body) = crate::syntax::body(member) {
            let name = if k == METHOD_DECL { crate::syntax::name_text(member) } else { "op".to_owned() };
            emit(member, name, body, false, ret);
        }
    } else if k == CONSTRUCTOR_DECL {
        if let Some(body) = crate::syntax::body(member) {
            emit(member, "<init>".to_owned(), body, false, Declared::NonNull);
        }
    } else if k == PROPERTY_DECL || k == INDEXER_DECL {
        let name = if k == PROPERTY_DECL { crate::syntax::name_text(member) } else { "this[]".to_owned() };
        if let Some(arrow) = member.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child) {
            emit(member, format!("{name}.get"), arrow, false, ret);
        }
        for accessor in member.child(ACCESSOR_LIST).into_iter().flat_map(SyntaxNode::children) {
            let Some(body) = crate::syntax::body(accessor) else { continue };
            let Some(word) = accessor.child_tokens().find(|t| t.kind() == IDENT || t.kind() == GET_KW_LIKE)
            else {
                continue;
            };
            let word = lossy(word.text());
            let setter = word != "get";
            emit(accessor, format!("{name}.{word}"), body, setter, ret);
        }
    }
}

/// Accessor keywords are contextual: `IDENT` tokens.
const GET_KW_LIKE: tx0_syntax::SyntaxKind = IDENT;

/// Where `break` and `continue` go.
#[derive(Clone, Copy)]
struct Jumps {
    brk: Option<BlockId>,
    cont: Option<BlockId>,
}

struct Fn<'s, 'a> {
    b: Builder,
    info: &'s TypeInfo,
    class: String,
    this: Option<ValueId>,
    block: BlockId,
    scopes: Vec<HashMap<&'a [u8], Var>>,
    jumps: Vec<Jumps>,
    handlers: Vec<BlockId>,
    /// Optional chains being lowered, innermost last: where `?.` that finds null goes, and
    /// the variable for the chain's value.
    chains: Vec<(BlockId, Var)>,
    awaited: HashSet<u32>,
    /// Calls so far, which is the site of the next one.
    sites: u32,
    /// The site of the last call of an invocation.
    last_site: Option<u32>,
    depth: u32,
    budget: usize,
}

fn span(node: SyntaxNode<'_>) -> Span {
    let r = node.text_range();
    Span::new(r.start, r.end)
}

impl<'s, 'a> Fn<'s, 'a> {
    #[allow(clippy::too_many_arguments, reason = "the parts of a member")]
    fn lower(
        namespace: &str,
        path: &str,
        kind: BodyKind,
        receiver: bool,
        params: Option<SyntaxNode<'a>>,
        setter: bool,
        body: SyntaxNode<'a>,
        node: SyntaxNode<'a>,
        info: &'s TypeInfo,
    ) -> (Body, HashSet<u32>) {
        let key = || FuncKey { package: namespace.into(), path: path.into() };
        let tokens = node.descendants().count().max(1);
        let class = path.rsplit_once('.').map_or(String::new(), |(c, _)| c.to_owned());
        let class = class.strip_suffix(".this[]").map_or(class.clone(), str::to_owned);
        let mut f = Fn {
            b: Builder::new(key(), kind, span(node)),
            info,
            class,
            this: None,
            block: BlockId::ENTRY,
            scopes: vec![HashMap::new()],
            jumps: Vec::new(),
            handlers: Vec::new(),
            chains: Vec::new(),
            awaited: HashSet::new(),
            sites: 0,
            last_site: None,
            depth: 0,
            budget: tokens * BUDGET_PER_TOKEN,
        };
        if receiver {
            f.this = Some(f.b.add_param("this", ParamKind::Receiver, span(node)));
        }
        for p in params.into_iter().flat_map(SyntaxNode::children).filter(|p| p.kind() == PARAM) {
            let name = p.child(NAME).map_or(&b"_"[..], |n| n.text());
            let v = f.b.add_param(&lossy(name), ParamKind::Positional, span(p));
            f.bind(name, v);
        }
        if setter {
            let v = f.b.add_param("value", ParamKind::Positional, span(node));
            f.bind(b"value", v);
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
        let awaited = std::mem::take(&mut f.awaited);
        if let Ok(body) = f.b.finish() {
            (body, awaited)
        } else {
            let mut b = Builder::new(key(), kind, span(node));
            b.set_flag(BodyFlags::OPAQUE);
            b.terminate(BlockId::ENTRY, Terminator::Return(Vec::new()), span(node));
            (
                b.finish().unwrap_or_else(|_| unreachable!("a body with one returning block is valid")),
                HashSet::new(),
            )
        }
    }

    // Variables.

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
        self.b.intrinsic(self.block, "cs.choice", Vec::new(), at)
    }

    fn opaque(&mut self, name: &str, args: Vec<ValueId>, at: Span) -> ValueId {
        self.b.set_flag(BodyFlags::OPAQUE);
        let sym = self.b.intern(name);
        self.b.op(self.block, OpKind::Opaque(sym), args, at)
    }

    fn null(&mut self, at: Span) -> ValueId {
        self.b.constant(self.block, Constant::Null, at)
    }

    /// Throws unless `cond` holds.
    fn require(&mut self, cond: ValueId, at: Span) {
        let ok = self.b.new_block(at);
        let fail = self.b.new_block(at);
        self.branch(cond, ok, fail, at);
        self.b.seal(ok);
        self.b.seal(fail);
        self.block = fail;
        let error = self.global("System.Exception", at);
        self.b.terminate(fail, Terminator::Throw(error), at);
        self.block = ok;
    }

    // Statements.

    fn stmts(&mut self, block: SyntaxNode<'a>) {
        self.scopes.push(HashMap::new());
        for stmt in block.children() {
            self.stmt(stmt);
        }
        self.scopes.pop();
    }

    fn stmt(&mut self, stmt: SyntaxNode<'a>) {
        if self.depth >= MAX_DEPTH || self.budget == 0 {
            self.b.set_flag(BodyFlags::OPAQUE);
            return;
        }
        self.budget -= 1;
        self.depth += 1;
        self.stmt_inner(stmt);
        self.depth -= 1;
    }

    /// A statement in a scope of its own, as the body of a loop or branch.
    fn scoped(&mut self, stmt: SyntaxNode<'a>) {
        self.scopes.push(HashMap::new());
        self.stmt(stmt);
        self.scopes.pop();
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of statement")]
    fn stmt_inner(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let k = stmt.kind();
        if k == BLOCK || k == CHECKED_STMT || k == UNSAFE_STMT {
            if let Some(b) = if k == BLOCK { Some(stmt) } else { stmt.child(BLOCK) } {
                self.stmts(b);
            }
        } else if k == LOCAL_DECL {
            self.local_decl(stmt);
        } else if k == EXPR_STMT {
            if let Some(e) = stmt.first_child() {
                self.expr(e);
            }
        } else if k == EMPTY_STMT || k == LOCAL_FUNCTION {
        } else if k == LABELED_STMT {
            if let Some(inner) = stmt.children().find(|c| c.kind() != NAME) {
                self.stmt(inner);
            }
        } else if k == IF_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let Some(&cond) = parts.first() else { return };
            let then = self.b.new_block(at);
            let else_ = self.b.new_block(at);
            let join = self.b.new_block(at);
            self.cond(cond, then, else_, at);
            self.b.seal(then);
            self.b.seal(else_);
            self.block = then;
            if let Some(&s) = parts.get(1) {
                self.scoped(s);
            }
            self.goto(join, at);
            self.block = else_;
            if let Some(&s) = parts.get(2) {
                self.scoped(s);
            }
            self.goto(join, at);
            self.b.seal(join);
            self.block = join;
        } else if k == WHILE_STMT || k == DO_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let (cond, body) = if k == WHILE_STMT {
                (parts.first().copied(), parts.get(1).copied())
            } else {
                (parts.get(1).copied(), parts.first().copied())
            };
            self.looping(None, cond, None, body, k == DO_STMT, at);
        } else if k == FOR_STMT {
            self.scopes.push(HashMap::new());
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let body = parts.last().copied();
            let init = parts.iter().copied().find(|p| p.kind() == LOCAL_DECL || p.kind() == FOR_INIT);
            let update = parts.iter().copied().find(|p| p.kind() == FOR_UPDATE);
            let cond = parts[..parts.len().saturating_sub(1)]
                .iter()
                .copied()
                .find(|p| p.kind() != LOCAL_DECL && p.kind() != FOR_INIT && p.kind() != FOR_UPDATE);
            if let Some(init) = init {
                if init.kind() == LOCAL_DECL {
                    self.local_decl(init);
                } else {
                    for e in init.children() {
                        self.expr(e);
                    }
                }
            }
            self.looping(None, cond, update, body, false, at);
            self.scopes.pop();
        } else if k == FOREACH_STMT {
            self.foreach(stmt);
        } else if k == SWITCH_STMT {
            self.switch(stmt);
        } else if k == BREAK_STMT || k == CONTINUE_STMT {
            let target = self.jumps.iter().rev().find_map(|j| if k == BREAK_STMT { j.brk } else { j.cont });
            match target {
                Some(t) => self.goto(t, at),
                None => self.b.set_flag(BodyFlags::OPAQUE),
            }
            self.dead(at);
        } else if k == RETURN_STMT {
            let values = match stmt.first_child() {
                Some(e) => vec![self.expr(e)],
                None => Vec::new(),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Return(values), at);
            }
            self.dead(at);
        } else if k == THROW_STMT {
            let v = match stmt.first_child() {
                Some(e) => self.expr(e),
                None => self.global("System.Exception", at),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Throw(v), at);
            }
            self.dead(at);
        } else if k == YIELD_STMT {
            if let Some(e) = stmt.first_child() {
                self.expr(e);
            }
            // `yield break` ends the iterator.
            if stmt.child_tokens().any(|t| t.kind() == BREAK_KW) {
                if !self.b.is_terminated(self.block) {
                    self.b.terminate(self.block, Terminator::Return(Vec::new()), at);
                }
                self.dead(at);
            }
        } else if k == TRY_STMT {
            self.try_stmt(stmt);
        } else if k == USING_STMT || k == LOCK_STMT || k == FIXED_STMT {
            self.scopes.push(HashMap::new());
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            if let Some((body, heads)) = parts.split_last() {
                for h in heads {
                    if h.kind() == LOCAL_DECL {
                        self.local_decl(*h);
                    } else {
                        self.expr(*h);
                    }
                }
                self.stmt(*body);
            }
            self.scopes.pop();
        } else {
            self.b.set_flag(BodyFlags::OPAQUE);
        }
    }

    fn local_decl(&mut self, decl: SyntaxNode<'a>) {
        for d in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
            let Some(name) = d.child(NAME) else { continue };
            let init = d.children().filter(|c| c.kind() != NAME && c.kind() != BRACKETED_ARG_LIST).last();
            let v = match init {
                Some(e) => self.expr(e),
                None => self.b.constant(self.block, Constant::Undef, span(d)),
            };
            self.bind(name.text(), v);
        }
    }

    /// A loop: `init` already lowered; `cond` tested before the body, or after it for `do`.
    fn looping(
        &mut self,
        _init: Option<SyntaxNode<'a>>,
        cond: Option<SyntaxNode<'a>>,
        update: Option<SyntaxNode<'a>>,
        body: Option<SyntaxNode<'a>>,
        test_after: bool,
        at: Span,
    ) {
        let head = self.b.new_block(at);
        let body_block = self.b.new_block(at);
        let next = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.goto(if test_after { body_block } else { head }, at);
        self.block = head;
        if let Some(c) = cond {
            self.cond(c, body_block, exit, at);
        } else {
            let c = self.b.constant(self.block, Constant::Bool(true), at);
            self.branch(c, body_block, exit, at);
        }
        self.b.seal(body_block);
        self.block = body_block;
        self.jumps.push(Jumps { brk: Some(exit), cont: Some(next) });
        if let Some(body) = body {
            self.scoped(body);
        }
        self.jumps.pop();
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

    fn foreach(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
        let Some((&body, rest)) = parts.split_last() else { return };
        let Some(&iterable) = rest.last() else { return };
        let collection = self.expr(iterable);
        self.scopes.push(HashMap::new());
        let head = self.b.new_block(at);
        let body_block = self.b.new_block(at);
        let exit = self.b.new_block(at);
        // Iterating reads the collection, which must not be null.
        let first = self.b.load(self.block, Place::Index { base: collection, key: None }, at);
        let _ = first;
        self.goto(head, at);
        self.block = head;
        let c = self.choice(at);
        self.branch(c, body_block, exit, at);
        self.b.seal(body_block);
        self.block = body_block;
        let element = self.b.intrinsic(self.block, "cs.element", vec![collection], at);
        if let Some(name) = rest.iter().find(|p| p.kind() == NAME) {
            self.bind(name.text(), element);
        }
        self.jumps.push(Jumps { brk: Some(exit), cont: Some(head) });
        self.scoped(body);
        self.jumps.pop();
        self.goto(head, at);
        self.b.seal(head);
        self.b.seal(exit);
        self.block = exit;
        self.scopes.pop();
    }

    fn switch(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let Some(subject) = stmt.children().find(|c| c.kind() != SWITCH_SECTION) else { return };
        let on = self.expr(subject);
        let exit = self.b.new_block(at);
        self.jumps.push(Jumps { brk: Some(exit), cont: None });
        let sections: Vec<SyntaxNode<'a>> = stmt.children().filter(|c| c.kind() == SWITCH_SECTION).collect();
        for section in sections {
            let null_case = section.children().filter(|l| l.kind() == CASE_LABEL).any(|l| {
                l.first_child()
                    .is_some_and(|p| p.kind() == CONSTANT_PATTERN && is_null_literal(p.first_child()))
            });
            let c = if null_case {
                let n = self.null(at);
                self.b.op(self.block, OpKind::Eq, vec![on, n], at)
            } else {
                self.choice(at)
            };
            let run = self.b.new_block(at);
            let skip = self.b.new_block(at);
            self.branch(c, run, skip, at);
            self.b.seal(run);
            self.b.seal(skip);
            self.block = run;
            self.scopes.push(HashMap::new());
            for s in section.children().filter(|c| c.kind() != CASE_LABEL && c.kind() != DEFAULT_LABEL) {
                self.stmt(s);
            }
            self.scopes.pop();
            self.goto(exit, at);
            self.block = skip;
        }
        self.goto(exit, at);
        self.jumps.pop();
        self.b.seal(exit);
        self.block = exit;
    }

    fn try_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let catches: Vec<SyntaxNode<'a>> = stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
        let finally = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK));
        let after = self.b.new_block(at);
        let handler = if catches.is_empty() {
            None
        } else {
            let (h, thrown) = self.b.new_handler_block(at);
            Some((h, thrown))
        };
        if let Some((h, _)) = handler {
            self.handlers.push(h);
        }
        if let Some(body) = stmt.child(BLOCK) {
            self.stmts(body);
        }
        if handler.is_some() {
            self.handlers.pop();
        }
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
                if let Some(name) = clause.child(CATCH_DECL).and_then(|d| d.child(NAME)) {
                    self.bind(name.text(), thrown);
                }
                if let Some(filter) = clause.child(CATCH_FILTER).and_then(tx0_syntax::SyntaxNode::first_child)
                {
                    self.expr(filter);
                }
                if let Some(body) = clause.child(BLOCK) {
                    self.stmts(body);
                }
                self.scopes.pop();
                self.goto(after, at);
                self.block = skip;
            }
        }
        self.b.seal(after);
        self.block = after;
        if let Some(finally) = finally {
            self.stmts(finally);
        }
    }

    // Expressions.

    fn expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        if self.depth >= MAX_DEPTH || self.budget == 0 {
            return self.opaque("deep", Vec::new(), span(e));
        }
        self.budget -= 1;
        self.depth += 1;
        let v = self.expr_inner(e);
        self.depth -= 1;
        v
    }

    fn global(&mut self, name: &str, at: Span) -> ValueId {
        let sym = self.b.intern(name);
        self.b.load(self.block, Place::Global(sym), at)
    }

    /// Whether a name refers to a type rather than a value: no local, field or property,
    /// and written with an upper-case letter first.
    fn names_type(&self, e: SyntaxNode<'_>) -> bool {
        let e = unparen(e);
        if e.kind() == PREDEFINED_TYPE {
            return true;
        }
        if e.kind() == MEMBER_ACCESS {
            return e.first_child().is_some_and(|b| self.names_type(b));
        }
        if e.kind() != NAME_REF {
            return false;
        }
        let Some(name) = e.child_token(IDENT) else { return false };
        let text = name.text();
        self.local(text).is_none()
            && !self.info.fields.contains_key(text)
            && text.first().is_some_and(u8::is_ascii_uppercase)
    }

    fn name_value(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(name) = e.child_token(IDENT) else { return self.opaque("name", Vec::new(), at) };
        let text = name.text();
        if let Some(var) = self.local(text) {
            return self.b.read_var(var, self.block);
        }
        if let Some(&static_) = self.info.fields.get(text) {
            let field = self.b.intern(&lossy(text));
            return if let (false, Some(this)) = (static_, self.this) {
                self.b.load(self.block, Place::Field { base: this, field }, at)
            } else {
                let q = format!("{}.{}", self.class, lossy(text));
                self.global(&q, at)
            };
        }
        self.global(&lossy(text), at)
    }

    #[allow(
        clippy::too_many_lines,
        clippy::many_single_char_names,
        reason = "one arm per kind of expression"
    )]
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
                Some((REAL_LITERAL | CHAR_LITERAL, t)) => Constant::Number(lossy(t).into()),
                Some((STRING_LITERAL, _)) => {
                    Constant::Str(crate::syntax::string_value(e).unwrap_or_default().into_bytes().into())
                }
                _ => Constant::Zero,
            };
            return self.b.constant(self.block, value, at);
        }
        if k == INTERPOLATED_STRING {
            for hole in e.children().filter(|c| c.kind() == INTERPOLATION) {
                if let Some(inner) = hole.first_child() {
                    self.expr(inner);
                }
            }
            return self.b.constant(self.block, Constant::Str(Box::default()), at);
        }
        if k == NAME_REF {
            return self.name_value(e);
        }
        if k == THIS_EXPR || k == BASE_EXPR {
            return match self.this {
                Some(v) => v,
                None => self.global("this", at),
            };
        }
        if k == PAREN_EXPR || k == CHECKED_EXPR || k == REF_EXPR {
            return match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.opaque("paren", Vec::new(), at),
            };
        }
        if k == CAST_EXPR {
            return match e.children().last() {
                Some(inner) => self.expr(inner),
                None => self.opaque("cast", Vec::new(), at),
            };
        }
        if k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS || k == ELEMENT_ACCESS {
            return self.access(e);
        }
        if k == INVOCATION_EXPR {
            return self.invocation(e);
        }
        if k == OBJECT_CREATION || k == IMPLICIT_OBJECT_CREATION {
            let mut args = Vec::new();
            if let Some(list) = e.child(ARG_LIST) {
                for arg in list.children() {
                    args.push(self.arg(arg));
                }
            }
            let obj = self.b.alloc(self.block, None, at);
            if let Some(init) = e.child(INITIALIZER_EXPR) {
                self.initializer(init);
            }
            let ty = e
                .children()
                .find(|c| c.kind() == NAMED_TYPE)
                .map_or_else(|| "new".to_owned(), |t| lossy(t.text()));
            let callee = Callee::Static(self.b.intern(&format!("{ty}.<init>")));
            self.call_with(callee, args, at);
            return obj;
        }
        if [
            ARRAY_CREATION,
            IMPLICIT_ARRAY_CREATION,
            ANONYMOUS_OBJECT_CREATION,
            COLLECTION_EXPR,
            STACKALLOC_EXPR,
            TUPLE_EXPR,
        ]
        .contains(&k)
        {
            for child in e.children() {
                if child.kind() == INITIALIZER_EXPR {
                    self.initializer(child);
                } else if child.kind() == ARG {
                    self.arg(child);
                } else if child.kind() == BRACKETED_ARG_LIST {
                    for a in child.children() {
                        self.arg(a);
                    }
                } else if is_expr(child) {
                    self.expr(child);
                }
            }
            return self.b.alloc(self.block, None, at);
        }
        if k == LAMBDA_EXPR || k == ANONYMOUS_METHOD {
            return self.b.alloc(self.block, None, at);
        }
        if k == TYPEOF_EXPR || k == SIZEOF_EXPR {
            return self.b.alloc(self.block, None, at);
        }
        if k == DEFAULT_EXPR {
            return self.b.constant(self.block, Constant::Zero, at);
        }
        if k == ASSIGN_EXPR {
            return self.assignment(e);
        }
        if k == BINARY_EXPR {
            return self.binary(e);
        }
        if k == PREFIX_EXPR || k == POSTFIX_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
            let token = e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
            let v = self.expr(inner);
            return match token {
                Some(BANG) if k == POSTFIX_EXPR => self.b.intrinsic(self.block, "cs.nonnull", vec![v], at),
                Some(BANG) => self.b.op(self.block, OpKind::Not, vec![v], at),
                Some(MINUS) => self.b.op(self.block, OpKind::Neg, vec![v], at),
                Some(TILDE) => self.b.op(self.block, OpKind::BitNot, vec![v], at),
                Some(PLUS2 | MINUS2) => {
                    let one = self.b.constant(self.block, Constant::Int(1), at);
                    let new = self.b.op(self.block, OpKind::Add, vec![v, one], at);
                    self.assign(inner, new);
                    new
                }
                Some(PLUS) => v,
                _ => self.opaque("unary", vec![v], at),
            };
        }
        if k == CONDITIONAL_EXPR {
            let parts: Vec<SyntaxNode<'a>> = e.children().collect();
            return match parts.as_slice() {
                [c, a, b] => self.select(*c, *a, *b, at),
                _ => self.opaque("conditional", Vec::new(), at),
            };
        }
        if k == IS_EXPR {
            return self.is_expr(e);
        }
        if k == AS_EXPR {
            let v = match e.first_child() {
                Some(inner) => self.expr(inner),
                None => return self.opaque("as", Vec::new(), at),
            };
            return self.b.intrinsic(self.block, "cs.as", vec![v], at);
        }
        if k == AWAIT_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("await", Vec::new(), at) };
            let inner = strip_configure_await(unparen(inner));
            let v = self.expr(inner);
            if unparen(inner).kind() == INVOCATION_EXPR
                && let Some(site) = self.last_site
            {
                self.awaited.insert(site);
            }
            return v;
        }
        if k == THROW_EXPR {
            let v = match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.global("System.Exception", at),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Throw(v), at);
            }
            self.dead(at);
            return self.b.constant(self.block, Constant::Undef, at);
        }
        if k == DECLARATION_EXPR {
            let v = self.b.constant(self.block, Constant::Undef, at);
            if let Some(name) = e.child(NAME) {
                self.bind(name.text(), v);
            }
            return v;
        }
        let mut args = Vec::new();
        for child in e.children().filter(|c| is_expr(*c)) {
            args.push(self.expr(child));
        }
        self.opaque("expression", args, at)
    }

    fn initializer(&mut self, init: SyntaxNode<'a>) {
        for part in init.children() {
            if part.kind() == ASSIGN_EXPR {
                if let Some(op) = operation(part) {
                    self.expr(op.right);
                }
            } else if part.kind() == INITIALIZER_EXPR {
                self.initializer(part);
            } else if is_expr(part) {
                self.expr(part);
            }
        }
    }

    /// The value of an argument; `out` and `ref` arguments are assigned after the call by
    /// [`Self::outs`].
    fn arg(&mut self, arg: SyntaxNode<'a>) -> ValueId {
        let at = span(arg);
        let inner = if arg.kind() == ARG { arg.children().last() } else { Some(arg) };
        match inner {
            Some(e) if e.kind() == DECLARATION_EXPR => self.b.constant(self.block, Constant::Undef, at),
            Some(e) => self.expr(e),
            None => self.opaque("arg", Vec::new(), at),
        }
    }

    /// After a call: `out` and `ref` arguments hold an unknown value.
    fn outs(&mut self, list: Option<SyntaxNode<'a>>, at: Span) {
        for arg in list.into_iter().flat_map(SyntaxNode::children).filter(|a| a.kind() == ARG) {
            let by_ref = arg.child_tokens().any(|t| t.kind() == OUT_KW || t.kind() == REF_KW);
            if !by_ref {
                continue;
            }
            let Some(target) = arg.children().last() else { continue };
            let v = self.b.intrinsic(self.block, "cs.out", Vec::new(), at);
            if target.kind() == DECLARATION_EXPR {
                if let Some(name) = target.child(NAME) {
                    self.bind(name.text(), v);
                }
            } else {
                self.assign(target, v);
            }
        }
    }

    fn call_with(&mut self, callee: Callee, args: Vec<ValueId>, at: Span) -> ValueId {
        let unwind = self.handlers.last().map(|&h| Edge::to(h));
        let (block, dsts) = self.b.call(self.block, callee, args, 1, unwind, at);
        self.block = block;
        dsts[0]
    }

    fn assignment(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(op) = operation(e) else { return self.opaque("assign", Vec::new(), at) };
        let value = match op.operator {
            "=" => {
                if op.right.kind() == INITIALIZER_EXPR {
                    self.initializer(op.right);
                    self.b.alloc(self.block, None, at)
                } else {
                    self.expr(op.right)
                }
            }
            "??=" => self.nullish(op.left, op.right, at),
            other => {
                let old = self.expr(op.left);
                let r = self.expr(op.right);
                let kind = binary_op(other.trim_end_matches('=')).unwrap_or(OpKind::Add);
                self.b.op(self.block, kind, vec![old, r], at)
            }
        };
        self.assign(op.left, value);
        value
    }

    fn assign(&mut self, target: SyntaxNode<'a>, value: ValueId) {
        let at = span(target);
        let target = unparen(target);
        let k = target.kind();
        if k == NAME_REF {
            let Some(name) = target.child_token(IDENT) else { return };
            let text = name.text();
            if let Some(var) = self.local(text) {
                self.b.write_var(var, self.block, value);
                return;
            }
            let field = self.b.intern(&lossy(text));
            if let (Some(false), Some(this)) = (self.info.fields.get(text), self.this) {
                self.b.store(self.block, Place::Field { base: this, field }, value, at);
            } else {
                let sym = self.b.intern(&lossy(text));
                self.b.store(self.block, Place::Global(sym), value, at);
            }
        } else if k == MEMBER_ACCESS {
            let (Some(base), Some(name)) = (target.first_child(), target.last_token()) else { return };
            if self.names_type(base) {
                let q = format!("{}.{}", lossy(base.text()), lossy(name.text()));
                let sym = self.b.intern(&q);
                self.b.store(self.block, Place::Global(sym), value, at);
                return;
            }
            let base = self.expr(base);
            let field = self.b.intern(&lossy(name.text()));
            self.b.store(self.block, Place::Field { base, field }, value, at);
        } else if k == ELEMENT_ACCESS {
            let Some(base) = target.first_child() else { return };
            let base = self.expr(base);
            let key = target
                .child(BRACKETED_ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .map(|a| self.arg(a));
            self.b.store(self.block, Place::Index { base, key }, value, at);
        } else if k == DECLARATION_EXPR {
            if let Some(name) = target.child(NAME) {
                self.bind(name.text(), value);
            }
        } else if k == TUPLE_EXPR {
            for arg in target.children() {
                if let Some(t) = arg.children().last() {
                    let part = self.b.load(self.block, Place::Index { base: value, key: None }, at);
                    self.assign(t, part);
                }
            }
        }
    }

    fn binary(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(op) = operation(e) else { return self.opaque("binary", Vec::new(), at) };
        match op.operator {
            "&&" | "||" => return self.short_circuit(op.left, op.right, op.operator == "&&", at),
            "??" => return self.nullish(op.left, op.right, at),
            _ => {}
        }
        // `x == default` tests for null where `x` is a reference, and for the empty value
        // where it is a struct: either way the other side is not used as a reference.
        let is_default = |n: SyntaxNode<'_>| n.kind() == DEFAULT_EXPR && n.text() == b"default";
        let compare = matches!(op.operator, "==" | "!=");
        let l = if compare && is_default(op.left) { self.null(at) } else { self.expr(op.left) };
        let r = if compare && is_default(op.right) { self.null(at) } else { self.expr(op.right) };
        let kind = match op.operator {
            "==" => OpKind::Eq,
            "!=" => OpKind::Ne,
            "<" => OpKind::Lt,
            ">" => OpKind::Gt,
            "<=" => OpKind::Le,
            ">=" => OpKind::Ge,
            other => binary_op(other).unwrap_or(OpKind::Add),
        };
        self.b.op(self.block, kind, vec![l, r], at)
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

    /// `l ?? r`: `l` where it is not null, else `r`.
    fn nullish(&mut self, l: SyntaxNode<'a>, r: SyntaxNode<'a>, at: Span) -> ValueId {
        let result = self.b.new_var("<nullish>");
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

    fn select(&mut self, c: SyntaxNode<'a>, a: SyntaxNode<'a>, b: SyntaxNode<'a>, at: Span) -> ValueId {
        let result = self.b.new_var("<select>");
        let then = self.b.new_block(at);
        let else_ = self.b.new_block(at);
        let join = self.b.new_block(at);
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
        let logic = match e.kind() {
            k if k == BINARY_EXPR => operation(e)
                .filter(|op| matches!(op.operator, "&&" | "||"))
                .map(|op| (op.left, op.right, op.operator == "&&")),
            _ => None,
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

    /// A value that is false where `v` is null, and `then` where it is not.
    fn non_null_and(&mut self, v: ValueId, at: Span, then: impl FnOnce(&mut Self) -> ValueId) -> ValueId {
        let result = self.b.new_var("<is>");
        let f = self.b.constant(self.block, Constant::Bool(false), at);
        self.b.write_var(result, self.block, f);
        let null = self.null(at);
        let set = self.b.op(self.block, OpKind::Ne, vec![v, null], at);
        let yes = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.branch(set, yes, join, at);
        self.b.seal(yes);
        self.block = yes;
        let m = then(self);
        self.b.write_var(result, self.block, m);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(result, self.block)
    }

    /// `v is pattern`.
    fn is_expr(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let parts: Vec<SyntaxNode<'a>> = e.children().collect();
        let [subject, pattern] = parts.as_slice() else { return self.opaque("is", Vec::new(), at) };
        let v = self.expr(*subject);
        self.pattern(v, *pattern, at)
    }

    /// Whether `v` matches a pattern, as a value that is true only where it matches.
    fn pattern(&mut self, v: ValueId, pattern: SyntaxNode<'a>, at: Span) -> ValueId {
        let k = pattern.kind();
        if k == CONSTANT_PATTERN {
            let Some(c) = pattern.first_child() else { return self.opaque("pattern", vec![v], at) };
            if c.text() == b"null" || c.text() == b"default" {
                let c = self.expr(c);
                return self.b.op(self.block, OpKind::Eq, vec![v, c], at);
            }
            // `v is Name` may name a type or a constant; either matches only a value that
            // is not null.
            return self.non_null_and(v, at, |f| {
                let c = f.expr(c);
                f.b.op(f.block, OpKind::Eq, vec![v, c], at)
            });
        }
        if matches!(k, k if k == NAMED_TYPE || k == PREDEFINED_TYPE || k == ARRAY_TYPE || k == NULLABLE_TYPE
            || k == TUPLE_TYPE)
        {
            let sym = self.b.intern(&lossy(pattern.text()));
            return self.non_null_and(v, at, |f| f.b.op(f.block, OpKind::TypeIs(sym), vec![v], at));
        }
        if k == NOT_PATTERN {
            let Some(inner) = pattern.first_child() else { return self.opaque("pattern", vec![v], at) };
            let m = self.pattern(v, inner, at);
            return self.b.op(self.block, OpKind::Not, vec![m], at);
        }
        if k == PAREN_PATTERN {
            return match pattern.first_child() {
                Some(inner) => self.pattern(v, inner, at),
                None => self.opaque("pattern", vec![v], at),
            };
        }
        if k == TYPE_PATTERN || k == DECLARATION_PATTERN || k == RECURSIVE_PATTERN {
            // Matches only a value that is not null; then its type, then its parts.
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
            if let Some(name) = pattern.child(NAME) {
                self.bind(name.text(), v);
            }
            let ty = pattern
                .first_child()
                .filter(|t| t.kind() != NAME)
                .map_or_else(String::new, |t| lossy(t.text()));
            let sym = self.b.intern(&ty);
            let m = self.b.op(self.block, OpKind::TypeIs(sym), vec![v], at);
            self.b.write_var(result, self.block, m);
            self.goto(join, at);
            self.b.seal(join);
            self.block = join;
            return self.b.read_var(result, self.block);
        }
        if k == VAR_PATTERN {
            if let Some(name) = pattern.child(NAME) {
                self.bind(name.text(), v);
            }
            return self.b.constant(self.block, Constant::Bool(true), at);
        }
        if k == DISCARD_PATTERN {
            return self.b.constant(self.block, Constant::Bool(true), at);
        }
        self.b.intrinsic(self.block, "cs.match", vec![v], at)
    }

    /// A member access, conditional access or element access, outside a chain or as part
    /// of one.
    fn access(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        let Some(base_node) = e.first_child() else { return self.opaque("access", Vec::new(), at) };
        if k == ELEMENT_ACCESS {
            let base = self.expr(base_node);
            self.chain_test(e, base, at);
            let key = e
                .child(BRACKETED_ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .map(|a| self.arg(a));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        let Some(name) = e.child_tokens().filter(|t| t.kind() == IDENT).last() else {
            return self.opaque("access", Vec::new(), at);
        };
        if k == MEMBER_ACCESS && self.names_type(base_node) {
            let q = format!("{}.{}", lossy(base_node.text()), lossy(name.text()));
            return self.global(&q, at);
        }
        let base = self.expr(base_node);
        if k == MEMBER_ACCESS && name.text() == b"HasValue" {
            // `x.HasValue` of a nullable value is `x != null`.
            let null = self.null(at);
            return self.b.op(self.block, OpKind::Ne, vec![base, null], at);
        }
        self.chain_test(e, base, at);
        let field = self.b.intern(&lossy(name.text()));
        self.b.load(self.block, Place::Field { base, field }, at)
    }

    fn invocation(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        let list = e.child(ARG_LIST);
        let arg_nodes: Vec<SyntaxNode<'a>> = list.into_iter().flat_map(SyntaxNode::children).collect();
        let callee = unparen(callee);
        let (target, name) = match callee.kind() {
            k if k == NAME_REF => {
                let name = callee.child_token(IDENT).map(|t| lossy(t.text())).unwrap_or_default();
                if name == "nameof" {
                    return self.b.constant(self.block, Constant::Str(Box::default()), at);
                }
                let target = if let Some(var) = self.local(name.as_bytes()) {
                    Callee::Value(self.b.read_var(var, self.block))
                } else {
                    match (self.info.methods.get(name.as_bytes()), self.this) {
                        (Some(false), Some(this)) => {
                            Callee::Virtual { receiver: this, selector: self.b.intern(&name) }
                        }
                        (Some(_), _) => Callee::Static(self.b.intern(&format!(":{}.{name}", self.class))),
                        (None, _) => Callee::Static(self.b.intern(&name)),
                    }
                };
                (target, name)
            }
            k if k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS => {
                let Some(base) = callee.first_child() else { return self.opaque("call", Vec::new(), at) };
                let name = callee
                    .child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .last()
                    .map(|t| lossy(t.text()))
                    .unwrap_or_default();
                if k == MEMBER_ACCESS && self.names_type(base) {
                    let q = format!("{}.{name}", lossy(base.text()));
                    if let Some(v) = self.special(&q, &name, &arg_nodes, at) {
                        return v;
                    }
                    (Callee::Static(self.b.intern(&q)), name)
                } else if base.kind() == BASE_EXPR {
                    (Callee::Unknown(self.b.intern("base")), name)
                } else {
                    let receiver = self.expr(base);
                    self.chain_test(callee, receiver, at);
                    (Callee::Virtual { receiver, selector: self.b.intern(&name) }, name)
                }
            }
            _ => {
                let v = self.expr(callee);
                (Callee::Value(v), String::new())
            }
        };
        if let Callee::Static(sym) = target {
            let q = self.b.symbol(sym).to_owned();
            if let Some(v) = self.special(&q, &name, &arg_nodes, at) {
                return v;
            }
        }
        let mut args = Vec::with_capacity(arg_nodes.len());
        for a in &arg_nodes {
            args.push(self.arg(*a));
        }
        let site_before = self.sites;
        let v = self.call_with(target, args, at);
        self.last_site = Some(site_before);
        self.outs(list, at);
        v
    }

    /// Calls whose meaning for nullness the lowering spells out.
    fn special(&mut self, q: &str, name: &str, args: &[SyntaxNode<'a>], at: Span) -> Option<ValueId> {
        let first = args.first().copied();
        match (q, name) {
            (
                "string.IsNullOrEmpty"
                | "String.IsNullOrEmpty"
                | "string.IsNullOrWhiteSpace"
                | "String.IsNullOrWhiteSpace",
                _,
            ) => {
                let x = self.arg(first?);
                // True where `x` is null; else whatever the call says.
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
                let sym = self.b.intern(q);
                let v = self.call_with(Callee::Static(sym), vec![x], at);
                self.b.write_var(result, self.block, v);
                self.goto(join, at);
                self.b.seal(join);
                self.block = join;
                Some(self.b.read_var(result, self.block))
            }
            (
                "ArgumentNullException.ThrowIfNull"
                | "ArgumentException.ThrowIfNullOrEmpty"
                | "ArgumentException.ThrowIfNullOrWhiteSpace",
                _,
            ) => {
                let x = self.arg(first?);
                let null = self.null(at);
                let set = self.b.op(self.block, OpKind::Ne, vec![x, null], at);
                self.require(set, at);
                Some(self.b.constant(self.block, Constant::Zero, at))
            }
            ("Debug.Assert" | "Trace.Assert" | "System.Diagnostics.Debug.Assert", _) => {
                let c = self.arg(first?);
                for a in &args[1..] {
                    self.arg(*a);
                }
                self.require(c, at);
                Some(self.b.constant(self.block, Constant::Zero, at))
            }
            (_, "ReferenceEquals") if args.len() == 2 => {
                let a = self.arg(args[0]);
                let b = self.arg(args[1]);
                Some(self.b.op(self.block, OpKind::Eq, vec![a, b], at))
            }
            _ => None,
        }
    }

    // Optional chains.

    fn chain(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let exit = self.b.new_block(at);
        let result = self.b.new_var("<chain>");
        self.chains.push((exit, result));
        let v = match e.kind() {
            k if k == INVOCATION_EXPR => self.invocation(e),
            k if k == POSTFIX_EXPR => {
                let inner = e.first_child();
                match inner {
                    Some(i) => {
                        let v = self.expr(i);
                        self.b.intrinsic(self.block, "cs.nonnull", vec![v], at)
                    }
                    None => self.opaque("postfix", Vec::new(), at),
                }
            }
            _ => self.access(e),
        };
        self.chains.pop();
        self.b.write_var(result, self.block, v);
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
        self.b.read_var(result, self.block)
    }

    /// After the value before the `?` of a conditional access: leaves the chain with null
    /// where the value is null.
    fn chain_test(&mut self, node: SyntaxNode<'a>, value: ValueId, at: Span) {
        if !optional(node) {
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
        // The `null` of a short-circuit is the null side of a test, not one written in the
        // code: an empty span says so to null flow.
        let n = self.null(Span::new(at.start, at.start));
        self.b.write_var(result, self.block, n);
        self.goto(exit, at);
        self.block = go;
    }
}

/// Whether a node is a link of a chain that tests for null: a conditional access, or an
/// element access with `?`.
fn optional(node: SyntaxNode<'_>) -> bool {
    node.kind() == CONDITIONAL_ACCESS
        || (node.kind() == ELEMENT_ACCESS && node.child_token(QUESTION).is_some())
}

fn is_link(k: tx0_syntax::SyntaxKind) -> bool {
    k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS || k == ELEMENT_ACCESS || k == INVOCATION_EXPR
}

/// Whether a node is the outermost link of a chain with a conditional access in it.
fn chain_top(e: SyntaxNode<'_>) -> bool {
    let postfix_bang =
        |n: SyntaxNode<'_>| n.kind() == POSTFIX_EXPR && n.child_tokens().any(|t| t.kind() == BANG);
    if !is_link(e.kind()) && !postfix_bang(e) {
        return false;
    }
    let continues = e.parent().is_some_and(|p| {
        (is_link(p.kind()) || postfix_bang(p)) && p.first_child().is_some_and(|c| c.id() == e.id())
    });
    if continues {
        return false;
    }
    let mut node = Some(e);
    while let Some(n) = node.filter(|n| is_link(n.kind()) || postfix_bang(*n)) {
        if optional(n) {
            return true;
        }
        node = n.first_child();
    }
    false
}

/// `x.ConfigureAwait(...)` as `x`.
fn strip_configure_await(e: SyntaxNode<'_>) -> SyntaxNode<'_> {
    if e.kind() == INVOCATION_EXPR
        && let Some(callee) = e.first_child()
        && callee.kind() == MEMBER_ACCESS
        && callee
            .child_tokens()
            .filter(|t| t.kind() == IDENT)
            .last()
            .is_some_and(|t| t.text() == b"ConfigureAwait")
        && let Some(inner) = callee.first_child()
    {
        return unparen(inner);
    }
    e
}

fn is_null_literal(node: Option<SyntaxNode<'_>>) -> bool {
    node.is_some_and(|n| n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == NULL_KW))
}

/// Whether a node is an expression rather than a type, a name or a list.
fn is_expr(node: SyntaxNode<'_>) -> bool {
    let k = node.kind();
    !matches!(k, k if k == NAME || k == NAMED_TYPE || k == PREDEFINED_TYPE || k == NULLABLE_TYPE
        || k == ARRAY_TYPE || k == RANK_SPEC || k == TYPE_ARGS || k == MODIFIERS || k == PARAM_LIST
        || k == TUPLE_TYPE || k == POINTER_TYPE)
}

fn binary_op(op: &str) -> Option<OpKind> {
    Some(match op {
        "+" => OpKind::Add,
        "-" => OpKind::Sub,
        "*" => OpKind::Mul,
        "/" => OpKind::Div,
        "%" => OpKind::Rem,
        "&" => OpKind::And,
        "|" => OpKind::Or,
        "^" => OpKind::Xor,
        "<<" => OpKind::Shl,
        ">>" | ">>>" => OpKind::Shr,
        _ => return None,
    })
}
