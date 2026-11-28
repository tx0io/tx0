//! Call targets of Java bodies.
//!
//! [`record`] adds to the project summary of a file what other files need for the targets
//! of their calls: every `new C(...)`, every anonymous class with the type it extends and
//! its methods, every lambda with the functional interface the file states for it (the type
//! of the variable or field it initializes, the return type of the method it is returned
//! from, or a cast) or else its number of parameters, and every method reference. Anonymous
//! classes and lambdas carry the path of their bodies, numbered as the lowering numbers
//! them; those in field initializers, which the lowering does not lower, carry none.
//!
//! [`targets`] gives the targets of every call site of a body. The static type of each
//! value comes from a forward pass over the body: parameters and variables by their
//! declared types, `this`, allocations (whose type is exact), casts, fields, and the
//! results of calls, all typed with the resolver of `tx0_project::java`. A call then goes:
//!
//! - for a constructor, `super.m()`, a static, private or final method, or a receiver
//!   whose class is exact or cannot be extended, to the one method it selects;
//! - on a lambda or an anonymous class the body creates, to the lambda's body or the
//!   method of the class;
//! - on a class or interface of the project, to the method that each class below it (class
//!   hierarchy analysis) that some file creates (rapid type analysis) runs for it, to the
//!   methods of anonymous classes below it, and, for the method of a functional interface,
//!   to lambdas typed with an interface below it and to lambdas of the same number of
//!   parameters whose type no file states;
//! - otherwise to unknown targets: a receiver whose type is outside the project and can be
//!   extended (the JDK can create subclasses the project never sees), a method reference
//!   that could implement the method, a class whose members a tool generates, or more than
//!   [`MAX_TARGETS`] targets.
//!
//! Keys of functions are the keys of lowered bodies with [`java_signature`] applied, so that
//! the parameter types a lowering takes from the source and those a summary records agree:
//! [`func_key`] gives the key of a lowered body.

use std::collections::{BTreeSet, HashMap};

use tx0_ir::{
    BlockId, Body, Call, Callee, Constant, EdgeKind, FuncKey, Inst, OpKind, ParamKind, Place, Pooled,
    Terminator, ValueId,
};
use tx0_java::kind::{
    CAST_EXPR, CLASS_BODY, CLASS_TYPE, COMPACT_CONSTRUCTOR_DECL, CONSTRUCTOR_DECL, DECLARATOR, ENUM_BODY,
    ENUM_CONSTANT, FIELD_DECL, INITIALIZER, LAMBDA_EXPR, LOCAL_VAR_DECL, METHOD_DECL, METHOD_REF, NEW_EXPR,
    PARAM, PARAM_LIST, PAREN_EXPR, RETURN_STMT, STATIC_KW,
};
use tx0_project::calls::{CallTargets, Functions, MAX_TARGETS, Targets, java_signature, uses};
use tx0_project::java::{ClassRef, JType, Java, Lookup, Method};
use tx0_project::summary::{MemberKind, TypeKind, flag};
use tx0_project::{Builder, NONE, ProjectContext, TypeId};
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::scope::{Scopes, VarKind};
use crate::summary::{TYPE_DECLS, type_params, written_generic, written_type};

/// The key of a lowered body in the call graph.
#[must_use]
pub fn func_key(body: &Body) -> FuncKey {
    FuncKey { package: body.func.package.clone(), path: java_signature(&body.func.path).into() }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}

fn tokens_text(node: SyntaxNode<'_>) -> String {
    let mut out = String::new();
    for token in node.tokens() {
        out.push_str(&String::from_utf8_lossy(token.text()));
    }
    out
}

/// `name(Type,Type)` as the lowering names a method or constructor.
fn method_name(method: SyntaxNode<'_>) -> String {
    let name =
        if method.kind() == METHOD_DECL { crate::decl::name_text(method) } else { "<init>".to_owned() };
    let types: Vec<String> = method
        .child(PARAM_LIST)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
        .map(|p| crate::scope::type_child(p).map_or_else(String::new, tokens_text))
        .collect();
    format!("{name}({})", types.join(","))
}

fn lambda_arity(lambda: SyntaxNode<'_>) -> usize {
    match lambda.first_child() {
        Some(p) if p.kind() == PARAM => 1,
        Some(p) if p.kind() == PARAM_LIST => p.children().filter(|c| c.kind() == PARAM).count(),
        _ => 0,
    }
}

/// The functional interface a file states for a lambda or method reference, as written.
fn stated_type(node: SyntaxNode<'_>) -> Option<String> {
    let mut at = node;
    let mut parent = node.parent()?;
    while parent.kind() == PAREN_EXPR {
        at = parent;
        parent = parent.parent()?;
    }
    let class_type = |n: SyntaxNode<'_>| {
        crate::scope::type_child(n).filter(|t| t.kind() == CLASS_TYPE).map(|t| written_type(t, &[]))
    };
    match parent.kind() {
        k if k == DECLARATOR => {
            let decl = parent.parent()?;
            (decl.kind() == LOCAL_VAR_DECL || decl.kind() == FIELD_DECL).then(|| class_type(decl)).flatten()
        }
        k if k == RETURN_STMT => {
            let owner = parent.ancestors().find(|a| a.kind() == METHOD_DECL || a.kind() == LAMBDA_EXPR)?;
            if owner.kind() != METHOD_DECL {
                return None;
            }
            crate::decl::return_type(owner).filter(|t| t.kind() == CLASS_TYPE).map(|t| written_type(t, &[]))
        }
        k if k == CAST_EXPR => {
            let ty = parent.children().find(|c| c.kind() == CLASS_TYPE && *c != at)?;
            Some(written_type(ty, &[]))
        }
        _ => None,
    }
}

/// What [`record`] collects while it walks.
struct Recorder<'d> {
    decls: &'d HashMap<NodeId, u32>,
    news: BTreeSet<(u32, String)>,
}

impl Recorder<'_> {
    fn ctx(&self, node: SyntaxNode<'_>) -> u32 {
        node.ancestors().find_map(|a| self.decls.get(&a.id()).copied()).unwrap_or(NONE)
    }

    /// The members of a class body, as the lowering walks them.
    fn members(&mut self, b: &mut Builder, holder: SyntaxNode<'_>, prefix: &str) {
        for member in holder.children() {
            let kind = member.kind();
            if TYPE_DECLS.contains(&kind) {
                let path = join(prefix, &crate::decl::name_text(member));
                for body in member.children().filter(|c| c.kind() == CLASS_BODY || c.kind() == ENUM_BODY) {
                    self.members(b, body, &path);
                }
            } else if kind == ENUM_CONSTANT {
                self.code(b, member, None, &mut (0, 0), true);
                if let Some(body) = member.child(CLASS_BODY) {
                    let path = join(prefix, &crate::decl::name_text(member));
                    self.members(b, body, &path);
                }
            } else if kind == METHOD_DECL || kind == CONSTRUCTOR_DECL || kind == COMPACT_CONSTRUCTOR_DECL {
                if member.child(tx0_java::kind::BLOCK).is_some() {
                    let path = join(prefix, &method_name(member));
                    self.code(b, member, Some(&path), &mut (0, 0), false);
                }
            } else if kind == INITIALIZER {
                let name = if member.child_token(STATIC_KW).is_some() { "<clinit>" } else { "<init-block>" };
                let path = join(prefix, name);
                self.code(b, member, Some(&path), &mut (0, 0), false);
            } else if kind == FIELD_DECL {
                self.code(b, member, None, &mut (0, 0), false);
            }
        }
    }

    /// The code of a body named `path`, or of code the lowering does not lower, with the
    /// counters of local classes and lambdas of the body.
    fn code(
        &mut self,
        b: &mut Builder,
        node: SyntaxNode<'_>,
        path: Option<&str>,
        counters: &mut (u32, u32),
        skip_body: bool,
    ) {
        // Expressions nest as deep as they are long (`"a" + "a" + ...`), so plain nodes are
        // walked with a stack of the next sibling to visit at each level, in the same order
        // as a recursive walk.
        let mut stack: Vec<(Option<SyntaxNode<'_>>, bool)> = vec![(node.first_child(), skip_body)];
        while let Some((next, skip_body)) = stack.last_mut() {
            let Some(child) = *next else {
                stack.pop();
                continue;
            };
            *next = child.next_sibling();
            let skip_body = *skip_body;
            let k = child.kind();
            if skip_body && k == CLASS_BODY {
                continue;
            }
            if k == LAMBDA_EXPR {
                counters.1 += 1;
                let own = path.map(|p| format!("{p}.lambda{}", counters.1));
                let name = stated_type(child).unwrap_or_else(|| format!("#{}", lambda_arity(child)));
                let range = child.text_range();
                let anchor = b.anchor(
                    range.start,
                    range.end,
                    own.as_deref().map(java_signature).as_deref().unwrap_or(""),
                );
                b.use_of(uses::JAVA_LAMBDA, self.ctx(child), &name, &[], anchor);
                self.code(b, child, own.as_deref(), &mut (0, 0), false);
            } else if k == NEW_EXPR {
                self.code(b, child, path, counters, true);
                let Some(ty) = child.child(CLASS_TYPE) else { continue };
                let written = written_type(ty, &[]);
                match child.child(CLASS_BODY) {
                    None => {
                        self.news.insert((self.ctx(child), written));
                    }
                    Some(body) => {
                        counters.0 += 1;
                        let own = path.map(|p| format!("{p}.{}", counters.0));
                        let range = child.text_range();
                        let symbol = own.as_deref().map(java_signature).unwrap_or_default();
                        let anchor = b.anchor(range.start, range.end, &symbol);
                        b.use_of(uses::JAVA_ANON, self.ctx(child), &written, &[], anchor);
                        for m in body.children().filter(|m| m.kind() == METHOD_DECL) {
                            if m.child(tx0_java::kind::BLOCK).is_some() {
                                let sig = java_signature(&method_name(m));
                                b.use_of(uses::JAVA_ANON_METHOD, NONE, &sig, &[], anchor);
                            }
                        }
                        match &own {
                            Some(own) => self.members(b, body, own),
                            None => self.code(b, body, None, &mut (0, 0), false),
                        }
                    }
                }
            } else if TYPE_DECLS.contains(&k) {
                // A local class.
                counters.0 += 1;
                let own = path.map(|p| format!("{p}.{}{}", counters.0, crate::decl::name_text(child)));
                for body in child.children().filter(|c| c.kind() == CLASS_BODY || c.kind() == ENUM_BODY) {
                    match &own {
                        Some(own) => self.members(b, body, own),
                        None => self.code(b, body, None, &mut (0, 0), false),
                    }
                }
            } else if k == METHOD_REF {
                let name = stated_type(child).unwrap_or_else(|| "#".to_owned());
                let range = child.text_range();
                let anchor = b.anchor(range.start, range.end, "");
                b.use_of(uses::JAVA_METHOD_REF, self.ctx(child), &name, &[], anchor);
                self.code(b, child, path, counters, false);
            } else {
                stack.push((child.first_child(), false));
            }
        }
    }
}

/// Adds the records of the [module documentation](self) to a file's summary; `decls` gives
/// the summary index of each type declaration by node.
pub(crate) fn record(tree: &SyntaxTree, b: &mut Builder, decls: &HashMap<NodeId, u32>) {
    let mut r = Recorder { decls, news: BTreeSet::new() };
    let root = tree.root();
    for top in root.children().filter(|c| TYPE_DECLS.contains(&c.kind())) {
        let path = crate::decl::name_text(top);
        for body in top.children().filter(|c| c.kind() == CLASS_BODY || c.kind() == ENUM_BODY) {
            r.members(b, body, &path);
        }
    }
    for (ctx, name) in std::mem::take(&mut r.news) {
        b.use_of(uses::JAVA_NEW, ctx, &name, &[], 0);
    }
}

/// What a file says that the targets of its bodies need.
#[derive(Debug)]
pub struct JavaFile<'t> {
    scopes: Scopes<'t>,
    /// Bodies by their range: methods, constructors, initializers and lambdas.
    bodies: HashMap<(u32, u32), SyntaxNode<'t>>,
    /// Instance creations by the start of their type, where allocations are.
    news: HashMap<u32, SyntaxNode<'t>>,
}

impl<'t> JavaFile<'t> {
    #[must_use]
    pub fn new(tree: &'t SyntaxTree) -> Self {
        let mut bodies = HashMap::new();
        let mut news = HashMap::new();
        for n in tree.root().descendants() {
            let k = n.kind();
            if [METHOD_DECL, CONSTRUCTOR_DECL, COMPACT_CONSTRUCTOR_DECL, INITIALIZER, LAMBDA_EXPR]
                .contains(&k)
            {
                bodies.insert((n.text_range().start, n.text_range().end), n);
            } else if k == NEW_EXPR {
                if let Some(ty) = n.child(CLASS_TYPE) {
                    news.insert(ty.text_range().start, n);
                }
                news.insert(n.text_range().start, n);
            }
        }
        Self { scopes: Scopes::new(tree), bodies, news }
    }
}

/// What [`targets`] reads: the project, through a context that records what is asked, and
/// the file of the body.
#[derive(Debug)]
pub struct JavaView<'c, 'a, 't> {
    pub cx: &'c mut ProjectContext<'a>,
    pub file: &'c JavaFile<'t>,
}

/// The type of a value, as far as the pass knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Vt {
    /// A value of this type or a subtype.
    Static(JType),
    /// A value of exactly this class.
    Exact(JType),
    /// An instance of the anonymous class created at this offset.
    Anon(u32),
    /// A lambda of the body with this path and number of parameters.
    Closure(Box<str>, usize),
    Mixed,
}

/// An anonymous class of the file being checked.
struct LocalAnon {
    path: Box<str>,
    methods: Vec<Box<str>>,
    /// The type it extends or implements, as written, inside the type `ctx`.
    written: Box<str>,
    ctx: u32,
}

struct Pass<'p, 'j, 'a> {
    java: &'p mut Java<'j, 'a>,
    file: u32,
    body: &'p Body,
    /// The type of `this`: the innermost class of the project around the body.
    ctx: u32,
    /// Set when the body is a member of an anonymous class, by the offset of its creation.
    anon_this: Option<u32>,
    types: Vec<Option<Vt>>,
    declared: HashMap<String, Option<String>>,
    anons: HashMap<u32, LocalAnon>,
    package: Box<str>,
}

fn simple(q: &str) -> &str {
    q.rsplit('.').next().unwrap_or(q)
}

fn render(t: &JType, java: &mut Java<'_, '_>) -> String {
    match t {
        JType::Prim(p) => p.name().to_owned(),
        JType::Class(c, _) => {
            let q = java.qualified(c);
            simple(&q).to_owned()
        }
        JType::Array(inner) => render(inner, java),
        JType::Var(v) => v.to_string(),
        JType::Null | JType::Unknown => "?".to_owned(),
    }
}

/// The key of a method, if it has a body somewhere a key can name: a member of the project
/// or a method of the JDK model.
fn method_key(java: &mut Java<'_, '_>, m: &Method) -> Option<FuncKey> {
    if let Some((t, i)) = m.member {
        let (s, _) = java.cx().decl(t);
        let member = &s.members[i as usize];
        let name = if member.kind == MemberKind::Constructor { "<init>" } else { s.str(member.name) };
        let params: Vec<&str> = s.params_of(member).iter().map(|p| s.str(*p)).collect();
        let path = format!("{}.{name}({})", s.nested_name(t.decl), params.join(","));
        return Some(FuncKey { package: s.str(s.module).into(), path: java_signature(&path).into() });
    }
    let ClassRef::Jdk(_) = &m.owner else { return None };
    let q = java.qualified(&m.owner);
    let mut package = Vec::new();
    let mut class = Vec::new();
    for part in q.split('.') {
        if class.is_empty() && part.chars().next().is_some_and(char::is_lowercase) {
            package.push(part);
        } else {
            class.push(part);
        }
    }
    let name = if m.kind == MemberKind::Constructor { "<init>" } else { &m.name };
    let params: Vec<String> = m.params.iter().map(|p| render(p, java)).collect();
    let path = format!("{}.{name}({})", class.join("."), params.join(","));
    Some(FuncKey { package: package.join(".").into(), path: java_signature(&path).into() })
}

fn is_local_kind(kind: VarKind) -> bool {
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

impl Pass<'_, '_, '_> {
    fn written(&mut self, text: &str) -> JType {
        let file = self.file;
        let ctx = self.ctx;
        if ctx == NONE {
            return JType::Unknown;
        }
        self.java.written(file, ctx, text)
    }

    fn set(&mut self, v: ValueId, t: Option<Vt>) -> bool {
        let Some(t) = t else { return false };
        if let Vt::Static(JType::Unknown) | Vt::Exact(JType::Unknown) = t {
            return false;
        }
        let slot = &mut self.types[v.index()];
        match slot {
            None => {
                *slot = Some(t);
                true
            }
            Some(Vt::Mixed) => false,
            Some(old) if *old == t => false,
            Some(_) => {
                *slot = Some(Vt::Mixed);
                true
            }
        }
    }

    fn jtype(&self, v: ValueId) -> JType {
        match self.types.get(v.index()) {
            Some(Some(Vt::Static(t) | Vt::Exact(t))) => t.clone(),
            _ => JType::Unknown,
        }
    }

    fn own(&mut self) -> JType {
        if self.ctx == NONE {
            return JType::Unknown;
        }
        let t = TypeId { file: self.file, decl: self.ctx };
        self.java.own(t)
    }

    /// The method a call selects among the methods named `name` of `t`, by arity and then
    /// by the types of the arguments.
    fn select(&mut self, t: &JType, name: &str, args: &[ValueId], ctor: bool) -> Option<Method> {
        let found = if ctor { self.java.constructors(t) } else { self.java.methods(t, name) };
        let candidates = match found {
            Lookup::Found(c) => c,
            // A type above is not known: the nearest declaration of that arity still
            // decides, if there is one.
            Lookup::Unknown if !ctor => return self.nearest(t, name, args.len(), None),
            _ => return None,
        };
        let arity: Vec<&Method> = candidates
            .iter()
            .filter(|m| m.params.len() == args.len() || (m.is_varargs() && args.len() + 1 >= m.params.len()))
            .collect();
        match arity.as_slice() {
            [] => None,
            [one] => Some((*one).clone()),
            _ => {
                let types: Vec<JType> = args.iter().map(|a| self.jtype(*a)).collect();
                if ctor {
                    // `Java::call` looks up methods by name; for constructors pick by
                    // assignability here.
                    let mut fit = Vec::new();
                    for m in &arity {
                        let ok = m.params.len() == types.len()
                            && m.params
                                .iter()
                                .zip(&types)
                                .all(|(p, a)| self.java.assignable(a, p, true) == Some(true));
                        if ok {
                            fit.push((*m).clone());
                        }
                    }
                    if fit.len() == 1 { fit.pop() } else { None }
                } else {
                    self.java.call(t, name, &types)
                }
            }
        }
    }

    fn result_of(&mut self, call: &Call<Pooled>) -> Option<Vt> {
        let args = self.body.list(call.args).to_vec();
        let m = match call.callee {
            Callee::Virtual { receiver, selector } => {
                let t = self.jtype(receiver);
                let name = self.body.symbol(selector).to_owned();
                self.select(&t, &name, &args, false)?
            }
            Callee::Static(sym) => {
                let symbol = self.body.symbol(sym).to_owned();
                self.static_method(&symbol, &args)?.0
            }
            _ => return None,
        };
        Some(Vt::Static(m.ret))
    }

    /// The method of a static callee, and the type of `this` when the call is a call on
    /// it rather than a call of exactly that method.
    fn static_method(&mut self, symbol: &str, args: &[ValueId]) -> Option<(Method, Option<JType>)> {
        if let Some(class) = symbol.strip_suffix(".<init>") {
            let t = self.written(class);
            let m = self.select(&t, "<init>", args.get(1..).unwrap_or(&[]), true)?;
            return Some((m, None));
        }
        if let Some(name) = symbol.strip_prefix("super.") {
            let own = self.own();
            let sup = self.java.superclass(&own)?;
            return self.select(&sup, name, args, false).map(|m| (m, None));
        }
        if let Some((owner, name)) = symbol.rsplit_once('.') {
            let t = self.written(owner);
            if !t.is_known() {
                return None;
            }
            return self.select(&t, name, args, false).map(|m| (m, None));
        }
        // A call without a receiver: a method of the class around it, or of a class around
        // that one.
        let mut at = self.ctx;
        let mut steps = 0;
        while at != NONE && steps < 32 {
            steps += 1;
            let own = self.java.own(TypeId { file: self.file, decl: at });
            match self.java.methods(&own, symbol) {
                Lookup::Found(_) => {
                    let m = self.select(&own, symbol, args, false)?;
                    return Some((m, Some(own)));
                }
                Lookup::Unknown => {
                    return self.nearest(&own, symbol, args.len(), None).map(|m| (m, Some(own)));
                }
                Lookup::Absent => {}
            }
            at = self.java.cx().summary().types.get(at as usize).map_or(NONE, |d| d.outer);
        }
        // A method imported with `import static`.
        let imports: Vec<(String, String, bool)> = {
            let s = self.java.cx().summary();
            s.imports
                .iter()
                .filter(|i| i.flags & flag::IMPORT_STATIC != 0)
                .map(|i| {
                    (s.str(i.module).to_owned(), s.str(i.name).to_owned(), i.flags & flag::ON_DEMAND != 0)
                })
                .collect()
        };
        for (module, name, on_demand) in imports {
            let owner = if on_demand {
                module.as_str()
            } else if name == symbol {
                module.rsplit_once('.').map_or("", |(o, _)| o)
            } else {
                continue;
            };
            let t = self.written(owner);
            if !t.is_known() {
                if on_demand {
                    continue;
                }
                return None;
            }
            match self.java.methods(&t, symbol) {
                Lookup::Absent => {}
                _ => return self.select(&t, symbol, args, false).map(|m| (m, None)),
            }
        }
        None
    }

    fn infer(&mut self) {
        let body = self.body;
        let entry = body.params_of(BlockId::ENTRY).to_vec();
        for (i, &v) in entry.iter().enumerate() {
            if i < body.params.len() && body.params[i].kind == ParamKind::Receiver {
                let t = match self.anon_this {
                    Some(at) => Some(Vt::Anon(at)),
                    None => Some(Vt::Static(self.own())),
                };
                self.set(v, t);
            }
        }
        for _ in 0..4 {
            let mut changed = false;
            for id in body.block_ids() {
                for inst in body.insts_of(id) {
                    let (dst, t) = match inst {
                        Inst::Alloc { dst, ty: Some(ty), .. } => {
                            if matches!(self.types[dst.index()], Some(Vt::Anon(_))) {
                                continue;
                            }
                            let t = self.written(body.symbol(*ty));
                            (*dst, Some(Vt::Exact(t)))
                        }
                        Inst::Op { dst, op: OpKind::Convert(ty) | OpKind::TypeAssert(ty), .. } => {
                            let t = self.written(body.symbol(*ty));
                            (*dst, Some(Vt::Static(t)))
                        }
                        Inst::Const { dst, value: Constant::Str(_) } => {
                            let t = self.written("String");
                            (*dst, Some(Vt::Exact(t)))
                        }
                        Inst::Load { dst, place } => match body.place(*place) {
                            Place::Field { base, field } => {
                                let t = self.jtype(*base);
                                let name = body.symbol(*field).to_owned();
                                let f = match self.java.field(&t, &name) {
                                    Lookup::Found(f) => Some(Vt::Static(f.ty)),
                                    _ => None,
                                };
                                (*dst, f)
                            }
                            Place::Global(sym) => {
                                let name = body.symbol(*sym).to_owned();
                                (*dst, self.global(&name))
                            }
                            _ => continue,
                        },
                        Inst::Call(call) => match body.list(call.dsts).first() {
                            Some(&d) => (d, self.result_of(call)),
                            None => continue,
                        },
                        _ => continue,
                    };
                    changed |= self.set(dst, t);
                }
                let block = body.block(id);
                if let Terminator::Call { call, .. } = &block.term
                    && let Some(&d) = body.list(call.dsts).first()
                {
                    let t = self.result_of(call);
                    changed |= self.set(d, t);
                }
                for (edge, kind) in block.term.edges() {
                    let offset = usize::from(kind == EdgeKind::Unwind);
                    let targets = body.params_of(edge.block);
                    for (j, &arg) in body.list(edge.args).iter().enumerate() {
                        if let Some(&param) = targets.get(j + offset) {
                            let t = self.types[arg.index()].clone();
                            changed |= self.set(param, t);
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for (i, info) in body.values.iter().enumerate() {
            if matches!(self.types[i], None | Some(Vt::Mixed))
                && let Some(name) = info.name
                && let Some(Some(w)) = self.declared.get(body.symbol(name)).cloned()
            {
                let t = self.written(&w);
                self.types[i] = t.is_known().then_some(Vt::Static(t));
            }
        }
    }

    fn global(&mut self, name: &str) -> Option<Vt> {
        if let Some((owner, field)) = name.rsplit_once('.') {
            let t = self.written(owner);
            return match self.java.field(&t, field) {
                Lookup::Found(f) => Some(Vt::Static(f.ty)),
                _ => None,
            };
        }
        let mut at = self.ctx;
        let mut steps = 0;
        while at != NONE && steps < 32 {
            steps += 1;
            let own = self.java.own(TypeId { file: self.file, decl: at });
            match self.java.field(&own, name) {
                Lookup::Found(f) => return Some(Vt::Static(f.ty)),
                Lookup::Unknown => return None,
                Lookup::Absent => {}
            }
            at = self.java.cx().summary().types.get(at as usize).map_or(NONE, |d| d.outer);
        }
        None
    }

    /// The method that an object of exactly the class `t` runs for `m`.
    fn dispatch(&mut self, t: &JType, m: &Method) -> Option<Method> {
        let pick = self.nearest(t, &m.name, m.params.len(), Some(&m.params))?;
        (pick.flags & flag::ABSTRACT == 0).then_some(pick)
    }

    /// The nearest declaration of a method named `name` for `arity` arguments, from `t`
    /// up through its supertypes, with a body where one is found before the walk ends;
    /// among several of that arity in one class, the one with parameters `want`. `None`
    /// if a type on the way is not known before a declaration with a body is found, or
    /// if the choice among several is open.
    fn nearest(&mut self, t: &JType, name: &str, arity: usize, want: Option<&[JType]>) -> Option<Method> {
        let mut queue = std::collections::VecDeque::from([t.clone()]);
        let mut seen: Vec<ClassRef> = Vec::new();
        let mut abstract_: Option<Method> = None;
        while let Some(at) = queue.pop_front() {
            let JType::Class(c, _) = &at else { return None };
            if seen.contains(c) {
                continue;
            }
            seen.push(c.clone());
            if seen.len() > 256 {
                return None;
            }
            match self.java.declared_methods(&at, name) {
                Lookup::Unknown => return None,
                Lookup::Absent => {}
                Lookup::Found(ms) => {
                    let fit: Vec<Method> = ms
                        .into_iter()
                        .filter(|m| {
                            m.params.len() == arity || (m.is_varargs() && arity + 1 >= m.params.len())
                        })
                        .collect();
                    let pick = match (want, fit.len()) {
                        (_, 0) => None,
                        (_, 1) => fit.into_iter().next(),
                        (Some(w), _) => Some(fit.iter().find(|m| m.params == w)?.clone()),
                        (None, _) => return None,
                    };
                    if let Some(m) = pick {
                        if m.flags & flag::ABSTRACT == 0 {
                            return Some(m);
                        }
                        abstract_.get_or_insert(m);
                    }
                }
            }
            queue.extend(self.java.supertypes(&at)?);
        }
        abstract_
    }

    fn key(&mut self, m: &Method) -> Option<FuncKey> {
        method_key(self.java, m)
    }

    fn anon_key(&self, path: &str, sig: &str, package: &str) -> FuncKey {
        let _ = self;
        FuncKey { package: package.into(), path: format!("{path}.{sig}").into() }
    }

    /// The signature of `m` as anonymous classes record theirs, by name and arity: whether
    /// one of `methods` overrides it.
    fn overrides<'m>(methods: &'m [Box<str>], m: &Method) -> Option<&'m str> {
        methods
            .iter()
            .find(|s| {
                let Some((name, rest)) = s.split_once('(') else { return false };
                let arity = rest.trim_end_matches(')').split(',').filter(|p| !p.is_empty()).count();
                name == &*m.name && arity == m.params.len()
            })
            .map(|s| &**s)
    }

    /// The one abstract method of an interface of the project, by name and number of
    /// parameters, counting those it inherits from interfaces of the project; `Err` when
    /// an interface above it is not known.
    fn sam(&mut self, t: TypeId) -> Result<Option<(String, usize)>, ()> {
        let Some(mut all) = self.java.cx().ancestors(t) else { return Err(()) };
        all.push(t);
        let mut found = Vec::new();
        for a in all {
            let (s, decl) = self.java.cx().decl(a);
            if decl.kind != TypeKind::Interface {
                continue;
            }
            for m in s.members_of(decl) {
                if m.kind == MemberKind::Method && m.flags & flag::ABSTRACT != 0 {
                    found.push((s.str(m.name).to_owned(), s.params_of(m).len()));
                }
            }
        }
        found.dedup();
        Ok(if found.len() == 1 { found.pop() } else { None })
    }

    /// Whether lambdas whose type no file states may implement `m` of the interface `t`,
    /// and, for a method with a body, whether some lambda may be of type `t` at all.
    fn lambdas_apply(&mut self, t: TypeId, m: &Method) -> bool {
        let abstract_ = m.flags & flag::ABSTRACT != 0;
        match self.sam(t) {
            Err(()) => abstract_,
            Ok(None) => false,
            Ok(Some((name, arity))) => !abstract_ || (name == *m.name && arity == m.params.len()),
        }
    }

    /// The targets of a call of `m` on a value whose static type is the class `c` of the
    /// project or one below it.
    fn hierarchy(&mut self, c: TypeId, m: &Method) -> Targets {
        let mut types = vec![c];
        types.extend(self.java.cx().descendants(c));
        types.sort_unstable();
        let mut out = Vec::new();
        let abstract_iface = m.flags & flag::ABSTRACT != 0;
        let mut untyped_lambdas = false;
        for t in types {
            let (summary, decl) = self.java.cx().decl(t);
            if decl.flags & flag::GENERATED_MEMBERS != 0 || summary.has(flag::INCOMPLETE) {
                return Targets::Unknown;
            }
            let kind = decl.kind;
            let concrete = matches!(kind, TypeKind::Class | TypeKind::Enum | TypeKind::Record)
                && decl.flags & flag::ABSTRACT == 0;
            if kind == TypeKind::Enum && decl.flags & flag::CONSTANT_BODIES != 0 {
                return Targets::Unknown;
            }
            let q = self.java.cx().qualified(t).to_owned();
            let own = self.java.own(t);
            if concrete
                && self.java.cx().created(&q)
                && let Some(found) = self.dispatch(&own, m)
            {
                match self.key(&found) {
                    Some(k) => out.push(k),
                    None => return Targets::Unknown,
                }
            }
            let is_iface = kind == TypeKind::Interface;
            if let Some(functions) = self.java.cx().java_functions(&q).cloned() {
                if !self.add_functions(&functions, &own, m, &mut out) {
                    return Targets::Unknown;
                }
                if is_iface && !abstract_iface && !functions.lambdas.is_empty() {
                    // A lambda of this type runs the method's own body.
                    if let Some(d) = self.dispatch(&own, m) {
                        match self.key(&d) {
                            Some(k) => out.push(k),
                            None => return Targets::Unknown,
                        }
                    }
                }
            }
            if is_iface && self.lambdas_apply(t, m) {
                if abstract_iface {
                    untyped_lambdas = true;
                } else if let Ok(Some((_, arity))) = self.sam(t)
                    && self
                        .java
                        .cx()
                        .java_functions(&format!("#{arity}"))
                        .is_some_and(|f| !f.lambdas.is_empty())
                    && let Some(d) = self.dispatch(&own, m)
                {
                    match self.key(&d) {
                        Some(k) => out.push(k),
                        None => return Targets::Unknown,
                    }
                }
            }
            if out.len() > MAX_TARGETS {
                return Targets::Unknown;
            }
        }
        if untyped_lambdas {
            if let Some(refs) = self.java.cx().java_functions("#").map(|f| !f.refs.is_empty())
                && refs
            {
                return Targets::Unknown;
            }
            let key = format!("#{}", m.params.len());
            if let Some(functions) = self.java.cx().java_functions(&key).cloned() {
                for (file, path) in &functions.lambdas {
                    if path.is_empty() {
                        return Targets::Unknown;
                    }
                    let package = self.package_of(*file);
                    out.push(FuncKey { package: package.into(), path: path.clone() });
                }
            }
        }
        Targets::known(out)
    }

    fn package_of(&mut self, file: u32) -> String {
        let s = self.java.cx().summary_unrecorded(file);
        s.str(s.module).to_owned()
    }

    /// Adds the anonymous classes and typed lambdas of one type. `false` if one of them has
    /// no body to name, or a method reference may stand for the method.
    fn add_functions(&mut self, f: &Functions, own: &JType, m: &Method, out: &mut Vec<FuncKey>) -> bool {
        if m.flags & flag::ABSTRACT != 0 && !f.refs.is_empty() {
            return false;
        }
        for a in &f.anon {
            if a.path.is_empty() {
                return false;
            }
            let package = self.package_of(a.file);
            match Self::overrides(&a.methods, m) {
                Some(sig) => out.push(self.anon_key(&a.path, sig, &package)),
                None => {
                    if let Some(d) = self.dispatch(own, m) {
                        match self.key(&d) {
                            Some(k) => out.push(k),
                            None => return false,
                        }
                    }
                }
            }
        }
        if m.flags & flag::ABSTRACT != 0 {
            for (file, path) in &f.lambdas {
                if path.is_empty() {
                    return false;
                }
                let package = self.package_of(*file);
                out.push(FuncKey { package: package.into(), path: path.clone() });
            }
        }
        true
    }

    fn virtual_targets(&mut self, receiver: ValueId, name: &str, args: &[ValueId]) -> Targets {
        let vt = self.types.get(receiver.index()).cloned().flatten();
        match vt {
            Some(Vt::Closure(path, arity)) => {
                if arity == args.len() {
                    Targets::known(vec![FuncKey { package: self.package.clone(), path }])
                } else {
                    Targets::Unknown
                }
            }
            Some(Vt::Anon(at)) => {
                let Some(anon) = self.anons.get(&at) else { return Targets::Unknown };
                let (path, methods, written, ctx) =
                    (anon.path.clone(), anon.methods.clone(), anon.written.clone(), anon.ctx);
                if path.is_empty() {
                    return Targets::Unknown;
                }
                let sup =
                    if ctx == NONE { JType::Unknown } else { self.java.written(self.file, ctx, &written) };
                // The method of the anonymous class, if it declares one of that name and
                // arity; else what the type it extends runs.
                let arity = args.len();
                if let Some(sig) = methods.iter().find(|s| {
                    s.split_once('(').is_some_and(|(n, rest)| {
                        n == name
                            && rest.trim_end_matches(')').split(',').filter(|p| !p.is_empty()).count()
                                == arity
                    })
                }) {
                    return Targets::known(vec![self.anon_key(&path, sig, &self.package.clone())]);
                }
                match self.select(&sup, name, args, false).and_then(|m| self.dispatch(&sup, &m)) {
                    Some(d) => self.key(&d).map_or(Targets::Unknown, |k| Targets::known(vec![k])),
                    None => Targets::Unknown,
                }
            }
            Some(Vt::Exact(t)) => {
                match self.select(&t, name, args, false).and_then(|m| self.dispatch(&t, &m)) {
                    Some(d) => self.key(&d).map_or(Targets::Unknown, |k| Targets::known(vec![k])),
                    None => Targets::Unknown,
                }
            }
            Some(Vt::Static(t)) => {
                let Some(m) = self.select(&t, name, args, false) else { return Targets::Unknown };
                self.on_static(&t, &m)
            }
            _ => Targets::Unknown,
        }
    }

    /// The targets of `m` called on a value of static type `t`.
    fn on_static(&mut self, t: &JType, m: &Method) -> Targets {
        let fixed =
            m.kind == MemberKind::Constructor || m.flags & (flag::STATIC | flag::PRIVATE | flag::FINAL) != 0;
        let class = t.class().cloned();
        let sealed_off = class.as_ref().is_some_and(|c| self.java.is_final(c))
            && class.as_ref().is_none_or(
                |c| !matches!(self.java.kind(c), Some((TypeKind::Enum, f)) if f & flag::CONSTANT_BODIES != 0),
            );
        if fixed || sealed_off {
            let d = if fixed { Some(m.clone()) } else { self.dispatch(t, m) };
            return d.and_then(|d| self.key(&d)).map_or(Targets::Unknown, |k| Targets::known(vec![k]));
        }
        match class {
            Some(ClassRef::Project(c)) => self.hierarchy(c, m),
            _ => Targets::Unknown,
        }
    }

    fn static_targets(&mut self, symbol: &str, args: &[ValueId], site_start: u32) -> Targets {
        if symbol.ends_with(".<init>") && self.anons.contains_key(&site_start) {
            // The constructor of the type an anonymous class extends; an interface has
            // none.
            let anon = &self.anons[&site_start];
            let (written, ctx) = (anon.written.clone(), anon.ctx);
            let sup = if ctx == NONE { JType::Unknown } else { self.java.written(self.file, ctx, &written) };
            if let Some(c) = sup.class()
                && self.java.is_interface(c)
            {
                return Targets::known(Vec::new());
            }
            return match self.select(&sup, "<init>", args.get(1..).unwrap_or(&[]), true) {
                Some(m) => self.key(&m).map_or(Targets::Unknown, |k| Targets::known(vec![k])),
                None => Targets::Unknown,
            };
        }
        if !symbol.contains('.')
            && let Some(at) = self.anon_this
            && let Some(anon) = self.anons.get(&at)
        {
            // Inside an anonymous class, a method it declares or inherits is closer than a
            // method of the classes around it.
            let (path, methods, written, ctx) =
                (anon.path.clone(), anon.methods.clone(), anon.written.clone(), anon.ctx);
            let declared = methods.iter().find(|s| {
                s.split_once('(').is_some_and(|(n, rest)| {
                    n == symbol
                        && rest.trim_end_matches(')').split(',').filter(|p| !p.is_empty()).count()
                            == args.len()
                })
            });
            if let Some(sig) = declared {
                if path.is_empty() {
                    return Targets::Unknown;
                }
                return Targets::known(vec![self.anon_key(&path, sig, &self.package.clone())]);
            }
            let sup = if ctx == NONE { JType::Unknown } else { self.java.written(self.file, ctx, &written) };
            match self.java.methods(&sup, symbol) {
                Lookup::Found(_) => {
                    return match self.select(&sup, symbol, args, false).and_then(|m| self.dispatch(&sup, &m))
                    {
                        Some(d) => self.key(&d).map_or(Targets::Unknown, |k| Targets::known(vec![k])),
                        None => Targets::Unknown,
                    };
                }
                Lookup::Unknown => return Targets::Unknown,
                Lookup::Absent => {}
            }
        }
        let Some((m, on)) = self.static_method(symbol, args) else { return Targets::Unknown };
        match on {
            None => self.key(&m).map_or(Targets::Unknown, |k| Targets::known(vec![k])),
            // A method of a class around the call, called on its `this`.
            Some(own) => self.on_static(&own, &m),
        }
    }
}

/// The targets of every call site of `body`, sorted by site. See the
/// [module documentation](self).
#[allow(clippy::too_many_lines, reason = "the setup of the pass, then one branch per kind of callee")]
pub fn targets(body: &Body, view: &mut JavaView<'_, '_, '_>) -> Vec<CallTargets> {
    let file = view.file;
    let node = file.bodies.get(&(body.span.start, body.span.end)).copied();
    let summary = view.cx.summary();
    // The innermost class of the summary around the body, by the anchors of type names.
    let type_at: HashMap<u32, u32> = (0u32..)
        .zip(&summary.types)
        .filter_map(|(i, t)| summary.anchor(t.anchor).map(|a| (a.start, i)))
        .collect();
    let mut ctx = NONE;
    let mut anon_this = None;
    let mut tparams: Vec<Vec<u8>> = Vec::new();
    if let Some(n) = node {
        for a in std::iter::once(n).chain(n.ancestors()) {
            if a.kind() == METHOD_DECL || a.kind() == CONSTRUCTOR_DECL || TYPE_DECLS.contains(&a.kind()) {
                tparams.extend(type_params(a));
            }
        }
        let mut prev = n;
        for a in n.ancestors() {
            if a.kind() == NEW_EXPR && prev.kind() == CLASS_BODY && anon_this.is_none() {
                anon_this = Some(a.text_range().start);
            }
            prev = a;
            if TYPE_DECLS.contains(&a.kind())
                && let Some(name) = a.child(tx0_java::kind::NAME)
                && let Some(&i) = type_at.get(&name.text_range().start)
            {
                ctx = i;
                break;
            }
        }
    }
    // Anonymous classes of the file, from the summary.
    let mut anons: HashMap<u32, LocalAnon> = HashMap::new();
    let mut last: Option<u32> = None;
    for u in &summary.uses {
        if u.kind == uses::JAVA_ANON {
            let Some(a) = summary.anchor(u.anchor) else { continue };
            anons.insert(
                a.start,
                LocalAnon {
                    path: summary.str(a.symbol).into(),
                    methods: Vec::new(),
                    written: summary.str(u.name).into(),
                    ctx: u.ctx,
                },
            );
            last = Some(a.start);
        } else if u.kind == uses::JAVA_ANON_METHOD
            && let Some(at) = last
            && let Some(a) = anons.get_mut(&at)
        {
            a.methods.push(summary.str(u.name).into());
        }
    }
    // Allocations of anonymous classes are at the type of their creation.
    let mut by_type: HashMap<u32, u32> = HashMap::new();
    for (&start, n) in &file.news {
        if n.text_range().start != start
            && let Some(&at) = anons.contains_key(&n.text_range().start).then_some(&n.text_range().start)
        {
            by_type.insert(start, at);
        }
    }
    // Declared types of the variables of the outermost member around the body.
    let outer = node.map(|n| {
        n.ancestors()
            .filter(|a| {
                [METHOD_DECL, CONSTRUCTOR_DECL, COMPACT_CONSTRUCTOR_DECL, INITIALIZER, FIELD_DECL]
                    .contains(&a.kind())
            })
            .last()
            .unwrap_or(n)
    });
    let mut declared: HashMap<String, Option<String>> = HashMap::new();
    if let Some(o) = outer {
        let (start, end) = (o.text_range().start, o.text_range().end);
        for var in file.scopes.variables() {
            if !is_local_kind(var.kind) {
                continue;
            }
            let r = var.node.text_range();
            if r.start < start || r.end > end {
                continue;
            }
            let text = var
                .ty
                .filter(|t| t.kind() != tx0_java::kind::VAR_TYPE && t.kind() != tx0_java::kind::UNION_TYPE)
                .map(|t| {
                    let mut w = written_generic(t, &tparams);
                    if var.array {
                        w.push_str("[]");
                    }
                    w
                });
            let name = String::from_utf8_lossy(var.name.text()).into_owned();
            match declared.get(&name) {
                Some(old) if *old != text => {
                    declared.insert(name, None);
                }
                Some(_) => {}
                None => {
                    declared.insert(name, text);
                }
            }
        }
    }
    let file_index = view.cx.file();
    let package: Box<str> = summary.str(summary.module).into();
    let mut java = view.cx.java();
    let mut pass = Pass {
        java: &mut java,
        file: file_index,
        body,
        ctx,
        anon_this,
        types: vec![None; body.values.len()],
        declared,
        anons,
        package,
    };
    // Parameters by their declared types.
    let entry = body.params_of(BlockId::ENTRY).to_vec();
    for (i, &v) in entry.iter().enumerate() {
        let name = if i < body.params.len() {
            if body.params[i].kind == ParamKind::Receiver {
                continue;
            }
            body.symbol(body.params[i].name)
        } else {
            match body.captures.get(i - body.params.len()) {
                Some(c) => body.symbol(c.name),
                None => continue,
            }
        };
        if let Some(Some(w)) = pass.declared.get(name).cloned() {
            let t = pass.written(&w);
            pass.set(v, Some(Vt::Static(t)));
        }
    }
    // Allocations of anonymous classes: by the type node the allocation spans.
    let anon_allocs = by_type;
    pass.infer_with(&anon_allocs, file);
    let mut out = Vec::new();
    for id in body.block_ids() {
        let spans = body.spans_of(id);
        let mut calls: Vec<(&Call<Pooled>, u32)> = Vec::new();
        for (k, inst) in body.insts_of(id).iter().enumerate() {
            if let Inst::Call(call) = inst {
                calls.push((call, spans.get(k).map_or(0, |s| s.start)));
            }
        }
        if let Terminator::Call { call, .. } = &body.block(id).term {
            calls.push((call, body.block(id).term_span.start));
        }
        for (call, at) in calls {
            let args = body.list(call.args).to_vec();
            let targets = match call.callee {
                Callee::Virtual { receiver, selector } => {
                    let name = body.symbol(selector).to_owned();
                    pass.virtual_targets(receiver, &name, &args)
                }
                Callee::Static(sym) => {
                    let symbol = body.symbol(sym).to_owned();
                    let at = file.news.get(&at).map_or(at, |n| n.text_range().start);
                    pass.static_targets(&symbol, &args, at)
                }
                Callee::Value(v) => match pass.types.get(v.index()).cloned().flatten() {
                    Some(Vt::Closure(path, _)) => {
                        Targets::known(vec![FuncKey { package: pass.package.clone(), path }])
                    }
                    _ => Targets::Unknown,
                },
                Callee::Unknown(_) => Targets::Unknown,
            };
            out.push(CallTargets { site: call.site, targets });
        }
    }
    out.sort_by_key(|c| c.site);
    out
}

impl Pass<'_, '_, '_> {
    fn infer_with(&mut self, anon_allocs: &HashMap<u32, u32>, file: &JavaFile<'_>) {
        // Allocations whose span starts at the type of an anonymous class creation are
        // instances of that class; lambdas take their number of parameters from the syntax.
        let body = self.body;
        for id in body.block_ids() {
            let spans = body.spans_of(id);
            for (k, inst) in body.insts_of(id).iter().enumerate() {
                let Some(span) = spans.get(k) else { continue };
                match inst {
                    Inst::Alloc { dst, .. } => {
                        if let Some(&at) = anon_allocs
                            .get(&span.start)
                            .or_else(|| self.anons.contains_key(&span.start).then_some(&span.start))
                        {
                            self.types[dst.index()] = Some(Vt::Anon(at));
                        }
                    }
                    Inst::MakeClosure { dst, func, .. } => {
                        let arity =
                            file.bodies.get(&(span.start, span.end)).map_or(usize::MAX, |n| lambda_arity(*n));
                        self.types[dst.index()] =
                            Some(Vt::Closure(java_signature(body.symbol(*func)).into(), arity));
                    }
                    _ => {}
                }
            }
        }
        self.infer();
    }
}
