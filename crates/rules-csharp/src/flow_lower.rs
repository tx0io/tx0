//! Lowering C# code to the shared IR for taint, which follows values across calls.
//!
//! Methods, constructors and the top-level statements of a file become a [`Body`] each,
//! including those of nested types. Records name them by keys that are the same in every
//! file: `Class#Method/2` for a method of two parameters, `Class#<init>/1` for a
//! constructor, `main|path/Program.cs` for the top level, with the simple name of the
//! class and without type arguments, since this pack does not resolve namespaces. A method
//! that may override or implement one of a base type or interface the class names is also
//! known by the key of that type, see [`LoweredBody::aliases`].
//!
//! Locals and parameters are SSA values. Fields and properties that the class declares are
//! [`Place::Field`] of the receiver; names the file cannot resolve are [`Place::Global`],
//! such as the `Request` and `HttpContext` properties of a controller. Elements of arrays,
//! lists and dictionaries are [`Place::Index`]. A call with a receiver is a virtual call
//! by name, `new T(...)` allocates and then calls `T.<init>` with the object first, and a
//! call whose receiver names a type, as `File.ReadAllText(path)`, is static. A call without
//! a receiver is a static call of its name, which [`crate::flows`] turns into a call of
//! the class and its bases. Assigning a property of another object, as
//! `command.CommandText = sql` or `Arguments = args` in an object initializer, also calls
//! its setter, `set_CommandText`, as the compiled code does, so models can name setters.
//!
//! Control flow follows `if`, the loops, `switch`, `break`, `continue`, `return`, `throw`,
//! `try` with `catch` and `finally`, `using` and `lock`. Lambdas and anonymous methods run
//! where they are written, once or not at all, with parameters that carry nothing. `await`
//! passes its value on; `out` arguments are given values that carry nothing. Casts to
//! numbers give values that carry nothing. Whatever is not understood is lowered to an
//! opaque operation.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use std::collections::HashMap;

use tx0_csharp::kind::*;
use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_syntax::{Element, NodeId, SyntaxKind, SyntaxNode, SyntaxTree};

use crate::syntax::{attributes, operation, string_value};
use crate::types::type_child;

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// Names that a controller or page reads from its base class and that carry the request
/// or belong to it: they are values, never types.
const VALUE_GLOBALS: [&str; 12] = [
    "Request",
    "HttpContext",
    "Response",
    "User",
    "ViewBag",
    "ViewData",
    "TempData",
    "Url",
    "Session",
    "ModelState",
    "RouteData",
    "Context",
];

/// Base classes of frameworks, whose methods no call of the project reaches through a
/// method of a subclass: they give no aliases.
const FRAMEWORK_BASES: [&str; 9] = [
    "Controller",
    "ControllerBase",
    "PageModel",
    "Hub",
    "DbContext",
    "Exception",
    "Attribute",
    "ComponentBase",
    "Object",
];

/// A type declaration of the file.
#[derive(Debug, Default)]
pub(crate) struct ClassInfo {
    /// Simple name, without type parameters.
    pub(crate) name: String,
    /// Simple names of the base types and interfaces it names.
    pub(crate) bases: Vec<String>,
    /// Declared fields and properties with the simple name of their type, if it shows.
    pub(crate) fields: HashMap<String, Option<String>>,
    /// Whether it handles requests: a controller, a Razor page or an API controller.
    pub(crate) web: bool,
    /// Whether it is middleware of ASP.NET Core: it implements `IMiddleware` or takes the
    /// next `RequestDelegate` in a constructor.
    pub(crate) middleware: bool,
}

/// A lowered body.
#[derive(Debug)]
pub(crate) struct LoweredBody {
    pub(crate) node: NodeId,
    pub(crate) body: Body,
    pub(crate) key: String,
    /// Further keys of the body: `Base#Method/2` for each base type and interface of its
    /// class, for calls through them.
    pub(crate) aliases: Vec<String>,
    /// The index of its class among [`Lowered::classes`].
    pub(crate) class: Option<usize>,
    /// Declared types of locals by name.
    pub(crate) locals: HashMap<String, String>,
}

/// The bodies and types of a file.
#[derive(Debug, Default)]
pub(crate) struct Lowered {
    pub(crate) bodies: Vec<LoweredBody>,
    pub(crate) classes: Vec<ClassInfo>,
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// The kinds of type nodes.
fn is_type(kind: SyntaxKind) -> bool {
    [PREDEFINED_TYPE, NAMED_TYPE, NULLABLE_TYPE, ARRAY_TYPE, POINTER_TYPE, TUPLE_TYPE, REF_TYPE]
        .contains(&kind)
}

/// The BCL name of a predefined type: `String` for `string`.
pub(crate) fn bcl_name(name: &str) -> &str {
    match name {
        "string" => "String",
        "object" => "Object",
        "int" => "Int32",
        "uint" => "UInt32",
        "long" => "Int64",
        "ulong" => "UInt64",
        "short" => "Int16",
        "ushort" => "UInt16",
        "byte" => "Byte",
        "sbyte" => "SByte",
        "bool" => "Boolean",
        "char" => "Char",
        "double" => "Double",
        "float" => "Single",
        "decimal" => "Decimal",
        other => other,
    }
}

/// The simple name of a type node: the last identifier of a named type without type
/// arguments, the BCL name of a predefined type, the type of a nullable type; nothing for
/// arrays, tuples and pointers.
pub(crate) fn simple_type(ty: SyntaxNode<'_>) -> Option<String> {
    let k = ty.kind();
    if k == NULLABLE_TYPE {
        return ty.first_child().and_then(simple_type);
    }
    if k == PREDEFINED_TYPE {
        return ty.first_token().map(|t| bcl_name(&lossy(t.text())).to_owned());
    }
    if k == NAMED_TYPE {
        return ty.child_tokens().filter(|t| t.kind() == IDENT).last().map(|t| lossy(t.text()));
    }
    None
}

/// The simple name of a type written as text: `List<string>` gives `List`.
pub(crate) fn simple_written(written: &str) -> Option<String> {
    let base = written.split('<').next().unwrap_or(written).trim().trim_end_matches('?');
    if base.ends_with(']') || base.is_empty() {
        return None;
    }
    let last = base.rsplit(['.', ':']).next().unwrap_or(base);
    (!last.is_empty()).then(|| bcl_name(last).to_owned())
}

/// Base classes whose subclasses handle requests.
fn is_web_base(name: &str) -> bool {
    matches!(name, "Controller" | "ControllerBase" | "PageModel" | "ApiController" | "AbpController")
        || name.ends_with("Controller")
        || name.ends_with("PageModel")
}

fn class_info(decl: SyntaxNode<'_>) -> ClassInfo {
    let name = decl.child(NAME).map(|n| lossy(n.text())).unwrap_or_default();
    let bases: Vec<String> = decl
        .child(BASE_LIST)
        .into_iter()
        .flat_map(tx0_syntax::SyntaxNode::children)
        .filter(|b| b.kind() == BASE_TYPE)
        .filter_map(|b| b.first_child().and_then(simple_type))
        .collect();
    let mut fields = HashMap::new();
    for member in decl.child(TYPE_BODY).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
        let k = member.kind();
        if k == FIELD_DECL || k == EVENT_FIELD_DECL {
            let ty = type_child(member).and_then(simple_type);
            for d in member.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                if let Some(n) = d.child(NAME) {
                    fields.insert(lossy(n.text()), ty.clone());
                }
            }
        } else if k == PROPERTY_DECL
            && let Some(n) = member.child(NAME)
        {
            fields.insert(lossy(n.text()), type_child(member).and_then(simple_type));
        }
    }
    // Parameters of a primary constructor are fields too.
    for p in decl
        .child(PARAM_LIST)
        .into_iter()
        .flat_map(tx0_syntax::SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
    {
        if let Some(n) = p.child(NAME) {
            fields.insert(lossy(n.text()), type_child(p).and_then(simple_type));
        }
    }
    let attrs = attributes(decl);
    let web = name.ends_with("Controller")
        || bases.iter().any(|b| is_web_base(b))
        || attrs.iter().any(|a| a == "ApiController" || a == "Controller");
    let next = |p: SyntaxNode<'_>| type_child(p).and_then(simple_type).as_deref() == Some("RequestDelegate");
    let middleware = bases.iter().any(|b| b == "IMiddleware")
        || params(decl).any(next)
        || decl
            .child(TYPE_BODY)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|m| m.kind() == CONSTRUCTOR_DECL)
            .any(|c| params(c).any(next));
    ClassInfo { name, bases, fields, web, middleware }
}

fn is_static(decl: SyntaxNode<'_>) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == STATIC_KW))
}

fn is_private(decl: SyntaxNode<'_>) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == PRIVATE_KW))
}

fn params(decl: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    decl.child(PARAM_LIST)
        .into_iter()
        .flat_map(tx0_syntax::SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
}

/// The global that a parameter of a minimal API handler is read from, which the models
/// name as input.
const MINIMAL_API_INPUT: &str = "MinimalApi.BoundParameter";

/// Whether a lambda is the handler of a minimal API route, `app.MapGet("/users", (string
/// name) => ...)`, whose parameters ASP.NET Core binds from the request like those of an
/// action of a controller.
fn minimal_api_handler(node: SyntaxNode<'_>) -> bool {
    const MAPS: [&str; 7] =
        ["MapGet", "MapPost", "MapPut", "MapDelete", "MapPatch", "MapMethods", "MapFallback"];
    if node.kind() != LAMBDA_EXPR {
        return false;
    }
    let mut up = node.parent();
    // The lambda is an argument, possibly named or in parentheses.
    while let Some(p) = up.filter(|p| p.kind() != INVOCATION_EXPR) {
        if ![ARG, ARG_LIST, PAREN_EXPR].contains(&p.kind()) {
            return false;
        }
        up = p.parent();
    }
    up.and_then(crate::syntax::Call::of)
        .is_some_and(|c| c.receiver.is_some() && MAPS.iter().any(|m| c.named(m)))
}

/// Whether a parameter of a minimal API handler is bound from the request: it has a type
/// that can carry text and names no service, as an interface or `[FromServices]` does.
fn binds_from_request(param: SyntaxNode<'_>) -> bool {
    let Some(ty) = type_child(param).and_then(simple_type) else { return false };
    let attrs = attributes(param);
    let service = attrs.iter().any(|a| a == "FromServices" || a == "FromKeyedServices");
    let interface =
        crate::flows::is_interface_name(&ty) && !crate::flows::BOUND_INTERFACES.contains(&ty.as_str());
    // The request objects themselves are read through their models where a method is an
    // action; here they would make every use of the context look like input.
    let framework = matches!(
        ty.as_str(),
        "CancellationToken" | "HttpContext" | "HttpRequest" | "HttpResponse" | "ClaimsPrincipal"
    );
    !service && !interface && !is_closed(&ty) && !framework
}

/// Lowers the bodies of a file.
pub(crate) fn lower_file(tree: &SyntaxTree, path: &str) -> Lowered {
    let mut out = Lowered::default();
    let root = tree.root();
    let globals: Vec<SyntaxNode<'_>> = root.children().filter(|c| c.kind() == GLOBAL_STMT).collect();
    if !globals.is_empty() {
        let body = Fn::lower(None, root, Some(&globals), &mut HashMap::new());
        let mut locals = HashMap::new();
        collect_locals(root, &mut locals);
        out.bodies.push(LoweredBody {
            node: root.id(),
            body,
            key: format!("main|{path}"),
            aliases: Vec::new(),
            class: None,
            locals,
        });
    }
    holders(root, &mut out);
    out.bodies.sort_by_key(|b| b.node);
    out
}

/// Lowers the types among the children of a compilation unit, namespace or type body.
fn holders(holder: SyntaxNode<'_>, out: &mut Lowered) {
    for member in holder.children() {
        let k = member.kind();
        if k == NAMESPACE_DECL {
            if let Some(body) = member.child(NAMESPACE_BODY) {
                holders(body, out);
            }
        } else if k == FILE_SCOPED_NAMESPACE_DECL || k == NAMESPACE_BODY {
            holders(member, out);
        } else if [CLASS_DECL, STRUCT_DECL, RECORD_DECL].contains(&k) {
            class(member, out);
        }
    }
}

fn class(decl: SyntaxNode<'_>, out: &mut Lowered) {
    let info = class_info(decl);
    let index = out.classes.len();
    out.classes.push(info);
    let Some(body) = decl.child(TYPE_BODY) else { return };
    for member in body.children() {
        let k = member.kind();
        if [CLASS_DECL, STRUCT_DECL, RECORD_DECL].contains(&k) {
            class(member, out);
            continue;
        }
        if k != METHOD_DECL && k != CONSTRUCTOR_DECL {
            continue;
        }
        if member.child(BLOCK).is_none() && member.child(ARROW_BODY).is_none() {
            continue;
        }
        let name = if k == CONSTRUCTOR_DECL {
            "<init>".to_owned()
        } else {
            let Some(n) = member.child(NAME) else { continue };
            lossy(n.text())
        };
        let arity = params(member).count();
        let info = &out.classes[index];
        let key = format!("{}#{name}/{arity}", info.name);
        let aliases = if k == METHOD_DECL && !is_static(member) && !is_private(member) {
            info.bases
                .iter()
                .filter(|b| !FRAMEWORK_BASES.contains(&b.as_str()))
                .map(|b| format!("{b}#{name}/{arity}"))
                .collect()
        } else {
            Vec::new()
        };
        let receiver = !is_static(member);
        let mut types = HashMap::new();
        let body = Fn::lower(Some((info, receiver)), member, None, &mut types);
        let mut locals = HashMap::new();
        collect_locals(member, &mut locals);
        out.bodies.push(LoweredBody { node: member.id(), body, key, aliases, class: Some(index), locals });
    }
}

/// The declared types of the locals of a body, where they are written out.
fn collect_locals(node: SyntaxNode<'_>, out: &mut HashMap<String, String>) {
    for d in node.descendants() {
        let k = d.kind();
        if k == LOCAL_DECL {
            let Some(ty) = type_child(d).and_then(simple_type).filter(|t| t != "var") else { continue };
            for v in d.children().filter(|v| v.kind() == VAR_DECLARATOR) {
                if let Some(n) = v.child(NAME) {
                    out.entry(lossy(n.text())).or_insert_with(|| ty.clone());
                }
            }
        } else if (k == DECLARATION_EXPR || k == FOREACH_STMT || k == CATCH_DECL)
            && let (Some(ty), Some(n)) =
                (type_child(d).and_then(simple_type).filter(|t| t != "var"), d.child(NAME))
        {
            out.entry(lossy(n.text())).or_insert(ty);
        }
    }
}

struct Inline {
    result: Var,
    exit: BlockId,
}

struct Fn<'s> {
    b: Builder,
    class: Option<&'s ClassInfo>,
    receiver: Option<ValueId>,
    vars: HashMap<String, Var>,
    block: BlockId,
    breaks: Vec<BlockId>,
    continues: Vec<BlockId>,
    inline: Vec<Inline>,
    depth: u32,
}

impl<'s> Fn<'s> {
    fn lower<'a>(
        class: Option<(&'s ClassInfo, bool)>,
        node: SyntaxNode<'a>,
        globals: Option<&[SyntaxNode<'a>]>,
        _types: &mut HashMap<String, String>,
    ) -> Body {
        let with_receiver = class.is_some_and(|(_, r)| r);
        let kind = if with_receiver { BodyKind::Method } else { BodyKind::Function };
        let key = || FuncKey { package: "".into(), path: "".into() };
        let mut f = Fn {
            b: Builder::new(key(), kind, span(node)),
            class: class.map(|(c, _)| c),
            receiver: None,
            vars: HashMap::new(),
            block: BlockId::ENTRY,
            breaks: Vec::new(),
            continues: Vec::new(),
            inline: Vec::new(),
            depth: 0,
        };
        if with_receiver {
            f.receiver = Some(f.b.add_param("this", ParamKind::Receiver, span(node)));
        }
        if let Some(globals) = globals {
            for g in globals {
                for s in g.children() {
                    f.stmt(s);
                }
            }
        } else {
            for p in params(node) {
                let Some(name) = p.child(NAME) else { continue };
                let name = lossy(name.text());
                let v = f.b.add_param(&name, ParamKind::Positional, span(p));
                let var = f.var(&name);
                f.b.write_var(var, BlockId::ENTRY, v);
            }
            if let Some(init) = node.child(CTOR_INITIALIZER) {
                let args = f.args(init);
                let base = init.child_tokens().any(|t| t.kind() == BASE_KW);
                let name = if base { "base.<init>" } else { "this.<init>" };
                let mut all: Vec<ValueId> = f.receiver.into_iter().collect();
                all.extend(args);
                f.call_named(name, all, span(init));
            }
            if let Some(block) = node.child(BLOCK) {
                f.stmts(block);
            } else if let Some(e) = node.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child) {
                let v = f.expr(e);
                if !f.b.is_terminated(f.block) {
                    f.b.terminate(f.block, Terminator::Return(vec![v]), span(e));
                }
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

    fn is_field(&self, name: &str) -> bool {
        self.class.is_some_and(|c| c.fields.contains_key(name))
    }

    /// Whether a simple name, not a local, names a type or namespace rather than a value.
    fn names_type(&self, node: SyntaxNode<'_>) -> bool {
        let k = node.kind();
        if k == PREDEFINED_TYPE {
            return true;
        }
        if k == MEMBER_ACCESS {
            return node.first_child().is_some_and(|c| self.names_type(c));
        }
        if k != NAME_REF {
            return false;
        }
        let Some(t) = node.child_tokens().filter(|t| t.kind() == IDENT).last() else { return false };
        let name = lossy(t.text());
        !self.vars.contains_key(&name)
            && !self.is_field(&name)
            && !VALUE_GLOBALS.contains(&name.as_str())
            && name.starts_with(|c: char| c.is_ascii_uppercase())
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
        self.b.intrinsic(self.block, "cs.choice", Vec::new(), at)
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

    fn stmts(&mut self, block: SyntaxNode<'_>) {
        for stmt in block.children() {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: SyntaxNode<'_>) {
        if self.depth >= MAX_DEPTH {
            self.b.set_flag(BodyFlags::OPAQUE);
            return;
        }
        self.depth += 1;
        self.stmt_inner(stmt);
        self.depth -= 1;
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of statement")]
    fn stmt_inner(&mut self, stmt: SyntaxNode<'_>) {
        let at = span(stmt);
        let k = stmt.kind();
        if k == EXPR_STMT {
            if let Some(e) = stmt.first_child() {
                self.expr(e);
            }
        } else if k == BLOCK || k == CHECKED_STMT || k == UNSAFE_STMT {
            for s in stmt.children() {
                if k == BLOCK {
                    self.stmt(s);
                } else {
                    self.stmts(s);
                }
            }
        } else if k == LOCAL_DECL {
            self.local_decl(stmt);
        } else if k == LABELED_STMT {
            for s in stmt.children().filter(|c| c.kind() != NAME) {
                self.stmt(s);
            }
        } else if k == RETURN_STMT {
            let v = match stmt.first_child() {
                Some(e) => self.expr(e),
                None => self.b.constant(self.block, Constant::Null, at),
            };
            self.ret(v, at);
        } else if k == THROW_STMT {
            let v = match stmt.first_child() {
                Some(e) => self.expr(e),
                None => self.b.constant(self.block, Constant::Null, at),
            };
            if !self.b.is_terminated(self.block) {
                self.b.terminate(self.block, Terminator::Throw(v), at);
            }
            self.dead(at);
        } else if k == BREAK_STMT || k == CONTINUE_STMT {
            let target = if k == BREAK_STMT { self.breaks.last() } else { self.continues.last() };
            if let Some(&target) = target {
                self.goto(target, at);
                self.dead(at);
            }
        } else if k == GOTO_STMT {
            self.b.set_flag(BodyFlags::OPAQUE);
            self.dead(at);
        } else if k == YIELD_STMT {
            if let Some(e) = stmt.first_child() {
                self.expr(e);
            }
        } else if k == IF_STMT {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            let Some(&cond) = parts.first() else { return };
            let c = self.expr(cond);
            let then = self.b.new_block(at);
            let else_ = self.b.new_block(at);
            let join = self.b.new_block(at);
            self.branch(c, then, else_, at);
            self.b.seal(then);
            self.b.seal(else_);
            self.block = then;
            if let Some(&body) = parts.get(1) {
                self.stmt(body);
            }
            self.goto(join, at);
            self.block = else_;
            if let Some(&body) = parts.get(2) {
                self.stmt(body);
            }
            self.goto(join, at);
            self.b.seal(join);
            self.block = join;
        } else if k == WHILE_STMT {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            self.looping(at, None, parts.first().copied(), None, parts.get(1).copied());
        } else if k == DO_STMT {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            self.looping(at, None, parts.get(1).copied(), None, parts.first().copied());
        } else if k == FOR_STMT {
            let mut cond = None;
            let mut update = None;
            let mut body = None;
            for c in stmt.children() {
                let ck = c.kind();
                if ck == LOCAL_DECL {
                    self.local_decl(c);
                } else if ck == FOR_INIT {
                    for e in c.children() {
                        self.expr(e);
                    }
                } else if ck == FOR_UPDATE {
                    update = Some(c);
                } else if cond.is_none() && body.is_none() && is_expr_after_semicolon(stmt, c) {
                    cond = Some(c);
                } else {
                    body = Some(c);
                }
            }
            self.looping(at, None, cond, update, body);
        } else if k == FOREACH_STMT {
            let parts: Vec<SyntaxNode<'_>> =
                stmt.children().filter(|c| !is_type(c.kind()) && c.kind() != NAME).collect();
            let target = stmt.child(NAME);
            let (target_expr, iter, body) = match parts.as_slice() {
                [iter, body] => (None, *iter, Some(*body)),
                [t, iter, body] => (Some(*t), *iter, Some(*body)),
                _ => return,
            };
            let it = self.expr(iter);
            self.looping(at, Some((target, target_expr, it)), None, None, body);
        } else if k == SWITCH_STMT {
            self.switch(stmt);
        } else if k == TRY_STMT {
            self.try_stmt(stmt);
        } else if k == LOCK_STMT || k == FIXED_STMT || k == USING_STMT {
            for c in stmt.children() {
                let ck = c.kind();
                if ck == LOCAL_DECL {
                    self.local_decl(c);
                } else if is_statement(ck) {
                    self.stmt(c);
                } else {
                    self.expr(c);
                }
            }
        }
    }

    fn ret(&mut self, v: ValueId, at: Span) {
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
    }

    fn local_decl(&mut self, decl: SyntaxNode<'_>) {
        for d in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
            let Some(name) = d.child(NAME) else { continue };
            let name = lossy(name.text());
            let value =
                match d.children().filter(|c| c.kind() != NAME && c.kind() != BRACKETED_ARG_LIST).last() {
                    Some(e) if e.kind() == INITIALIZER_EXPR => self.initializer_list(e),
                    Some(e) => self.expr(e),
                    None => self.b.constant(self.block, Constant::Null, span(d)),
                };
            let var = self.var(&name);
            self.b.write_var(var, self.block, value);
        }
    }

    fn looping(
        &mut self,
        at: Span,
        each: Option<(Option<SyntaxNode<'_>>, Option<SyntaxNode<'_>>, ValueId)>,
        cond: Option<SyntaxNode<'_>>,
        update: Option<SyntaxNode<'_>>,
        body: Option<SyntaxNode<'_>>,
    ) {
        let head = self.b.new_block(at);
        self.goto(head, at);
        self.block = head;
        let c = match cond {
            Some(cond) => self.expr(cond),
            None => self.choice(at),
        };
        let inner = self.b.new_block(at);
        let next = self.b.new_block(at);
        let exit = self.b.new_block(at);
        self.branch(c, inner, exit, at);
        self.b.seal(inner);
        self.block = inner;
        if let Some((name, target, it)) = each {
            let element = self.b.load(self.block, Place::Index { base: it, key: None }, at);
            if let Some(name) = name {
                let var = self.var(&lossy(name.text()));
                self.b.write_var(var, self.block, element);
            } else if let Some(target) = target {
                self.assign(target, element);
            }
        }
        self.breaks.push(exit);
        self.continues.push(next);
        if let Some(body) = body {
            self.stmt(body);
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

    fn switch(&mut self, stmt: SyntaxNode<'_>) {
        let at = span(stmt);
        let Some(subject) = stmt.first_child().filter(|c| c.kind() != SWITCH_SECTION) else { return };
        self.expr(subject);
        let sections: Vec<SyntaxNode<'_>> = stmt.children().filter(|c| c.kind() == SWITCH_SECTION).collect();
        let exit = self.b.new_block(at);
        self.breaks.push(exit);
        for section in sections {
            let this = self.b.new_block(span(section));
            let next = self.b.new_block(span(section));
            let c = self.choice(at);
            self.branch(c, this, next, at);
            self.b.seal(this);
            self.b.seal(next);
            self.block = this;
            for s in section.children().filter(|c| c.kind() != CASE_LABEL && c.kind() != DEFAULT_LABEL) {
                self.stmt(s);
            }
            self.goto(exit, at);
            self.block = next;
        }
        self.breaks.pop();
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
    }

    fn try_stmt(&mut self, stmt: SyntaxNode<'_>) {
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
            if let Some(name) = clause.child(CATCH_DECL).and_then(|d| d.child(NAME)) {
                let e = self.opaque("caught", Vec::new(), span(clause));
                let var = self.var(&lossy(name.text()));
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
        if let Some(block) = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK)) {
            self.stmts(block);
        }
    }

    // Assignment.

    fn member_name(node: SyntaxNode<'_>) -> Option<String> {
        node.child_tokens().filter(|t| t.kind() == IDENT).last().map(|t| lossy(t.text()))
    }

    fn assign(&mut self, target: SyntaxNode<'_>, value: ValueId) {
        let at = span(target);
        let k = target.kind();
        if k == NAME_REF {
            let Some(name) = Self::member_name(target) else { return };
            if self.vars.contains_key(&name) || !self.is_field(&name) && self.receiver.is_none() {
                let var = self.var(&name);
                self.b.write_var(var, self.block, value);
            } else if let (true, Some(receiver)) = (self.is_field(&name), self.receiver) {
                let field = self.b.intern(&name);
                self.b.store(self.block, Place::Field { base: receiver, field }, value, at);
            } else {
                let sym = self.b.intern(&name);
                self.b.store(self.block, Place::Global(sym), value, at);
            }
        } else if k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS {
            let Some(name) = Self::member_name(target) else { return };
            let Some(base_node) = target.first_child() else { return };
            let this = base_node.kind() == THIS_EXPR || base_node.kind() == BASE_EXPR;
            let base = if this {
                match self.receiver {
                    Some(r) => r,
                    None => return,
                }
            } else if self.names_type(base_node) {
                let sym = self.b.intern(&format!("{}.{name}", lossy(base_node.text())));
                self.b.store(self.block, Place::Global(sym), value, at);
                return;
            } else {
                self.expr(base_node)
            };
            let field = self.b.intern(&name);
            self.b.store(self.block, Place::Field { base, field }, value, at);
            if !this && name.starts_with(|c: char| c.is_ascii_uppercase()) {
                self.setter(base, &name, value, at);
            }
        } else if k == ELEMENT_ACCESS {
            let Some(base) = target.first_child() else { return };
            let base = self.expr(base);
            let key = target
                .child(BRACKETED_ARG_LIST)
                .and_then(|l| l.children().next())
                .and_then(tx0_syntax::SyntaxNode::first_child);
            let key = key.map(|k| self.expr(k));
            self.b.store(self.block, Place::Index { base, key }, value, at);
        } else if k == TUPLE_EXPR || k == DECLARATION_EXPR || k == PAREN_DESIGNATION {
            let parts: Vec<SyntaxNode<'_>> = if k == TUPLE_EXPR {
                target.children().filter_map(tx0_syntax::SyntaxNode::first_child).collect()
            } else if k == DECLARATION_EXPR {
                target.children().filter(|c| !is_type(c.kind())).collect()
            } else {
                target.children().collect()
            };
            if k == DECLARATION_EXPR && parts.len() == 1 && parts[0].kind() == NAME {
                let var = self.var(&lossy(parts[0].text()));
                self.b.write_var(var, self.block, value);
                return;
            }
            for part in parts {
                let element = self.b.load(self.block, Place::Index { base: value, key: None }, at);
                if part.kind() == NAME {
                    let var = self.var(&lossy(part.text()));
                    self.b.write_var(var, self.block, element);
                } else {
                    self.assign(part, element);
                }
            }
        } else if k == PAREN_EXPR
            && let Some(inner) = target.first_child()
        {
            self.assign(inner, value);
        }
    }

    /// The call of the setter of a property of another object.
    fn setter(&mut self, object: ValueId, name: &str, value: ValueId, at: Span) {
        let selector = self.b.intern(&format!("set_{name}"));
        let (block, _) =
            self.b.call(self.block, Callee::Virtual { receiver: object, selector }, vec![value], 1, None, at);
        self.block = block;
    }

    // Expressions.

    fn expr(&mut self, e: SyntaxNode<'_>) -> ValueId {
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

    /// The values of the arguments of a call; `out` arguments are assigned afterwards
    /// with [`Self::outs`].
    fn args(&mut self, call: SyntaxNode<'_>) -> Vec<ValueId> {
        let mut args = Vec::new();
        let list = call.child(ARG_LIST).or_else(|| call.child(BRACKETED_ARG_LIST));
        for arg in list.into_iter().flat_map(tx0_syntax::SyntaxNode::children).filter(|a| a.kind() == ARG) {
            let Some(inner) = arg.children().last() else { continue };
            let out = arg.child_tokens().any(|t| t.kind() == OUT_KW);
            if out || inner.kind() == DECLARATION_EXPR {
                args.push(self.b.constant(self.block, Constant::Null, span(arg)));
            } else {
                args.push(self.expr(inner));
            }
        }
        args
    }

    /// Gives the `out` arguments of a call values that carry nothing.
    fn outs(&mut self, call: SyntaxNode<'_>) {
        let list = call.child(ARG_LIST);
        for arg in list.into_iter().flat_map(tx0_syntax::SyntaxNode::children).filter(|a| a.kind() == ARG) {
            let Some(inner) = arg.children().last() else { continue };
            if arg.child_tokens().any(|t| t.kind() == OUT_KW || t.kind() == REF_KW)
                || inner.kind() == DECLARATION_EXPR
            {
                let v = self.opaque("out", Vec::new(), span(arg));
                self.assign(inner, v);
            }
        }
    }

    fn string(&mut self, e: SyntaxNode<'_>, at: Span) -> ValueId {
        let mut parts = Vec::new();
        for element in e.elements() {
            match element {
                Element::Token(t) if t.kind() == INTERP_TEXT => {
                    let c = self.b.constant(self.block, Constant::Str(t.text().to_vec().into()), at);
                    parts.push(c);
                }
                Element::Node(n) if n.kind() == INTERPOLATION => {
                    if parts.is_empty() {
                        parts.push(self.b.constant(self.block, Constant::Str(Box::default()), at));
                    }
                    if let Some(inner) = n.first_child() {
                        parts.push(self.expr(inner));
                    }
                }
                _ => {}
            }
        }
        match parts.len() {
            0 => self.b.constant(self.block, Constant::Str(Box::default()), at),
            1 => parts[0],
            _ => self.b.op(self.block, OpKind::Add, parts, at),
        }
    }

    fn name_ref(&mut self, e: SyntaxNode<'_>, at: Span) -> ValueId {
        let Some(name) = Self::member_name(e) else { return self.opaque("name", Vec::new(), at) };
        if let Some(&var) = self.vars.get(&name) {
            return self.b.read_var(var, self.block);
        }
        if self.is_field(&name)
            && let Some(receiver) = self.receiver
        {
            let field = self.b.intern(&name);
            return self.b.load(self.block, Place::Field { base: receiver, field }, at);
        }
        let sym = self.b.intern(&name);
        self.b.load(self.block, Place::Global(sym), at)
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expr_inner(&mut self, e: SyntaxNode<'_>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        if k == NAME_REF {
            return self.name_ref(e, at);
        }
        if k == LITERAL {
            let value = match e.first_token().map(|t| (t.kind(), t.text())) {
                Some((TRUE_KW, _)) => Constant::Bool(true),
                Some((FALSE_KW, _)) => Constant::Bool(false),
                Some((INT_LITERAL, text)) => {
                    let text = lossy(text).replace('_', "");
                    text.parse::<i64>().map_or_else(|_| Constant::Number(text.into()), Constant::Int)
                }
                Some((REAL_LITERAL | CHAR_LITERAL, text)) => Constant::Number(lossy(text).into()),
                Some((STRING_LITERAL, text)) => {
                    let s = string_value(e).unwrap_or_else(|| {
                        let t = lossy(text);
                        t.trim_start_matches(['@', '$']).trim_matches('"').to_owned()
                    });
                    Constant::Str(s.into_bytes().into())
                }
                _ => Constant::Null,
            };
            return self.b.constant(self.block, value, at);
        }
        if k == INTERPOLATED_STRING {
            return self.string(e, at);
        }
        if k == PAREN_EXPR || k == AWAIT_EXPR || k == CHECKED_EXPR || k == REF_EXPR {
            return match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.opaque("expression", Vec::new(), at),
            };
        }
        if k == THIS_EXPR || k == BASE_EXPR {
            return match self.receiver {
                Some(r) => r,
                None => self.opaque("this", Vec::new(), at),
            };
        }
        if k == CAST_EXPR || k == AS_EXPR {
            let ty = e.children().find(|c| is_type(c.kind()));
            let Some(inner) = e.children().find(|c| !is_type(c.kind())) else {
                return self.opaque("cast", Vec::new(), at);
            };
            let v = self.expr(inner);
            let name = ty.and_then(simple_type);
            return match name.as_deref() {
                Some(n) if is_closed(n) => self.opaque("number", Vec::new(), at),
                Some(n) => {
                    let sym = self.b.intern(n);
                    self.b.op(self.block, OpKind::TypeAssert(sym), vec![v], at)
                }
                None => v,
            };
        }
        if k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS {
            let Some(name) = Self::member_name(e) else { return self.opaque("member", Vec::new(), at) };
            let Some(base_node) = e.first_child() else { return self.opaque("member", Vec::new(), at) };
            if self.names_type(base_node) {
                // A static field or property, or a constant: `Path.DirectorySeparatorChar`.
                let owner = simple_written(&lossy(base_node.text())).unwrap_or_default();
                let sym = self.b.intern(&format!("{owner}.{name}"));
                return self.b.load(self.block, Place::Global(sym), at);
            }
            let base = self.expr(base_node);
            let field = self.b.intern(&name);
            return self.b.load(self.block, Place::Field { base, field }, at);
        }
        if k == ELEMENT_ACCESS {
            let Some(base) = e.first_child() else { return self.opaque("index", Vec::new(), at) };
            let base = self.expr(base);
            let key = e
                .child(BRACKETED_ARG_LIST)
                .and_then(|l| l.children().next())
                .and_then(tx0_syntax::SyntaxNode::first_child);
            let key = key.map(|k| self.expr(k));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        if k == INVOCATION_EXPR {
            return self.invocation(e);
        }
        if k == OBJECT_CREATION {
            return self.new_object(e);
        }
        if k == IMPLICIT_OBJECT_CREATION {
            let args = self.args(e);
            let object = self.b.alloc(self.block, None, at);
            for a in args {
                self.b.store(self.block, Place::Index { base: object, key: None }, a, at);
            }
            if let Some(init) = e.child(INITIALIZER_EXPR) {
                self.object_initializer(object, init);
            }
            return object;
        }
        if k == ANONYMOUS_OBJECT_CREATION {
            let object = self.b.alloc(self.block, None, at);
            for part in e.children() {
                let (name, value) = match operation(part) {
                    Some(op) if part.kind() == ASSIGN_EXPR => {
                        (Self::member_name(op.left), self.expr(op.right))
                    }
                    _ => (Self::member_name(part), self.expr(part)),
                };
                let field = self.b.intern(name.as_deref().unwrap_or("?"));
                self.b.store(self.block, Place::Field { base: object, field }, value, at);
            }
            return object;
        }
        if k == ARRAY_CREATION || k == IMPLICIT_ARRAY_CREATION || k == COLLECTION_EXPR || k == STACKALLOC_EXPR
        {
            let list = self.b.alloc(self.block, None, at);
            let elements: Vec<SyntaxNode<'_>> = if k == COLLECTION_EXPR {
                e.children().collect()
            } else {
                e.child(INITIALIZER_EXPR).into_iter().flat_map(tx0_syntax::SyntaxNode::children).collect()
            };
            for element in elements {
                let inner =
                    if element.kind() == SPREAD_ELEMENT { element.first_child() } else { Some(element) };
                if let Some(inner) = inner {
                    let v = self.expr(inner);
                    self.b.store(self.block, Place::Index { base: list, key: None }, v, at);
                }
            }
            return list;
        }
        if k == TUPLE_EXPR {
            let list = self.b.alloc(self.block, None, at);
            for arg in e.children().filter_map(tx0_syntax::SyntaxNode::first_child) {
                let v = self.expr(arg);
                self.b.store(self.block, Place::Index { base: list, key: None }, v, at);
            }
            return list;
        }
        if k == ASSIGN_EXPR {
            let Some(op) = operation(e) else { return self.opaque("assign", Vec::new(), at) };
            let value = if op.right.kind() == INITIALIZER_EXPR {
                self.initializer_list(op.right)
            } else {
                self.expr(op.right)
            };
            let value = match op.operator {
                "=" => value,
                "+=" => {
                    let old = self.expr(op.left);
                    self.b.op(self.block, OpKind::Add, vec![old, value], at)
                }
                "??=" => {
                    let old = self.expr(op.left);
                    self.b.op(self.block, OpKind::Or, vec![old, value], at)
                }
                _ => self.opaque("number", Vec::new(), at),
            };
            self.assign(op.left, value);
            return value;
        }
        if k == BINARY_EXPR {
            let Some(op) = operation(e) else { return self.opaque("binary", Vec::new(), at) };
            let l = self.expr(op.left);
            let r = self.expr(op.right);
            let kind = match op.operator {
                "+" => OpKind::Add,
                "==" => OpKind::Eq,
                "!=" => OpKind::Ne,
                "<" => OpKind::Lt,
                ">" => OpKind::Gt,
                "<=" => OpKind::Le,
                ">=" => OpKind::Ge,
                "&&" | "||" | "??" => OpKind::Or,
                _ => return self.opaque("number", Vec::new(), at),
            };
            return self.b.op(self.block, kind, vec![l, r], at);
        }
        if k == PREFIX_EXPR || k == POSTFIX_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
            let v = self.expr(inner);
            let token = e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
            return match token {
                Some(BANG) if k == PREFIX_EXPR => self.b.op(self.block, OpKind::Not, vec![v], at),
                Some(BANG) => v,
                _ => self.opaque("number", Vec::new(), at),
            };
        }
        if k == CONDITIONAL_EXPR {
            let values: Vec<ValueId> = e.children().map(|p| self.expr(p)).collect();
            return match values.as_slice() {
                [_, a, b] => self.b.op(self.block, OpKind::Or, vec![*a, *b], at),
                _ => self.opaque("conditional", values, at),
            };
        }
        if k == SWITCH_EXPR {
            let mut out = Vec::new();
            for (i, part) in e.children().enumerate() {
                if i == 0 {
                    self.expr(part);
                } else if part.kind() == SWITCH_ARM
                    && let Some(value) = part.children().last()
                {
                    out.push(self.expr(value));
                }
            }
            return if out.is_empty() {
                self.opaque("switch", Vec::new(), at)
            } else {
                self.b.op(self.block, OpKind::Or, out, at)
            };
        }
        if k == IS_EXPR || k == TYPEOF_EXPR || k == SIZEOF_EXPR || k == DEFAULT_EXPR {
            if k == IS_EXPR
                && let Some(inner) = e.first_child()
            {
                self.expr(inner);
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
        if k == LAMBDA_EXPR || k == ANONYMOUS_METHOD {
            return self.function_value(e);
        }
        if k == WITH_EXPR {
            let base = e.first_child().map(|b| self.expr(b));
            let list = self.b.alloc(self.block, None, at);
            if let Some(base) = base {
                self.b.store(self.block, Place::Index { base: list, key: None }, base, at);
            }
            if let Some(init) = e.child(INITIALIZER_EXPR) {
                self.object_initializer(list, init);
            }
            return list;
        }
        if k == QUERY_EXPR {
            let values: Vec<ValueId> =
                e.descendants().filter(|d| d.kind() == NAME_REF).map(|d| self.expr(d)).collect();
            return self.opaque("query", values, at);
        }
        self.opaque("expression", Vec::new(), at)
    }

    /// A `{ ... }` given to an array or collection: its elements in a new list.
    fn initializer_list(&mut self, init: SyntaxNode<'_>) -> ValueId {
        let at = span(init);
        let list = self.b.alloc(self.block, None, at);
        for element in init.children() {
            let v = if element.kind() == INITIALIZER_EXPR {
                self.initializer_list(element)
            } else {
                self.expr(element)
            };
            self.b.store(self.block, Place::Index { base: list, key: None }, v, at);
        }
        list
    }

    /// The initializer of a new object: properties set through their setters, elements
    /// added to a collection.
    fn object_initializer(&mut self, object: ValueId, init: SyntaxNode<'_>) {
        for part in init.children() {
            let at = span(part);
            if part.kind() == ASSIGN_EXPR
                && let Some(op) = operation(part)
            {
                let value = if op.right.kind() == INITIALIZER_EXPR {
                    self.initializer_list(op.right)
                } else {
                    self.expr(op.right)
                };
                if op.left.kind() == NAME_REF
                    && let Some(name) = Self::member_name(op.left)
                {
                    let field = self.b.intern(&name);
                    self.b.store(self.block, Place::Field { base: object, field }, value, at);
                    self.setter(object, &name, value, at);
                } else {
                    let key = op
                        .left
                        .child(BRACKETED_ARG_LIST)
                        .and_then(|l| l.children().next())
                        .and_then(tx0_syntax::SyntaxNode::first_child);
                    let key = key.map(|k| self.expr(k));
                    self.b.store(self.block, Place::Index { base: object, key }, value, at);
                }
            } else {
                let values: Vec<ValueId> = if part.kind() == INITIALIZER_EXPR {
                    part.children().map(|c| self.expr(c)).collect()
                } else {
                    vec![self.expr(part)]
                };
                let selector = self.b.intern("Add");
                let (block, _) = self.b.call(
                    self.block,
                    Callee::Virtual { receiver: object, selector },
                    values,
                    1,
                    None,
                    at,
                );
                self.block = block;
            }
        }
    }

    fn new_object(&mut self, e: SyntaxNode<'_>) -> ValueId {
        let at = span(e);
        let ty = e.children().find(|c| is_type(c.kind()));
        let name = ty.and_then(simple_type).unwrap_or_else(|| "Object".to_owned());
        let sym = self.b.intern(&name);
        let object = self.b.alloc(self.block, Some(sym), ty.map_or(at, span));
        let mut args = vec![object];
        args.extend(self.args(e));
        self.call_named(&format!("{name}.<init>"), args, at);
        self.outs(e);
        if let Some(init) = e.child(INITIALIZER_EXPR) {
            self.object_initializer(object, init);
        }
        object
    }

    fn invocation(&mut self, e: SyntaxNode<'_>) -> ValueId {
        let at = span(e);
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        let ck = callee.kind();
        if ck == NAME_REF {
            let Some(name) = Self::member_name(callee) else { return self.opaque("call", Vec::new(), at) };
            if name == "nameof" {
                return self.opaque("nameof", Vec::new(), at);
            }
            if let Some(&var) = self.vars.get(&name) {
                let target = self.b.read_var(var, self.block);
                let args = self.args(e);
                let (block, dsts) = self.b.call(self.block, Callee::Value(target), args, 1, None, at);
                self.block = block;
                self.outs(e);
                return dsts[0];
            }
            let mut args: Vec<ValueId> = Vec::new();
            args.extend(self.args(e));
            let v = self.call_named(&format!("this.{name}"), args, at);
            self.outs(e);
            return v;
        }
        if ck == MEMBER_ACCESS || ck == CONDITIONAL_ACCESS {
            let Some(name) = Self::member_name(callee) else { return self.opaque("call", Vec::new(), at) };
            let Some(base) = callee.first_child().filter(|c| c.kind() != TYPE_ARGS) else {
                return self.opaque("call", Vec::new(), at);
            };
            let bk = base.kind();
            if bk == THIS_EXPR {
                let args = self.args(e);
                let v = self.call_named(&format!("this.{name}"), args, at);
                self.outs(e);
                return v;
            }
            if bk == BASE_EXPR {
                let args = self.args(e);
                let v = self.call_named(&format!("base.{name}"), args, at);
                self.outs(e);
                return v;
            }
            if self.names_type(base) {
                let owner = lossy(base.text());
                let owner: String = owner.split_whitespace().collect();
                let args = self.args(e);
                let v = self.call_named(&format!("{owner}.{name}"), args, at);
                self.outs(e);
                return v;
            }
            let receiver = self.expr(base);
            let args = self.args(e);
            let selector = self.b.intern(&name);
            let (block, dsts) =
                self.b.call(self.block, Callee::Virtual { receiver, selector }, args, 1, None, at);
            self.block = block;
            self.outs(e);
            return dsts[0];
        }
        let target = self.expr(callee);
        let args = self.args(e);
        let (block, dsts) = self.b.call(self.block, Callee::Value(target), args, 1, None, at);
        self.block = block;
        dsts[0]
    }

    fn function_value(&mut self, func: SyntaxNode<'_>) -> ValueId {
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
        let mut names: Vec<String> = Vec::new();
        if let Some(p) = func.child(PARAM).and_then(|p| p.child(NAME)) {
            names.push(lossy(p.text()));
        }
        let handler = minimal_api_handler(func);
        let mut bound: Vec<String> = Vec::new();
        for p in params(func) {
            if let Some(n) = p.child(NAME) {
                names.push(lossy(n.text()));
                if handler && binds_from_request(p) {
                    bound.push(lossy(n.text()));
                }
            }
        }
        for name in names {
            let v = if bound.contains(&name) {
                let sym = self.b.intern(MINIMAL_API_INPUT);
                self.b.load(self.block, Place::Global(sym), at)
            } else {
                self.opaque("param", Vec::new(), at)
            };
            let var = self.var(&name);
            self.b.write_var(var, self.block, v);
        }
        self.inline.push(Inline { result, exit });
        let (breaks, continues) = (std::mem::take(&mut self.breaks), std::mem::take(&mut self.continues));
        if let Some(block) = func.child(BLOCK) {
            self.stmts(block);
        } else if let Some(body) =
            func.children().last().filter(|c| c.kind() != PARAM && c.kind() != PARAM_LIST)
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

/// Whether a child of a `for` statement is its condition: an expression after the first
/// `;`.
fn is_expr_after_semicolon(stmt: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    let mut semicolons = 0;
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
            Element::Node(n) if n == child => return semicolons == 1,
            _ => {}
        }
    }
    false
}

fn is_statement(kind: SyntaxKind) -> bool {
    [
        BLOCK,
        EXPR_STMT,
        LOCAL_DECL,
        IF_STMT,
        WHILE_STMT,
        DO_STMT,
        FOR_STMT,
        FOREACH_STMT,
        SWITCH_STMT,
        RETURN_STMT,
        THROW_STMT,
        TRY_STMT,
        USING_STMT,
        LOCK_STMT,
        FIXED_STMT,
        CHECKED_STMT,
        UNSAFE_STMT,
        BREAK_STMT,
        CONTINUE_STMT,
        YIELD_STMT,
        EMPTY_STMT,
        LABELED_STMT,
        GOTO_STMT,
        LOCAL_FUNCTION,
    ]
    .contains(&kind)
}

/// Types whose values cannot carry text of the attacker's choosing.
pub(crate) fn is_closed(name: &str) -> bool {
    matches!(
        name,
        "Int32"
            | "UInt32"
            | "Int64"
            | "UInt64"
            | "Int16"
            | "UInt16"
            | "Byte"
            | "SByte"
            | "Boolean"
            | "Char"
            | "Double"
            | "Single"
            | "Decimal"
            | "Guid"
            | "DateTime"
            | "DateTimeOffset"
            | "DateOnly"
            | "TimeOnly"
            | "TimeSpan"
            | "CancellationToken"
            | "IntPtr"
            | "BigInteger"
    )
}
