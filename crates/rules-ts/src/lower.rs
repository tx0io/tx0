//! Lowering JavaScript and TypeScript functions to the shared IR, for the analyses of values
//! across calls.
//!
//! These functions become a [`Body`] each: function declarations and class and object
//! members at any depth, functions that are not inside another function, such as one
//! passed to `app.get(...)` at the top level of a file, and functions that take a request
//! and a response, wherever they are. Each is keyed by its path in the file, `handler`,
//! `UserService.find`, `outer.inner`, or, without a name, by its place among the nameless
//! ones of the file, as `<fn3>`. A function assigned to `exports.name`,
//! `module.exports.name` or `module.exports` is named `name` or `default`.
//!
//! Any other function written inside a body, such as a callback passed to a query or to
//! `then`, runs where it is written, once or not at all: its parameters hold values no
//! analysis knows, it reads and writes the variables of the body around it, and its value
//! is what it returns. Code at the top level of a file is not lowered.
//!
//! Names a body does not bind are globals, [`Place::Global`], named by what they refer to:
//! an import by its module and name (`child_process.exec`, `./db.find`; the module itself
//! for a default or namespace import or a `require`), a global of the environment by its
//! name (`process`, `eval`), a variable of the file or of an enclosing function by its name.
//! A call of a function of the file is a static call of its path after a `:`, a call of an
//! imported name a static call of its import, and a call through a member a virtual call
//! of the member on the object. `new C(...)` calls `C` like a function.
//!
//! Members are [`Place::Field`], computed members [`Place::Index`]. Object and array
//! literals allocate and store their parts; destructuring loads them. Strings are
//! constants; a template is the sum of its parts. `&&`, `||`, `??` and conditional
//! expressions combine their operands without branching.
//!
//! Control flow follows `if`, the loops, `switch` with fall-through, `break`, `continue`,
//! `return`, `throw` and `try` as for Python. What nests deeper than a limit is lowered as
//! an opaque value.

// Lowering names most node kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use tx0_ir::{
    BlockId, Body, BodyFlags, BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place,
    Span, Terminator, ValueId, Var,
};
use tx0_syntax::{FastMap, FastSet, NodeId, SyntaxNode, SyntaxToken, SyntaxTree};
use tx0_ts::kind::*;

use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{member_name_token, string_value, unparen};

/// How deeply statements and expressions may nest before the rest is lowered as opaque.
const MAX_DEPTH: u32 = 120;

/// A lowered function.
#[derive(Debug)]
pub(crate) struct LoweredBody {
    pub(crate) node: NodeId,
    pub(crate) body: Body,
    /// `Class.method`, `handler`, `<fn2>`.
    pub(crate) path: String,
    /// The class the function is a method of, if it takes a receiver.
    pub(crate) class: Option<String>,
    /// The function is `async`: a call gives a promise.
    pub(crate) is_async: bool,
}

/// Whether a node is a function of any form.
pub(crate) fn is_function(kind: tx0_syntax::SyntaxKind) -> bool {
    matches!(kind, k if k == FUNCTION_DECL
        || k == FUNCTION_EXPR
        || k == ARROW_FUNCTION
        || k == METHOD
        || k == CONSTRUCTOR
        || k == GET_ACCESSOR
        || k == SET_ACCESSOR)
}

/// The parameters of a function: `PARAM` nodes, or the `NAME` of an arrow function
/// without parentheses.
pub(crate) fn params(func: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    if let Some(list) = func.child(PARAM_LIST) {
        return list.children().filter(|p| p.kind() == PARAM).collect();
    }
    func.child(NAME).filter(|_| func.kind() == ARROW_FUNCTION).into_iter().collect()
}

/// The name a parameter binds, if it is a plain name.
pub(crate) fn param_name(p: SyntaxNode<'_>) -> Option<&[u8]> {
    if p.kind() == NAME {
        return Some(p.text());
    }
    p.child(NAME).map(tx0_syntax::SyntaxNode::text)
}

/// The roles of the parameters of a function that a web framework calls with a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handler {
    /// `(req, res)`, `(request, response)`, `(request, reply)` at these positions.
    Express { req: usize, res: usize },
    /// `(ctx)` or `(ctx, next)` in a file that uses Koa.
    Koa,
}

/// How a framework calls a function, judged by the names of its parameters: a request
/// followed by a response, or Koa's context in a file that imports Koa.
pub(crate) fn handler(func: SyntaxNode<'_>, koa: bool) -> Option<Handler> {
    let names: Vec<Option<&[u8]>> = params(func).into_iter().map(param_name).collect();
    for i in 0..names.len().saturating_sub(1) {
        if matches!(names[i], Some(b"req" | b"request"))
            && matches!(names[i + 1], Some(b"res" | b"response" | b"reply"))
        {
            return Some(Handler::Express { req: i, res: i + 1 });
        }
    }
    (koa && matches!(names.first(), Some(Some(b"ctx")))).then_some(Handler::Koa)
}

/// The module a specifier names, as records and models name it: `node:fs` is `fs`.
pub(crate) fn module_name(spec: &str) -> &str {
    spec.strip_prefix("node:").unwrap_or(spec)
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The string of a `STRING` token or a template without substitutions.
fn literal_string(node: SyntaxNode<'_>) -> Option<String> {
    let node = unparen(node);
    let token = match node.kind() {
        k if k == LITERAL => node.first_token().filter(|t| t.kind() == STRING)?,
        k if k == TEMPLATE_EXPR => node.first_token().filter(|t| t.kind() == NO_SUBST_TEMPLATE)?,
        _ => return None,
    };
    string_value(token.text())
}

/// The module of `require("m")`.
fn required(e: SyntaxNode<'_>) -> Option<String> {
    let e = unparen(e);
    if e.kind() != CALL_EXPR {
        return None;
    }
    let callee = e.first_child().filter(|c| c.kind() == NAME_REF && c.text() == b"require")?;
    let _ = callee;
    let arg = e.child(ARG_LIST)?.first_child()?;
    literal_string(arg).map(|s| module_name(&s).to_owned())
}

/// The module and name a binding of an import or `require` stands for: `m` for a default
/// or namespace import, `m.a` for `import { a } from "m"` or `const { a } = require("m")`.
pub(crate) fn import_qual(kind: BindingKind, node: SyntaxNode<'_>, name: SyntaxToken<'_>) -> Option<String> {
    match kind {
        BindingKind::Import => {
            let decl =
                node.ancestors().find(|a| a.kind() == IMPORT_DECL || a.kind() == IMPORT_EQUALS_DECL)?;
            let spec = if decl.kind() == IMPORT_EQUALS_DECL {
                let r = decl.child(EXTERNAL_MODULE_REF)?;
                r.tokens().find(|t| t.kind() == STRING).and_then(|t| string_value(t.text()))?
            } else {
                decl.child_tokens().find(|t| t.kind() == STRING).and_then(|t| string_value(t.text()))?
            };
            let spec = module_name(&spec).to_owned();
            if node.kind() == IMPORT_SPECIFIER {
                let imported =
                    node.tokens().find(|t| crate::syntax::is_name_token(*t) || t.kind() == STRING)?;
                let imported = if imported.kind() == STRING {
                    string_value(imported.text())?
                } else {
                    lossy(imported.text())
                };
                if imported == "default" {
                    return Some(spec);
                }
                return Some(format!("{spec}.{imported}"));
            }
            Some(spec)
        }
        BindingKind::Const | BindingKind::Let | BindingKind::Var => {
            if node.kind() != DECLARATOR {
                return None;
            }
            let init = declarator_init(node)?;
            let binding = node.first_child()?;
            let (module, path) = required_path(init)?;
            if binding.kind() == NAME {
                return Some(if path.is_empty() { module } else { format!("{module}.{path}") });
            }
            if binding.kind() == OBJECT_PATTERN && path.is_empty() {
                let element = name.parent().ancestors().find(|a| a.kind() == BINDING_ELEMENT)?;
                if element.parent() != Some(binding) {
                    return None;
                }
                let key = element_key(element).unwrap_or_else(|| lossy(name.text()));
                return Some(format!("{module}.{key}"));
            }
            None
        }
        _ => None,
    }
}

/// `require("m")` or `require("m").a.b`: the module and the path of members.
fn required_path(e: SyntaxNode<'_>) -> Option<(String, String)> {
    let e = unparen(e);
    if let Some(m) = required(e) {
        return Some((m, String::new()));
    }
    if e.kind() == MEMBER_EXPR {
        let (base, name) = crate::syntax::member(e)?;
        let (m, path) = required_path(base)?;
        return Some((m, if path.is_empty() { name.to_owned() } else { format!("{path}.{name}") }));
    }
    None
}

/// The value a declarator is initialized with.
fn declarator_init(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    after_eq(decl)
}

/// The node after the `=` of a node.
fn after_eq(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut seen = false;
    for element in node.elements() {
        match element {
            tx0_syntax::Element::Token(t) if t.kind() == EQ => seen = true,
            tx0_syntax::Element::Node(n) if seen => return Some(n),
            _ => {}
        }
    }
    None
}

/// The binding of a `PARAM`, `DECLARATOR` or `BINDING_ELEMENT`.
fn binding_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if node.kind() == NAME {
        return Some(node);
    }
    node.children().find(|c| c.kind() == NAME || c.kind() == OBJECT_PATTERN || c.kind() == ARRAY_PATTERN)
}

/// The property a `BINDING_ELEMENT` of an object pattern reads: the name before `:`, or
/// the bound name itself.
fn element_key(element: SyntaxNode<'_>) -> Option<String> {
    let mut last = None;
    for element in element.elements() {
        match element {
            tx0_syntax::Element::Token(t) if t.kind() == COLON => {
                let t: SyntaxToken<'_> = last?;
                return if t.kind() == STRING { string_value(t.text()) } else { Some(lossy(t.text())) };
            }
            tx0_syntax::Element::Token(t) => last = Some(t),
            tx0_syntax::Element::Node(n) if n.kind() == NAME => return Some(lossy(n.text())),
            tx0_syntax::Element::Node(_) => return None,
        }
    }
    None
}

/// The functions of a file that become bodies, with their paths.
pub(crate) struct Names {
    paths: FastMap<NodeId, String>,
    /// Functions of the file whose return type is a type guard or assertion on a
    /// parameter, by name: `isUser(x): x is User`, `assert(x): asserts x`.
    guards: FastMap<Vec<u8>, Guard>,
}

/// What a function's return type says of one of its parameters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Guard {
    /// The position of the parameter.
    pub(crate) param: usize,
    /// `asserts x`: after the call the parameter is not null. Otherwise `x is T`: where the
    /// call returns true, it is not.
    pub(crate) asserts: bool,
}

/// The guard a function's return type declares, if it is about a parameter and the type
/// it asserts excludes `null` and `undefined`.
fn guard_of(func: SyntaxNode<'_>) -> Option<(Vec<u8>, Guard)> {
    let predicate = func.child(TYPE_ANNOTATION)?.child(TYPE_PREDICATE)?;
    let asserts = predicate.child_token(ASSERTS_KW).is_some();
    let subject = predicate.child_token(IDENT)?;
    if let Some(ty) = predicate.first_child() {
        let text = ty.text();
        let mentions = |w: &[u8]| text.windows(w.len()).any(|x| x == w);
        if mentions(b"null") || mentions(b"undefined") || mentions(b"any") || mentions(b"unknown") {
            return None;
        }
    } else if !asserts {
        return None;
    }
    let param = params(func).iter().position(|p| param_name(*p) == Some(subject.text()))?;
    let declared = func
        .child(NAME)
        .or_else(|| func.parent().filter(|p| p.kind() == DECLARATOR).and_then(|p| p.child(NAME)));
    let name = if let Some(n) = declared {
        n.text().to_vec()
    } else {
        // A method: the name before its parameters.
        let mut last = None;
        for element in func.elements() {
            match element {
                tx0_syntax::Element::Token(t) if t.kind() == IDENT => last = Some(t.text().to_vec()),
                tx0_syntax::Element::Node(n) if n.kind() == PARAM_LIST => break,
                _ => {}
            }
        }
        last?
    };
    Some((name, Guard { param, asserts }))
}

impl Names {
    fn new(tree: &SyntaxTree, koa: bool) -> Self {
        let mut paths = FastMap::default();
        let mut guards: FastMap<Vec<u8>, Option<Guard>> = FastMap::default();
        let mut anonymous = 0usize;
        for node in tree.root().descendants() {
            if !is_function(node.kind()) {
                continue;
            }
            if let Some((name, guard)) = guard_of(node) {
                // Two different guards of one name: neither is used.
                let entry = guards.entry(name).or_insert(Some(guard));
                if *entry != Some(guard) {
                    *entry = None;
                }
            }
            let outer = node.ancestors().find(|a| is_function(a.kind()));
            let separate = outer.is_none()
                || matches!(node.kind(), k if k == FUNCTION_DECL || k == METHOD || k == CONSTRUCTOR
                    || k == GET_ACCESSOR || k == SET_ACCESSOR)
                || handler(node, koa).is_some();
            if !separate {
                continue;
            }
            let path = crate::symbol(node);
            let parent = node.parent().map(crate::symbol).unwrap_or_default();
            let path = if path != parent && !path.is_empty() {
                path
            } else if let Some(name) = assigned_name(node) {
                if parent.is_empty() { name } else { format!("{parent}.{name}") }
            } else {
                anonymous += 1;
                if parent.is_empty() {
                    format!("<fn{anonymous}>")
                } else {
                    format!("{parent}.<fn{anonymous}>")
                }
            };
            paths.insert(node.id(), path);
        }
        let guards = guards.into_iter().filter_map(|(k, g)| Some((k, g?))).collect();
        Self { paths, guards }
    }

    pub(crate) fn path(&self, node: NodeId) -> Option<&str> {
        self.paths.get(&node).map(String::as_str)
    }
}

/// The name a function takes from what it is assigned to: `exports.login = ...` and
/// `module.exports.login = ...` give `login`, `module.exports = ...` and
/// `export default ...` give `default`.
fn assigned_name(func: SyntaxNode<'_>) -> Option<String> {
    let mut at = func;
    while let Some(p) = at.parent() {
        if p.kind() == PAREN_EXPR {
            at = p;
            continue;
        }
        break;
    }
    let parent = at.parent()?;
    if parent.kind() == EXPORT_ASSIGNMENT {
        return Some("default".to_owned());
    }
    if parent.kind() != ASSIGN_EXPR || parent.first_child() == Some(at) {
        return None;
    }
    let target = unparen(parent.first_child()?);
    let text = target.text();
    if text == b"module.exports" {
        return Some("default".to_owned());
    }
    let (base, name) = crate::syntax::member(target)?;
    let base = base.text();
    (base == b"exports" || base == b"module.exports").then(|| name.to_owned())
}

/// What a lowering is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    /// Taint: only functions that make a call; `&&`, `||`, `??`, conditional expressions
    /// and optional chains combine their operands without branching.
    Taint,
    /// Nullness and other analyses of values: every function; `&&`, `||`, `??` and
    /// conditional expressions branch, an optional chain leaves with `undefined` where the
    /// value before a `?.` is null or undefined, `undefined` is the null constant, and `x!`
    /// is the intrinsic `ts.nonnull` of `x`, an assertion that `x` is set.
    Values,
}

/// Lowers the functions of a file that make a call. `koa` says whether the file uses Koa.
pub(crate) fn lower_file(tree: &SyntaxTree, scopes: &Scopes<'_>, koa: bool) -> Vec<LoweredBody> {
    lower_file_as(tree, scopes, koa, Mode::Taint)
}

/// Lowers the functions of a file for `mode`.
pub(crate) fn lower_file_as(
    tree: &SyntaxTree,
    scopes: &Scopes<'_>,
    koa: bool,
    mode: Mode,
) -> Vec<LoweredBody> {
    let names = Names::new(tree, koa);
    let separate: FastSet<NodeId> = names.paths.keys().copied().collect();
    let mut out = Vec::new();
    for node in tree.root().descendants() {
        let Some(path) = names.path(node.id()) else { continue };
        let Some(body) = node.children().last() else { continue };
        // A function without calls passes on at most what it is given; one that builds a
        // string from it is kept too, since the string may fix where an address goes.
        let flows = body.descendants().any(|d| {
            let k = d.kind();
            k == CALL_EXPR
                || k == NEW_EXPR
                || k == TEMPLATE_EXPR
                || (k == BINARY_EXPR && d.child_tokens().any(|t| t.text() == b"+"))
        });
        if !flows && mode == Mode::Taint {
            continue;
        }
        let class = method_class(node, &names);
        let lowered = Fn::lower(scopes, &names, &separate, node, path, class.is_some(), mode);
        let is_async = node.child_tokens().any(|t| t.kind() == ASYNC_KW);
        out.push(LoweredBody { node: node.id(), body: lowered, path: path.to_owned(), class, is_async });
    }
    out
}

/// The path of the class a function is a method of: a method, accessor or constructor of
/// a class that is not `static`.
fn method_class(func: SyntaxNode<'_>, names: &Names) -> Option<String> {
    if !matches!(func.kind(), k if k == METHOD || k == CONSTRUCTOR || k == GET_ACCESSOR || k == SET_ACCESSOR)
    {
        return None;
    }
    let body = func.parent().filter(|b| b.kind() == CLASS_BODY)?;
    if func.child_tokens().any(|t| t.kind() == STATIC_KW) {
        return None;
    }
    let class = body.parent()?;
    let path = names.path(func.id())?;
    let _ = class;
    path.rsplit_once('.').map(|(c, _)| c.to_owned())
}

fn span(node: SyntaxNode<'_>) -> Span {
    let range = node.text_range();
    Span::new(range.start, range.end)
}

/// What a name refers to, for the body being lowered.
#[derive(Clone, Debug)]
enum Role {
    Local(Var),
    /// A function or class of the file, by path.
    Def(String),
    /// An import, by module and name.
    Import(String),
    /// A variable of the file or of an enclosing function, or a global of the environment.
    Global(String),
}

/// A function written inside the body, lowered where it is written: where its `return`
/// goes and the variable that collects what it returns.
struct Inline {
    result: Var,
    exit: BlockId,
}

struct Fn<'s, 'a> {
    b: Builder,
    scopes: &'s Scopes<'a>,
    names: &'s Names,
    separate: &'s FastSet<NodeId>,
    func: SyntaxNode<'a>,
    vars: FastMap<(NodeId, &'a [u8]), Var>,
    roles: FastMap<(NodeId, &'a [u8]), Role>,
    this: Option<Var>,
    block: BlockId,
    breaks: Vec<BlockId>,
    continues: Vec<BlockId>,
    inline: Vec<Inline>,
    depth: u32,
    mode: Mode,
    /// The optional chains being lowered, innermost last: where a `?.` that finds null
    /// continues, and the variable for the chain's value.
    chains: Vec<(BlockId, Var)>,
}

impl<'s, 'a> Fn<'s, 'a> {
    fn lower(
        scopes: &'s Scopes<'a>,
        names: &'s Names,
        separate: &'s FastSet<NodeId>,
        func: SyntaxNode<'a>,
        path: &str,
        method: bool,
        mode: Mode,
    ) -> Body {
        let kind = if method { BodyKind::Method } else { BodyKind::Function };
        let key = || FuncKey { package: "".into(), path: path.into() };
        let mut f = Fn {
            b: Builder::new(key(), kind, span(func)),
            scopes,
            names,
            separate,
            func,
            vars: FastMap::default(),
            roles: FastMap::default(),
            this: None,
            block: BlockId::ENTRY,
            breaks: Vec::new(),
            continues: Vec::new(),
            inline: Vec::new(),
            depth: 0,
            mode,
            chains: Vec::new(),
        };
        if method {
            let v = f.b.add_param("this", ParamKind::Receiver, span(func));
            let var = f.b.new_var("this");
            f.b.write_var(var, BlockId::ENTRY, v);
            f.this = Some(var);
        }
        for p in params(func) {
            let at = span(p);
            let name = param_name(p).map_or_else(|| "_".to_owned(), lossy);
            let mut v = f.b.add_param(&name, ParamKind::Positional, at);
            // `p = d`: an `undefined` argument gives the default.
            if mode == Mode::Values
                && let Some(default) = after_eq(p)
            {
                let d = f.expr(default);
                v = f.b.op(f.block, OpKind::Or, vec![v, d], at);
            }
            if let Some(binding) = binding_of(p) {
                f.bind(binding, v);
            }
        }
        if let Some(body) = func.children().last() {
            if body.kind() == BLOCK {
                f.stmts(body);
            } else if func.kind() == ARROW_FUNCTION {
                let v = f.expr(body);
                if !f.b.is_terminated(f.block) {
                    f.b.terminate(f.block, Terminator::Return(vec![v]), span(body));
                }
            }
        }
        if !f.b.is_terminated(f.block) {
            let none = f.b.constant(f.block, Constant::Null, span(func));
            f.b.terminate(f.block, Terminator::Return(vec![none]), span(func));
        }
        if let Ok(body) = f.b.finish() {
            body
        } else {
            // Not expected; an empty body keeps the analyses going.
            let mut b = Builder::new(key(), kind, span(func));
            b.set_flag(BodyFlags::OPAQUE);
            let none = b.constant(BlockId::ENTRY, Constant::Null, span(func));
            b.terminate(BlockId::ENTRY, Terminator::Return(vec![none]), span(func));
            b.finish().unwrap_or_else(|_| unreachable!("a body with one returning block is valid"))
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

    /// Whether a scope belongs to this body: it is inside the function and not inside one
    /// that is lowered on its own.
    fn own(&self, node: SyntaxNode<'_>) -> bool {
        let (inner, outer) = (node.text_range(), self.func.text_range());
        if inner.start < outer.start || inner.end > outer.end {
            return false;
        }
        for n in std::iter::once(node).chain(node.ancestors()) {
            if n == self.func {
                return true;
            }
            if is_function(n.kind()) && self.separate.contains(&n.id()) {
                return false;
            }
        }
        false
    }

    fn role_of_token(&mut self, ident: SyntaxToken<'a>, target: Target<'a>) -> Role {
        match target {
            Target::Variable(var) => {
                let key = (var.scope.node.id(), var.name);
                if let Some(r) = self.roles.get(&key) {
                    return r.clone();
                }
                let bindings: Vec<_> = self.scopes.bindings(var).collect();
                let def = bindings.iter().find_map(|b| match b.kind {
                    BindingKind::Function | BindingKind::Class => self.names.path(b.node.id()),
                    BindingKind::Const | BindingKind::Let | BindingKind::Var => declarator_init(b.node)
                        .map(unparen)
                        .filter(|i| is_function(i.kind()))
                        .and_then(|i| self.names.path(i.id())),
                    _ => None,
                });
                let single = bindings.len() == 1;
                let role = if let (Some(path), true) = (def, single) {
                    Role::Def(path.to_owned())
                } else if let Some(q) =
                    bindings.first().filter(|_| single).and_then(|b| import_qual(b.kind, b.node, b.name))
                {
                    Role::Import(q)
                } else if self.own(var.scope.node) {
                    Role::Local(self.var(key.0, key.1))
                } else if var.scope.kind == crate::scope::ScopeKind::File {
                    Role::Global(lossy(var.name))
                } else {
                    let outer = var
                        .scope
                        .node
                        .ancestors()
                        .chain(std::iter::once(var.scope.node))
                        .find_map(|n| self.names.path(n.id()))
                        .unwrap_or("");
                    Role::Global(format!("{outer}:{}", lossy(var.name)))
                };
                self.roles.insert(key, role.clone());
                role
            }
            Target::Global(name) => Role::Global(name.to_owned()),
            Target::Unknown => Role::Global(lossy(ident.text())),
        }
    }

    fn role(&mut self, name: SyntaxNode<'a>) -> Role {
        let Some(ident) = name.first_token() else { return Role::Global(String::new()) };
        let target = self.scopes.resolve(name);
        self.role_of_token(ident, target)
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
        self.b.intrinsic(self.block, "js.choice", Vec::new(), at)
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
        let k = stmt.kind();
        if k == EXPR_STMT
            && self.mode == Mode::Values
            && let Some(e) = stmt.first_child()
            && e.kind() == CALL_EXPR
            && e.first_child().is_some_and(|f| ASSERTS.contains(&f.text()))
            && let Some(c) = e.child(ARG_LIST).and_then(SyntaxNode::first_child)
        {
            // `assert(x, "message")` throws where `x` is false.
            let ok = self.b.new_block(at);
            let fail = self.b.new_block(at);
            self.cond(c, ok, fail, at);
            self.b.seal(ok);
            self.b.seal(fail);
            self.block = fail;
            let error = self.global("AssertionError", at);
            self.b.terminate(fail, Terminator::Throw(error), at);
            self.block = ok;
        } else if k == EXPR_STMT {
            if let Some(e) = stmt.first_child() {
                let v = self.expr(e);
                // `process.exit(1)` does not come back.
                if self.mode == Mode::Values
                    && e.kind() == CALL_EXPR
                    && e.first_child().is_some_and(|f| f.text() == b"process.exit")
                {
                    if !self.b.is_terminated(self.block) {
                        self.b.terminate(self.block, Terminator::Throw(v), at);
                    }
                    self.dead(at);
                }
            }
        } else if k == VAR_DECL {
            self.var_decl(stmt);
        } else if k == BLOCK {
            self.stmts(stmt);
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
        } else if k == IF_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let Some(&cond) = parts.first() else { return };
            let (then, else_, join) = if self.mode == Mode::Values {
                let then = self.b.new_block(at);
                let else_ = self.b.new_block(at);
                let join = self.b.new_block(at);
                self.cond(cond, then, else_, at);
                (then, else_, join)
            } else {
                let c = self.expr(cond);
                let then = self.b.new_block(at);
                let else_ = self.b.new_block(at);
                let join = self.b.new_block(at);
                self.branch(c, then, else_, at);
                (then, else_, join)
            };
            self.b.seal(then);
            self.b.seal(else_);
            self.block = then;
            if let Some(&s) = parts.get(1) {
                self.stmt(s);
            }
            self.goto(join, at);
            self.block = else_;
            if let Some(&s) = parts.get(2) {
                self.stmt(s);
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
            self.looping(at, None, cond, None, body);
        } else if k == FOR_STMT {
            let (mut init, mut cond, mut update, mut body) = (None, None, None, None);
            let mut slot = 0;
            for element in stmt.elements() {
                match element {
                    tx0_syntax::Element::Token(t) if t.kind() == SEMICOLON && slot < 2 => slot += 1,
                    tx0_syntax::Element::Token(t) if t.kind() == R_PAREN => slot = 3,
                    tx0_syntax::Element::Node(n) => match slot {
                        0 => init = Some(n),
                        1 => cond = Some(n),
                        2 => update = Some(n),
                        _ => body = Some(n),
                    },
                    tx0_syntax::Element::Token(_) => {}
                }
            }
            if let Some(init) = init {
                if init.kind() == VAR_DECL {
                    self.var_decl(init);
                } else {
                    self.expr(init);
                }
            }
            self.looping(at, None, cond, update, body);
        } else if k == FOR_OF_STMT || k == FOR_IN_STMT {
            let parts: Vec<SyntaxNode<'a>> = stmt.children().collect();
            let (Some(&target), Some(&iter)) = (parts.first(), parts.get(1)) else { return };
            let it = self.expr(iter);
            self.looping(at, Some((target, it, k == FOR_IN_STMT)), None, None, parts.get(2).copied());
        } else if k == SWITCH_STMT {
            self.switch(stmt);
        } else if k == TRY_STMT {
            self.try_stmt(stmt);
        } else if k == LABELED_STMT {
            if let Some(inner) = stmt.children().last().filter(|c| c.kind() != NAME) {
                self.stmt(inner);
            }
        } else if k == WITH_STMT {
            for part in stmt.children() {
                self.stmt_or_expr(part);
            }
        }
    }

    fn stmt_or_expr(&mut self, n: SyntaxNode<'a>) {
        let k = n.kind();
        if k == BLOCK || k == EXPR_STMT || k == VAR_DECL || k == RETURN_STMT || k == IF_STMT {
            self.stmt(n);
        } else {
            self.expr(n);
        }
    }

    fn var_decl(&mut self, decl: SyntaxNode<'a>) {
        for d in decl.children().filter(|d| d.kind() == DECLARATOR) {
            let Some(binding) = binding_of(d) else { continue };
            let v = match declarator_init(d) {
                Some(init) => self.expr(init),
                None => self.b.constant(self.block, Constant::Null, span(d)),
            };
            self.bind(binding, v);
        }
    }

    /// A loop: an optional element bound from an iterated value on every round (`for ... of`
    /// and `for ... in`, which binds keys), a condition, an update and a body.
    fn looping(
        &mut self,
        at: Span,
        each: Option<(SyntaxNode<'a>, ValueId, bool)>,
        cond: Option<SyntaxNode<'a>>,
        update: Option<SyntaxNode<'a>>,
        body: Option<SyntaxNode<'a>>,
    ) {
        let head = self.b.new_block(at);
        self.goto(head, at);
        self.block = head;
        let (inner, next, exit) = match (cond, each) {
            (Some(cond), _) if self.mode == Mode::Values => {
                let inner = self.b.new_block(at);
                let next = self.b.new_block(at);
                let exit = self.b.new_block(at);
                self.cond(cond, inner, exit, at);
                (inner, next, exit)
            }
            _ => {
                let c = match (cond, each) {
                    (Some(cond), _) => self.expr(cond),
                    (None, Some((_, it, _))) => self.b.intrinsic(self.block, "js.more", vec![it], at),
                    (None, None) => self.choice(at),
                };
                let inner = self.b.new_block(at);
                let next = self.b.new_block(at);
                let exit = self.b.new_block(at);
                self.branch(c, inner, exit, at);
                (inner, next, exit)
            }
        };
        self.b.seal(inner);
        self.block = inner;
        if let Some((target, it, keys)) = each {
            let element = if keys {
                self.b.intrinsic(self.block, "js.key", vec![it], span(target))
            } else {
                self.b.intrinsic(self.block, "js.next", vec![it], span(target))
            };
            let binding = if target.kind() == VAR_DECL {
                target.children().find(|d| d.kind() == DECLARATOR).and_then(binding_of)
            } else {
                Some(target)
            };
            if let Some(binding) = binding {
                if binding.kind() == NAME
                    || binding.kind() == OBJECT_PATTERN
                    || binding.kind() == ARRAY_PATTERN
                {
                    self.bind(binding, element);
                } else {
                    self.assign(binding, element);
                }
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
            self.expr(update);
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
        let clauses: Vec<SyntaxNode<'a>> =
            stmt.children().filter(|c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE).collect();
        let exit = self.b.new_block(at);
        let bodies: Vec<BlockId> = clauses.iter().map(|c| self.b.new_block(span(*c))).collect();
        let mut default = None;
        for (i, clause) in clauses.iter().enumerate() {
            if clause.kind() == DEFAULT_CLAUSE {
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
        for (i, clause) in clauses.iter().enumerate() {
            self.b.seal(bodies[i]);
            self.block = bodies[i];
            let skip = usize::from(clause.kind() == CASE_CLAUSE);
            for s in clause.children().skip(skip) {
                self.stmt(s);
            }
            let fall = bodies.get(i + 1).copied().unwrap_or(exit);
            self.goto(fall, at);
        }
        self.breaks.pop();
        self.b.seal(exit);
        self.block = exit;
    }

    fn try_stmt(&mut self, stmt: SyntaxNode<'a>) {
        let at = span(stmt);
        let body = self.b.new_block(at);
        let handler = self.b.new_block(at);
        let c = self.choice(at);
        self.branch(c, body, handler, at);
        self.b.seal(body);
        self.block = body;
        if let Some(block) = stmt.child(BLOCK) {
            self.stmts(block);
        }
        let join = self.b.new_block(at);
        let c = self.choice(at);
        self.branch(c, join, handler, at);
        self.b.seal(handler);
        self.block = handler;
        let finally = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK));
        if self.mode == Mode::Values
            && stmt.child(CATCH_CLAUSE).is_none()
            && let Some(block) = finally
        {
            // Without a handler, an exception runs `finally` and goes on up: the code after
            // the statement runs only when the body finished.
            self.stmts(block);
            if !self.b.is_terminated(self.block) {
                let e = self.b.intrinsic(self.block, "js.caught", Vec::new(), at);
                self.b.terminate(self.block, Terminator::Throw(e), at);
            }
            self.b.seal(join);
            self.block = join;
            self.stmts(block);
            return;
        }
        if let Some(clause) = stmt.child(CATCH_CLAUSE) {
            if let Some(binding) = clause.child(DECLARATOR).and_then(binding_of) {
                let e = self.b.intrinsic(self.block, "js.caught", Vec::new(), span(clause));
                self.bind(binding, e);
            }
            if let Some(block) = clause.child(BLOCK) {
                self.stmts(block);
            }
        }
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        if let Some(block) = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK)) {
            self.stmts(block);
        }
    }

    // Bindings and assignment.

    /// Binds a declared pattern to a value.
    fn bind(&mut self, binding: SyntaxNode<'a>, value: ValueId) {
        let at = span(binding);
        let k = binding.kind();
        if k == NAME {
            let Some(ident) = binding.first_token() else { return };
            let target = self.scopes.resolve_token(ident);
            match self.role_of_token(ident, target) {
                Role::Local(var) => self.b.write_var(var, self.block, value),
                Role::Global(name) | Role::Def(name) | Role::Import(name) => {
                    let sym = self.b.intern(&name);
                    self.b.store(self.block, Place::Global(sym), value, at);
                }
            }
        } else if k == OBJECT_PATTERN {
            for element in binding.children().filter(|e| e.kind() == BINDING_ELEMENT) {
                let rest = element.child_token(DOT3).is_some();
                let part = if rest {
                    value
                } else {
                    match element_key(element) {
                        Some(key) => {
                            let field = self.b.intern(&key);
                            self.b.load(self.block, Place::Field { base: value, field }, span(element))
                        }
                        None => {
                            self.b.load(self.block, Place::Index { base: value, key: None }, span(element))
                        }
                    }
                };
                self.bind_element(element, part);
            }
        } else if k == ARRAY_PATTERN {
            for element in binding.children().filter(|e| e.kind() == BINDING_ELEMENT) {
                let part = self.b.load(self.block, Place::Index { base: value, key: None }, span(element));
                self.bind_element(element, part);
            }
        }
    }

    fn bind_element(&mut self, element: SyntaxNode<'a>, part: ValueId) {
        let part = match after_eq(element) {
            Some(default) => {
                let d = self.expr(default);
                self.b.op(self.block, OpKind::Or, vec![part, d], span(element))
            }
            None => part,
        };
        let inner = element.children().find(|c| c.kind() == OBJECT_PATTERN || c.kind() == ARRAY_PATTERN);
        if let Some(inner) = inner.or_else(|| element.child(NAME)) {
            self.bind(inner, part);
        }
    }

    /// Assigns a value to an assignment target, an expression.
    fn assign(&mut self, target: SyntaxNode<'a>, value: ValueId) {
        let at = span(target);
        let k = target.kind();
        if k == NAME_REF {
            match self.role(target) {
                Role::Local(var) => self.b.write_var(var, self.block, value),
                Role::Global(name) | Role::Import(name) | Role::Def(name) => {
                    let sym = self.b.intern(&name);
                    self.b.store(self.block, Place::Global(sym), value, at);
                }
            }
        } else if k == MEMBER_EXPR {
            if let (Some(base), Some(name)) = (target.first_child(), target.last_token()) {
                let base = self.expr(base);
                let field = self.b.intern(&lossy(name.text()));
                self.b.store(self.block, Place::Field { base, field }, value, at);
            }
        } else if k == INDEX_EXPR {
            let mut parts = target.children();
            if let Some(base) = parts.next() {
                let base = self.expr(base);
                let key = parts.next().map(|k| self.expr(k));
                self.b.store(self.block, Place::Index { base, key }, value, at);
            }
        } else if k == ARRAY_EXPR {
            for element in target.children() {
                let part = self.b.load(self.block, Place::Index { base: value, key: None }, span(element));
                self.assign(element, part);
            }
        } else if k == OBJECT_EXPR {
            for p in target.children() {
                if p.kind() == SHORTHAND_PROPERTY {
                    if let Some(name) = p.first_child() {
                        let field = self.b.intern(&lossy(name.text()));
                        let part = self.b.load(self.block, Place::Field { base: value, field }, span(p));
                        self.assign(name, part);
                    }
                } else if p.kind() == PROPERTY
                    && let (Some(key), Some(inner)) = (member_name_token(p), p.children().last())
                {
                    let field = self.b.intern(&lossy(key.text()));
                    let part = self.b.load(self.block, Place::Field { base: value, field }, span(p));
                    self.assign(inner, part);
                }
            }
        } else if k == PAREN_EXPR || k == NON_NULL_EXPR || k == AS_EXPR || k == SATISFIES_EXPR {
            if let Some(inner) = target.first_child() {
                self.assign(inner, value);
            }
        } else if k == ASSIGN_EXPR {
            // A default in a destructuring assignment: `[a = 1] = list`.
            if let Some(inner) = target.first_child() {
                self.assign(inner, value);
            }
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

    fn global(&mut self, name: &str, at: Span) -> ValueId {
        let sym = self.b.intern(name);
        self.b.load(self.block, Place::Global(sym), at)
    }

    fn name_value(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        match self.role(e) {
            Role::Local(var) => self.b.read_var(var, self.block),
            Role::Def(path) => {
                let sym = self.b.intern(&format!(":{path}"));
                self.b.constant(self.block, Constant::Func(sym), at)
            }
            Role::Global(q) if self.mode == Mode::Values && q == "undefined" => {
                self.b.constant(self.block, Constant::Null, at)
            }
            Role::Import(q) | Role::Global(q) => self.global(&q, at),
        }
    }

    #[allow(
        clippy::too_many_lines,
        clippy::many_single_char_names,
        reason = "one arm per kind of expression"
    )]
    fn expr_inner(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let k = e.kind();
        if k == NAME_REF || k == NAME {
            return self.name_value(e);
        }
        if k == THIS_EXPR {
            return match self.this {
                Some(var) => self.b.read_var(var, self.block),
                None => self.global("this", at),
            };
        }
        if k == LITERAL {
            let value = match e.first_token().map(|t| (t.kind(), t.text())) {
                Some((TRUE_KW, _)) => Constant::Bool(true),
                Some((FALSE_KW, _)) => Constant::Bool(false),
                Some((NUMBER, text)) => {
                    let text = lossy(text).replace('_', "");
                    text.parse::<i64>().map_or_else(|_| Constant::Number(text.into()), Constant::Int)
                }
                Some((STRING, text)) => {
                    Constant::Str(string_value(text).unwrap_or_default().into_bytes().into())
                }
                // A regular expression is an object and a bigint a number, never null.
                Some((REGEX, _)) if self.mode == Mode::Values => {
                    let ty = self.b.intern("RegExp");
                    return self.b.alloc(self.block, Some(ty), at);
                }
                Some((BIGINT, text)) if self.mode == Mode::Values => Constant::Number(lossy(text).into()),
                _ => Constant::Null,
            };
            return self.b.constant(self.block, value, at);
        }
        if k == TEMPLATE_EXPR {
            return self.template(e);
        }
        if self.mode == Mode::Values && chain_top(e) {
            return self.chain(e);
        }
        if k == AWAIT_EXPR
            && self.mode == Mode::Values
            && let Some(inner) = e.first_child()
        {
            let v = self.expr(inner);
            return self.b.intrinsic(self.block, "js.await", vec![v], at);
        }
        if k == NON_NULL_EXPR
            && self.mode == Mode::Values
            && let Some(inner) = e.first_child()
        {
            let v = self.expr(inner);
            return self.b.intrinsic(self.block, "ts.nonnull", vec![v], at);
        }
        if k == PAREN_EXPR
            && self.mode == Mode::Values
            && jsdoc_cast(e)
            && let Some(inner) = e.first_child()
        {
            let v = self.expr(inner);
            return self.b.intrinsic(self.block, "ts.nonnull", vec![v], at);
        }
        if k == AWAIT_EXPR
            && let Some(inner) = e.first_child()
        {
            // The value is the awaited one, as the models of its call say; a note that it was
            // awaited tells sinks that a response serializes such values, as JSON.
            let v = self.expr(inner);
            self.b.intrinsic_effect(self.block, "js.awaited", &[v], at);
            return v;
        }
        if k == PAREN_EXPR
            || k == NON_NULL_EXPR
            || k == AS_EXPR
            || k == SATISFIES_EXPR
            || k == SPREAD_ELEMENT
            || k == INSTANTIATION_EXPR
        {
            return match e.first_child() {
                Some(inner) => self.expr(inner),
                None => self.opaque("expression", Vec::new(), at),
            };
        }
        if k == TYPE_ASSERTION {
            return match e.children().last() {
                Some(inner) => self.expr(inner),
                None => self.opaque("expression", Vec::new(), at),
            };
        }
        if k == ARRAY_EXPR {
            let list = self.b.alloc(self.block, None, at);
            for element in e.children() {
                let v = self.expr(element);
                self.b.store(self.block, Place::Index { base: list, key: None }, v, span(element));
            }
            return list;
        }
        if k == OBJECT_EXPR {
            return self.object(e);
        }
        if is_function(k) {
            return self.function_value(e);
        }
        if k == CLASS_EXPR {
            return self.opaque("class", Vec::new(), at);
        }
        if k == MEMBER_EXPR {
            let (Some(base), Some(name)) = (e.first_child(), e.last_token()) else {
                return self.opaque("member", Vec::new(), at);
            };
            let base = self.expr(base);
            self.chain_test(e, base, at);
            let field = self.b.intern(&lossy(name.text()));
            return self.b.load(self.block, Place::Field { base, field }, at);
        }
        if k == INDEX_EXPR {
            let mut parts = e.children();
            let Some(base) = parts.next() else { return self.opaque("index", Vec::new(), at) };
            let base = self.expr(base);
            self.chain_test(e, base, at);
            let key = parts.next().map(|k| self.expr(k));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        if k == CALL_EXPR || k == NEW_EXPR {
            return self.call(e);
        }
        if k == TAGGED_TEMPLATE_EXPR {
            // `sql\`...\``: a call of the tag with the template's parts.
            let mut parts = e.children();
            let (Some(tag), Some(template)) = (parts.next(), parts.last()) else {
                return self.opaque("tagged", Vec::new(), at);
            };
            let callee = self.callee(tag);
            let mut args = vec![self.b.constant(self.block, Constant::Str(Box::default()), at)];
            for part in template.children() {
                args.push(self.expr(part));
            }
            let (block, dsts) = self.b.call(self.block, callee, args, 1, None, at);
            self.block = block;
            return dsts[0];
        }
        if k == IMPORT_CALL {
            return self.opaque("import", Vec::new(), at);
        }
        if k == BINARY_EXPR {
            return self.binary(e);
        }
        if k == ASSIGN_EXPR {
            let Some(op) = crate::syntax::operation(e) else { return self.opaque("assign", Vec::new(), at) };
            let value = self.expr(op.right);
            let value = match op.operator {
                "=" => value,
                "&&=" | "||=" | "??=" => {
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
        if k == PREFIX_EXPR || k == POSTFIX_EXPR {
            let Some(inner) = e.first_child() else { return self.opaque("unary", Vec::new(), at) };
            let token = e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
            let v = self.expr(inner);
            return match token {
                Some(PLUS2 | MINUS2) => {
                    let one = self.b.constant(self.block, Constant::Int(1), at);
                    let new = self.b.op(self.block, OpKind::Add, vec![v, one], at);
                    self.assign(inner, new);
                    new
                }
                Some(BANG) => self.b.op(self.block, OpKind::Not, vec![v], at),
                Some(MINUS) => self.b.op(self.block, OpKind::Neg, vec![v], at),
                Some(PLUS) => self.opaque("number", vec![], at),
                Some(TILDE) => self.b.op(self.block, OpKind::BitNot, vec![v], at),
                Some(TYPEOF_KW) => self.opaque("typeof", Vec::new(), at),
                Some(VOID_KW) => self.b.constant(self.block, Constant::Null, at),
                Some(DELETE_KW) => self.opaque("delete", Vec::new(), at),
                _ => v,
            };
        }
        if k == CONDITIONAL_EXPR && self.mode == Mode::Values {
            let parts: Vec<SyntaxNode<'a>> = e.children().collect();
            return match parts.as_slice() {
                [c, a, b] => self.select(*c, *a, *b, at),
                _ => self.opaque("conditional", Vec::new(), at),
            };
        }
        if k == CONDITIONAL_EXPR {
            let parts: Vec<SyntaxNode<'a>> = e.children().collect();
            let values: Vec<ValueId> = parts.iter().map(|p| self.expr(*p)).collect();
            return match values.as_slice() {
                [_, a, b] => self.b.op(self.block, OpKind::Or, vec![*a, *b], at),
                _ => self.opaque("conditional", values, at),
            };
        }
        if k == SEQUENCE_EXPR {
            let mut last = None;
            for part in e.children() {
                last = Some(self.expr(part));
            }
            return last.unwrap_or_else(|| self.opaque("sequence", Vec::new(), at));
        }
        if k == YIELD_EXPR {
            if let Some(inner) = e.first_child() {
                self.expr(inner);
            }
            return self.opaque("yield", Vec::new(), at);
        }
        self.opaque("expression", Vec::new(), at)
    }

    fn object(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let obj = self.b.alloc(self.block, None, at);
        for p in e.children() {
            let pk = p.kind();
            if pk == PROPERTY {
                let Some(value) = p.children().last().filter(|v| v.kind() != COMPUTED_NAME) else { continue };
                let v = self.expr(value);
                match member_name_token(p) {
                    Some(key) => {
                        let text = if key.kind() == STRING {
                            string_value(key.text())
                        } else {
                            Some(lossy(key.text()))
                        };
                        let field = self.b.intern(&text.unwrap_or_default());
                        self.b.store(self.block, Place::Field { base: obj, field }, v, span(p));
                    }
                    None => self.b.store(self.block, Place::Index { base: obj, key: None }, v, span(p)),
                }
            } else if pk == SHORTHAND_PROPERTY {
                let Some(name) = p.first_child() else { continue };
                let v = self.expr(name);
                let field = self.b.intern(&lossy(name.text()));
                self.b.store(self.block, Place::Field { base: obj, field }, v, span(p));
            } else if pk == SPREAD_ELEMENT {
                let v = self.expr(p);
                self.b.store(self.block, Place::Index { base: obj, key: None }, v, span(p));
            } else if is_function(pk) {
                self.function_value(p);
            }
        }
        obj
    }

    /// A function written as an expression: lowered on its own if it is a body of its own,
    /// else run here.
    fn function_value(&mut self, func: SyntaxNode<'a>) -> ValueId {
        let at = span(func);
        if let Some(path) = self.names.path(func.id()) {
            let sym = self.b.intern(&format!(":{path}"));
            return self.b.constant(self.block, Constant::Func(sym), at);
        }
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
        for p in params(func) {
            let v = self.b.intrinsic(self.block, "js.param", Vec::new(), span(p));
            if let Some(binding) = binding_of(p) {
                self.bind(binding, v);
            }
        }
        self.inline.push(Inline { result, exit });
        let (breaks, continues) = (std::mem::take(&mut self.breaks), std::mem::take(&mut self.continues));
        if let Some(body) = func.children().last() {
            if body.kind() == BLOCK {
                self.stmts(body);
            } else if func.kind() == ARROW_FUNCTION {
                let v = self.expr(body);
                let old = self.b.read_var(result, self.block);
                let joined = self.b.op(self.block, OpKind::Or, vec![old, v], at);
                self.b.write_var(result, self.block, joined);
            }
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
        let value = self.b.read_var(result, self.block);
        // What a function expression gives is the function, an object, never null.
        if self.mode == Mode::Values {
            let ty = self.b.intern("Function");
            return self.b.alloc(self.block, Some(ty), at);
        }
        value
    }

    fn template(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let mut parts: Vec<ValueId> = Vec::new();
        for element in e.elements() {
            match element {
                tx0_syntax::Element::Token(t) => {
                    let text = t.text();
                    let k = t.kind();
                    let body: &[u8] = if k == NO_SUBST_TEMPLATE {
                        text.get(1..text.len().saturating_sub(1)).unwrap_or_default()
                    } else if k == TEMPLATE_HEAD || k == TEMPLATE_MIDDLE {
                        text.get(1..text.len().saturating_sub(2)).unwrap_or_default()
                    } else if k == TEMPLATE_TAIL {
                        text.get(1..text.len().saturating_sub(1)).unwrap_or_default()
                    } else {
                        continue;
                    };
                    if !body.is_empty() || parts.is_empty() {
                        let c = self.b.constant(self.block, Constant::Str(body.to_vec().into()), at);
                        parts.push(c);
                    }
                }
                tx0_syntax::Element::Node(n) => {
                    let v = self.expr(n);
                    parts.push(v);
                }
            }
        }
        match parts.len() {
            0 => self.b.constant(self.block, Constant::Str(Box::default()), at),
            1 => parts[0],
            _ => self.b.op(self.block, OpKind::Add, parts, at),
        }
    }

    fn binary(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let Some(op) = crate::syntax::operation(e) else { return self.opaque("binary", Vec::new(), at) };
        if self.mode == Mode::Values && matches!(op.operator, "&&" | "||" | "??") {
            return self.short_circuit(op.left, op.right, op.operator, at);
        }
        if self.mode == Mode::Values && op.operator == "instanceof" {
            // True only where the value is not null; then its class.
            let v = self.expr(op.left);
            let result = self.b.new_var("<instanceof>");
            let f = self.b.constant(self.block, Constant::Bool(false), at);
            self.b.write_var(result, self.block, f);
            let null = self.b.constant(self.block, Constant::Null, at);
            let set = self.b.op(self.block, OpKind::Ne, vec![v, null], at);
            let then = self.b.new_block(at);
            let join = self.b.new_block(at);
            self.branch(set, then, join, at);
            self.b.seal(then);
            self.block = then;
            let class = self.expr(op.right);
            let m = self.b.intrinsic(self.block, "js.instanceof", vec![v, class], at);
            self.b.write_var(result, self.block, m);
            self.goto(join, at);
            self.b.seal(join);
            self.block = join;
            return self.b.read_var(result, self.block);
        }
        let l = self.expr(op.left);
        let r = self.expr(op.right);
        let kind = match op.operator {
            "===" | "==" => OpKind::Eq,
            "!==" | "!=" => OpKind::Ne,
            "<" => OpKind::Lt,
            ">" => OpKind::Gt,
            "<=" => OpKind::Le,
            ">=" => OpKind::Ge,
            "&&" | "||" | "??" => OpKind::Or,
            "instanceof" | "in" => return self.opaque(op.operator, Vec::new(), at),
            other => binary_op(other).unwrap_or(OpKind::Add),
        };
        self.b.op(self.block, kind, vec![l, r], at)
    }

    /// `l && r`, `l || r` or `l ?? r` with a branch: the result is `l` where it decides,
    /// else `r`.
    fn short_circuit(&mut self, l: SyntaxNode<'a>, r: SyntaxNode<'a>, operator: &str, at: Span) -> ValueId {
        let result = self.b.new_var("<logic>");
        let left = self.expr(l);
        self.b.write_var(result, self.block, left);
        let right = self.b.new_block(at);
        let join = self.b.new_block(at);
        match operator {
            "&&" => self.branch(left, right, join, at),
            "||" => self.branch(left, join, right, at),
            _ => {
                let null = self.b.constant(self.block, Constant::Null, at);
                let test = self.b.op(self.block, OpKind::Eq, vec![left, null], at);
                self.branch(test, right, join, at);
            }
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
        if e.kind() == BINARY_EXPR
            && let Some(op) = crate::syntax::operation(e)
            && matches!(op.operator, "&&" | "||")
        {
            let mid = self.b.new_block(at);
            if op.operator == "&&" {
                self.cond(op.left, mid, else_, at);
            } else {
                self.cond(op.left, then, mid, at);
            }
            self.b.seal(mid);
            self.block = mid;
            self.cond(op.right, then, else_, at);
            return true;
        }
        if e.kind() == PREFIX_EXPR
            && e.child_tokens().next().map(tx0_syntax::SyntaxToken::kind) == Some(BANG)
            && let Some(inner) = e.first_child()
        {
            self.cond(inner, else_, then, at);
            return true;
        }
        if self.mode == Mode::Values
            && let Some((subject, equal)) = typeof_test(e)
        {
            // `typeof x === "string"` holds only where `x` is set; where it fails, `x` may be
            // anything.
            let (set, other) = if equal { (then, else_) } else { (else_, then) };
            let v = self.expr(subject);
            let null = self.b.constant(self.block, Constant::Null, at);
            let test = self.b.op(self.block, OpKind::Eq, vec![v, null], at);
            let mid = self.b.new_block(at);
            self.branch(test, other, mid, at);
            self.b.seal(mid);
            self.block = mid;
            let c = self.choice(at);
            self.branch(c, set, other, at);
            return true;
        }
        false
    }

    /// `c ? a : b` with a branch.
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

    /// An optional chain as a whole: its parts, and where a `?.` that finds null continues
    /// with `undefined`.
    fn chain(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        let exit = self.b.new_block(at);
        let result = self.b.new_var("<chain>");
        self.chains.push((exit, result));
        let v = self.chain_part(e);
        self.chains.pop();
        self.b.write_var(result, self.block, v);
        self.goto(exit, at);
        self.b.seal(exit);
        self.block = exit;
        self.b.read_var(result, self.block)
    }

    /// The outermost part of a chain, lowered as if it were not one.
    fn chain_part(&mut self, e: SyntaxNode<'a>) -> ValueId {
        // The node itself, without starting a chain again; its parts as usual.
        let k = e.kind();
        let at = span(e);
        if k == MEMBER_EXPR {
            let (Some(base), Some(name)) = (e.first_child(), e.last_token()) else {
                return self.opaque("member", Vec::new(), at);
            };
            let base = self.expr(base);
            self.chain_test(e, base, at);
            let field = self.b.intern(&lossy(name.text()));
            return self.b.load(self.block, Place::Field { base, field }, at);
        }
        if k == INDEX_EXPR {
            let mut parts = e.children();
            let Some(base) = parts.next() else { return self.opaque("index", Vec::new(), at) };
            let base = self.expr(base);
            self.chain_test(e, base, at);
            let key = parts.next().map(|k| self.expr(k));
            return self.b.load(self.block, Place::Index { base, key }, at);
        }
        if k == NON_NULL_EXPR
            && let Some(inner) = e.first_child()
        {
            let v = self.expr(inner);
            return self.b.intrinsic(self.block, "ts.nonnull", vec![v], at);
        }
        self.call(e)
    }

    /// After the value before the `?.` of `node`, if it has one: continues at the end of
    /// the chain with `undefined` where the value is null.
    fn chain_test(&mut self, node: SyntaxNode<'a>, value: ValueId, at: Span) {
        if self.mode != Mode::Values || node.child_token(QUESTION_DOT).is_none() {
            return;
        }
        let Some(&(exit, result)) = self.chains.last() else { return };
        let null = self.b.constant(self.block, Constant::Null, at);
        let test = self.b.op(self.block, OpKind::Eq, vec![value, null], at);
        let on_null = self.b.new_block(at);
        let go = self.b.new_block(at);
        self.branch(test, on_null, go, at);
        self.b.seal(on_null);
        self.b.seal(go);
        self.block = on_null;
        // The `undefined` of a short-circuit is the null side of a test, not one written in
        // the code: an empty span says so to null flow.
        let undefined = self.b.constant(self.block, Constant::Null, Span::new(at.start, at.start));
        self.b.write_var(result, self.block, undefined);
        self.goto(exit, at);
        self.block = go;
    }

    fn callee(&mut self, callee: SyntaxNode<'a>) -> Callee {
        let callee = unparen(callee);
        let k = callee.kind();
        if k == NAME_REF {
            return match self.role(callee) {
                Role::Def(path) => Callee::Static(self.b.intern(&format!(":{path}"))),
                Role::Import(q) | Role::Global(q) => Callee::Static(self.b.intern(&q)),
                Role::Local(var) => Callee::Value(self.b.read_var(var, self.block)),
            };
        }
        if k == MEMBER_EXPR
            && let (Some(base), Some(name)) = (callee.first_child(), callee.last_token())
        {
            let receiver = self.expr(base);
            self.chain_test(callee, receiver, span(callee));
            let selector = self.b.intern(&lossy(name.text()));
            return Callee::Virtual { receiver, selector };
        }
        Callee::Value(self.expr(callee))
    }

    fn call(&mut self, e: SyntaxNode<'a>) -> ValueId {
        let at = span(e);
        if let Some(m) = required(e) {
            return self.global(&m, at);
        }
        let Some(callee) = e.first_child() else { return self.opaque("call", Vec::new(), at) };
        let target = self.callee(callee);
        if let Callee::Value(f) = target {
            self.chain_test(e, f, at);
        }
        let mut args = Vec::new();
        if let Some(list) = e.child(ARG_LIST) {
            for arg in list.children() {
                args.push(self.expr(arg));
            }
        }
        let guard = if self.mode == Mode::Values && e.kind() == CALL_EXPR {
            let name = match callee.kind() {
                k if k == NAME_REF => Some(callee.text()),
                k if k == MEMBER_EXPR => callee.last_token().map(tx0_syntax::SyntaxToken::text),
                _ => None,
            };
            name.and_then(|n| self.names.guards.get(n)).and_then(|g| Some((*g, *args.get(g.param)?)))
        } else {
            None
        };
        let (block, dsts) = self.b.call(self.block, target, args, 1, None, at);
        self.block = block;
        match guard {
            Some((Guard { asserts: true, .. }, arg)) => {
                self.b.intrinsic(self.block, "ts.nonnull", vec![arg], at);
                dsts[0]
            }
            Some((Guard { asserts: false, .. }, arg)) => self.guarded(dsts[0], arg, at),
            None => dsts[0],
        }
    }

    /// The result of a type guard on `arg`: false where `arg` is null, else `result`.
    fn guarded(&mut self, result: ValueId, arg: ValueId, at: Span) -> ValueId {
        let var = self.b.new_var("<guard>");
        let f = self.b.constant(self.block, Constant::Bool(false), at);
        self.b.write_var(var, self.block, f);
        let null = self.b.constant(self.block, Constant::Null, at);
        let set = self.b.op(self.block, OpKind::Ne, vec![arg, null], at);
        let then = self.b.new_block(at);
        let join = self.b.new_block(at);
        self.branch(set, then, join, at);
        self.b.seal(then);
        self.block = then;
        self.b.write_var(var, self.block, result);
        self.goto(join, at);
        self.b.seal(join);
        self.block = join;
        self.b.read_var(var, self.block)
    }
}

/// Whether a node is a member access, element access or call with a `?.` among the parts
/// of its chain, and the outermost part of that chain.
fn chain_top(e: SyntaxNode<'_>) -> bool {
    let link = |k| k == MEMBER_EXPR || k == INDEX_EXPR || k == CALL_EXPR;
    if !link(e.kind()) && e.kind() != NON_NULL_EXPR {
        return false;
    }
    let continues = e.parent().is_some_and(|p| {
        (link(p.kind()) || p.kind() == NON_NULL_EXPR) && p.first_child().is_some_and(|c| c.id() == e.id())
    });
    if continues {
        return false;
    }
    let mut node = Some(e);
    while let Some(n) = node.filter(|n| link(n.kind()) || n.kind() == NON_NULL_EXPR) {
        if n.child_token(QUESTION_DOT).is_some() {
            return true;
        }
        node = n.first_child();
    }
    false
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
        ">>" | ">>>" => OpKind::Shr,
        _ => return None,
    })
}

/// Whether parentheses are a cast of JavaScript with `JSDoc`, as
/// `/** @type {Connection} */ (graph.get(d))`, to a type without `null` or `undefined`:
/// the counterpart of TypeScript's `x!`.
fn jsdoc_cast(paren: SyntaxNode<'_>) -> bool {
    let Some(open) = paren.first_token() else { return false };
    let Some(comment) =
        open.leading_trivia().filter(|t| t.class() == tx0_syntax::TriviaClass::Comment).last()
    else {
        return false;
    };
    let text = comment.text();
    let Some(at) = text.windows(7).position(|w| w == b"@type {") else { return false };
    let ty = &text[at + 7..];
    let ty = &ty[..ty.iter().position(|&c| c == b'}').unwrap_or(ty.len())];
    let mentions = |w: &[u8]| ty.windows(w.len()).any(|x| x == w);
    text.starts_with(b"/**")
        && !ty.is_empty()
        && !mentions(b"null")
        && !mentions(b"undefined")
        && !mentions(b"?")
        && !mentions(b"*")
        && ty != b"any"
}

/// Functions that throw when their first argument is false: Node's `assert`, and the
/// `Debug.assert` and `invariant` that compilers and frameworks define.
const ASSERTS: &[&[u8]] = &[b"assert", b"assert.ok", b"assert.strict", b"Debug.assert", b"invariant"];

/// `typeof x === "string"` and its negations, with a type that null and undefined do not
/// have: the operand of `typeof`, and whether the test is for equality.
fn typeof_test<'a>(e: SyntaxNode<'a>) -> Option<(SyntaxNode<'a>, bool)> {
    if e.kind() != BINARY_EXPR {
        return None;
    }
    let op = crate::syntax::operation(e)?;
    let equal = match op.operator {
        "===" | "==" => true,
        "!==" | "!=" => false,
        _ => return None,
    };
    let operand = |n: SyntaxNode<'a>| -> Option<SyntaxNode<'a>> {
        let n = unparen(n);
        (n.kind() == PREFIX_EXPR
            && n.child_tokens().next().map(tx0_syntax::SyntaxToken::kind) == Some(TYPEOF_KW))
        .then(|| n.first_child())
        .flatten()
    };
    let (subject, ty) = match (operand(op.left), operand(op.right)) {
        (Some(s), None) => (s, literal_string(op.right)?),
        (None, Some(s)) => (s, literal_string(op.left)?),
        _ => return None,
    };
    matches!(ty.as_str(), "string" | "number" | "boolean" | "function" | "bigint" | "symbol")
        .then_some((subject, equal))
}
