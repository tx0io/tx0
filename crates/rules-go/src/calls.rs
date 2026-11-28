//! Call targets of Go bodies.
//!
//! [`record`] adds to the project summary of a file what other files need to find the
//! targets of their calls: the file's named types with their fields, embedded fields and
//! interface methods, its functions, methods and package variables with the first result or
//! declared type, and the types it creates values of (see `tx0_project::calls`). Types are
//! written as `Name` for the file's own package and `import/path.Name` for others, through
//! pointers and without type arguments.
//!
//! [`targets`] gives the targets of every call site of a body. A static call goes to the
//! function of its package, or to a function outside the project by import path; a call of
//! a type is a conversion and has no target. A call of a closure the body makes goes to the
//! closure's body. A method call goes by the static type of the receiver, which a small
//! forward pass over the body works out from allocations, conversions, parameters, declared
//! variables, fields, package variables and the results of calls of the project:
//!
//! - on a named type of the project that is not an interface, to the method its method set
//!   has, promoted through embedded fields or not;
//! - on an interface of the project (or a type parameter constrained by one), to the
//!   method of every type of the project whose method set covers the interface and that
//!   some file creates a value of;
//! - otherwise, as on a type outside the project, an interface method promoted from an
//!   embedded field or a field holding a function, to unknown targets.
//!
//! Keys of functions are `FuncKey { package: directory of the file, path }`, since package
//! names repeat across directories; [`func_key`] gives the key of a lowered body. Functions
//! outside the project are keyed by import path. Methods promoted from types outside the
//! project are not known, so a type that embeds one may be missing among the candidates
//! of an interface call.

use std::collections::HashMap;

use tx0_go::kind::{
    ALIAS_SPEC, ARG_LIST, ARRAY_TYPE, CALL_EXPR, COMPOSITE_LIT, FIELD_DECL, FUNC_DECL, FUNC_LIT, IDENT,
    IMPORT_DECL, IMPORT_SPEC, INTERFACE_TYPE, MAP_TYPE, METHOD_ELEM, NAME, PACKAGE_CLAUSE, PARAM_DECL,
    PARAM_LIST, POINTER_TYPE, RECEIVER, RESULT, SELECTOR_EXPR, SLICE_TYPE, STRUCT_TYPE, TYPE_DECL, TYPE_ELEM,
    TYPE_NAME, TYPE_PARAM, TYPE_PARAMS, TYPE_SPEC, VAR_DECL, VAR_SPEC,
};
use tx0_ir::{BlockId, Body, Callee, EdgeKind, FuncKey, Inst, OpKind, Place, Terminator, ValueId};
use tx0_project::calls::{CallTargets, GoType, Targets, uses};
use tx0_project::summary::{MemberKind, NewMember, TypeKind, flag};
use tx0_project::{Builder, NONE, ProjectContext};
use tx0_syntax::{SyntaxNode, SyntaxTree};

use crate::scope::{default_import_name, import_path};

/// The directory of a file, which keys its package.
#[must_use]
pub fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The key of a lowered body of the file at `path` in the call graph.
#[must_use]
pub fn func_key(path: &str, body: &Body) -> FuncKey {
    FuncKey { package: directory(path).into(), path: body.func.path.clone() }
}

/// The names imports give packages in a file, to their import paths.
fn imports(tree: &SyntaxTree) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for spec in tree.root().children().filter(|n| n.kind() == IMPORT_DECL).flat_map(SyntaxNode::children) {
        if spec.kind() != IMPORT_SPEC {
            continue;
        }
        let Some(path) = import_path(spec) else { continue };
        let name = match spec.child_token(IDENT) {
            Some(alias) => Some(alias.text()),
            None => default_import_name(path),
        };
        if let Some(name) = name.filter(|n| *n != b"_") {
            out.insert(
                String::from_utf8_lossy(name).into_owned(),
                String::from_utf8_lossy(path).into_owned(),
            );
        }
    }
    out
}

fn text(token: tx0_syntax::SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// A type node as summaries write types: through pointers, `Name` or `import/path.Name`.
fn written(node: SyntaxNode<'_>, imports: &HashMap<String, String>) -> Option<String> {
    let mut node = node;
    while node.kind() == POINTER_TYPE {
        node = node.children().find(|c| c.kind() != tx0_go::kind::STAR)?;
    }
    if node.kind() == TYPE_ELEM {
        node = node.first_child()?;
        while node.kind() == POINTER_TYPE {
            node = node.first_child()?;
        }
    }
    let idents: Vec<String> = match node.kind() {
        k if k == TYPE_NAME => node.child_tokens().filter(|t| t.kind() == IDENT).map(text).collect(),
        k if k == NAME => node.child_token(IDENT).map(text).into_iter().collect(),
        k if k == SELECTOR_EXPR => {
            let operand = node.first_child().filter(|o| o.kind() == NAME)?;
            vec![operand.child_token(IDENT).map(text)?, node.child_token(IDENT).map(text)?]
        }
        _ => return None,
    };
    match idents.as_slice() {
        [name] => Some(name.clone()),
        [pkg, name] => Some(format!("{}.{name}", imports.get(pkg)?)),
        _ => None,
    }
}

/// Text as the lowering writes types, such as `pkg.T` or `*T`, as summaries write types.
fn from_lowering(text: &str, imports: &HashMap<String, String>) -> Option<String> {
    let t = text.trim_start_matches(['*', '&']).trim();
    let t = t.split('[').next().unwrap_or(t);
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.') {
        return None;
    }
    match t.split_once('.') {
        Some((pkg, name)) => Some(format!("{}.{name}", imports.get(pkg)?)),
        None => Some(t.to_owned()),
    }
}

/// The first result type of a function or method, as summaries write types.
fn first_result(node: SyntaxNode<'_>, imports: &HashMap<String, String>) -> String {
    let Some(result) = node.child(RESULT) else { return String::new() };
    let ty = match result.children().find(|c| c.kind() == PARAM_DECL) {
        Some(decl) => decl.children().last(),
        None => result.first_child(),
    };
    ty.and_then(|t| written(t, imports)).unwrap_or_default()
}

fn anchor_of(b: &mut Builder, token: tx0_syntax::SyntaxToken<'_>) -> u32 {
    let range = token.text_range();
    b.anchor(range.start, range.end, "")
}

fn field(b: &mut Builder, ty: u32, name: &str, written: &str, implicit: bool, anchor: u32) {
    let flags = if implicit { flag::IMPLICIT } else { 0 };
    b.member(
        ty,
        &NewMember {
            name,
            kind: MemberKind::Field,
            flags,
            ty: written,
            params: Vec::new(),
            anchor,
            generic: "",
        },
    );
}

/// Adds the records of the [module documentation](self) to a file's summary.
pub(crate) fn record(tree: &SyntaxTree, b: &mut Builder) {
    let imports = imports(tree);
    let root = tree.root();
    for decl in root.children() {
        if decl.kind() == TYPE_DECL {
            for spec in decl.children().filter(|s| s.kind() == TYPE_SPEC || s.kind() == ALIAS_SPEC) {
                record_type(b, spec, &imports);
            }
        } else if decl.kind() == FUNC_DECL {
            let Some(name) = decl.child_token(IDENT) else { continue };
            let result = first_result(decl, &imports);
            let anchor = anchor_of(b, name);
            let receiver = decl
                .child(RECEIVER)
                .and_then(|r| r.descendants().find(|n| n.kind() == TYPE_NAME))
                .and_then(|t| t.child_token(IDENT));
            let (full, kind) = match receiver {
                Some(ty) => (format!("{}.{}", text(ty), text(name)), MemberKind::Method),
                None => (text(name), MemberKind::Function),
            };
            b.member(
                NONE,
                &NewMember {
                    name: &full,
                    kind,
                    flags: 0,
                    ty: &result,
                    params: Vec::new(),
                    anchor,
                    generic: "",
                },
            );
        } else if decl.kind() == VAR_DECL {
            for spec in decl.descendants().filter(|s| s.kind() == VAR_SPEC) {
                let Some(ty) = spec.children().find(|c| c.kind() == TYPE_NAME || c.kind() == POINTER_TYPE)
                else {
                    continue;
                };
                let Some(w) = written(ty, &imports) else { continue };
                for ident in spec.child_tokens().filter(|t| t.kind() == IDENT) {
                    let anchor = anchor_of(b, ident);
                    let name = text(ident);
                    b.member(
                        NONE,
                        &NewMember {
                            name: &name,
                            kind: MemberKind::Variable,
                            flags: 0,
                            ty: &w,
                            params: Vec::new(),
                            anchor,
                            generic: "",
                        },
                    );
                }
            }
        }
    }
    record_created(tree, b, &imports);
}

fn record_type(b: &mut Builder, spec: SyntaxNode<'_>, imports: &HashMap<String, String>) {
    let Some(name) = spec.child_token(IDENT) else { return };
    let anchor = anchor_of(b, name);
    let name = text(name);
    let underlying = spec.children().find(|c| c.kind() != TYPE_PARAMS);
    let kind = if spec.kind() == ALIAS_SPEC {
        TypeKind::Alias
    } else {
        match underlying.map(SyntaxNode::kind) {
            Some(k) if k == STRUCT_TYPE => TypeKind::Struct,
            Some(k) if k == INTERFACE_TYPE => TypeKind::Interface,
            _ => TypeKind::Class,
        }
    };
    let t = b.type_decl(&name, NONE, kind, 0, anchor);
    let Some(underlying) = underlying else { return };
    match kind {
        TypeKind::Struct => {
            for decl in underlying.children().filter(|f| f.kind() == FIELD_DECL) {
                let Some(ty) = decl.first_child() else { continue };
                let w = written(ty, imports).unwrap_or_default();
                let names: Vec<_> = decl.child_tokens().filter(|t| t.kind() == IDENT).collect();
                if names.is_empty() {
                    let simple = w.rsplit(['.', '/']).next().unwrap_or("").to_owned();
                    let anchor = b.anchor(ty.text_range().start, ty.text_range().end, "");
                    field(b, t, &simple, &w, true, anchor);
                } else {
                    for n in names {
                        let anchor = anchor_of(b, n);
                        field(b, t, &text(n), &w, false, anchor);
                    }
                }
            }
        }
        TypeKind::Interface => {
            for elem in underlying.children() {
                if elem.kind() == METHOD_ELEM {
                    let Some(m) = elem.child_token(IDENT) else { continue };
                    let anchor = anchor_of(b, m);
                    let result = first_result(elem, imports);
                    let params = elem.child(PARAM_LIST).map_or(0, |p| p.children().count());
                    b.member(
                        t,
                        &NewMember {
                            name: &text(m),
                            kind: MemberKind::Method,
                            flags: flag::ABSTRACT,
                            ty: &result,
                            params: vec![String::new(); params],
                            anchor,
                            generic: "",
                        },
                    );
                } else if elem.kind() == TYPE_ELEM
                    && let Some(w) = written(elem, imports)
                {
                    let anchor = b.anchor(elem.text_range().start, elem.text_range().end, "");
                    field(b, t, "", &w, true, anchor);
                }
            }
        }
        _ => {
            // An alias, or a defined type whose underlying type is another named type: an
            // alias has its methods, a defined type of an interface type has its methods.
            if let Some(w) = written(underlying, imports) {
                let anchor = b.anchor(underlying.text_range().start, underlying.text_range().end, "");
                field(b, t, "", &w, true, anchor);
            }
        }
    }
}

/// The element type of a slice, array or map type, through pointers, for composite
/// literals whose elements leave out their type.
fn element(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = node;
    for _ in 0..8 {
        if node.kind() == SLICE_TYPE || node.kind() == ARRAY_TYPE || node.kind() == MAP_TYPE {
            node = node.children().filter(|c| c.kind() != tx0_go::kind::LITERAL).last()?;
        } else if node.kind() == POINTER_TYPE {
            node = node.first_child()?;
        } else {
            return Some(node);
        }
    }
    None
}

fn record_created(tree: &SyntaxTree, b: &mut Builder, imports: &HashMap<String, String>) {
    let mut created: Vec<String> = Vec::new();
    let mut converted: Vec<String> = Vec::new();
    for node in tree.root().descendants() {
        let k = node.kind();
        if k == COMPOSITE_LIT {
            let Some(ty) = node.first_child() else { continue };
            if let Some(w) = element(ty).and_then(|t| written(t, imports)) {
                created.push(w);
            }
        } else if k == VAR_SPEC {
            if let Some(ty) = node.children().find(|c| c.kind() == TYPE_NAME || c.kind() == ARRAY_TYPE)
                && let Some(w) =
                    element(ty).filter(|t| t.kind() == TYPE_NAME).and_then(|t| written(t, imports))
            {
                created.push(w);
            }
        } else if k == FIELD_DECL {
            if let Some(ty) = node.children().find(|c| c.kind() == TYPE_NAME || c.kind() == ARRAY_TYPE)
                && let Some(w) =
                    element(ty).filter(|t| t.kind() == TYPE_NAME).and_then(|t| written(t, imports))
            {
                created.push(w);
            }
        } else if k == CALL_EXPR {
            let Some(callee) = node.first_child() else { continue };
            let args: Vec<_> = node.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            let builtin = (callee.kind() == NAME)
                .then(|| callee.child_token(IDENT).map(|t| t.text().to_vec()))
                .flatten();
            match (builtin.as_deref(), args.as_slice()) {
                (Some(b"new"), [ty]) => {
                    if let Some(w) = written(*ty, imports) {
                        created.push(w);
                    }
                }
                (Some(b"make"), [ty, ..]) => {
                    if let Some(w) = element(*ty).and_then(|t| written(t, imports)) {
                        created.push(w);
                    }
                }
                (_, [_]) => {
                    if let Some(w) = written(callee, imports) {
                        converted.push(w);
                    } else if callee.kind() == tx0_go::kind::PAREN_EXPR
                        && let Some(w) = callee.first_child().and_then(|c| written(c, imports))
                    {
                        converted.push(w);
                    }
                }
                _ => {}
            }
        }
    }
    for (kind, mut list) in [(uses::GO_CREATED, created), (uses::GO_CONVERTED, converted)] {
        list.sort_unstable();
        list.dedup();
        for name in list {
            b.use_of(kind, NONE, &name, &[], 0);
        }
    }
}

/// What a file says that the targets of its bodies need: its directory, package and
/// imports, and its functions by span.
#[derive(Debug)]
pub struct GoFile<'t> {
    dir: String,
    package: String,
    imports: HashMap<String, String>,
    /// `FUNC_DECL` and `FUNC_LIT` nodes by their range.
    funcs: HashMap<(u32, u32), SyntaxNode<'t>>,
}

impl<'t> GoFile<'t> {
    #[must_use]
    pub fn new(tree: &'t SyntaxTree, path: &str) -> Self {
        let package = tree
            .root()
            .child(PACKAGE_CLAUSE)
            .and_then(|p| p.child_token(IDENT))
            .map(text)
            .unwrap_or_default();
        let funcs = tree
            .root()
            .descendants()
            .filter(|n| n.kind() == FUNC_DECL || n.kind() == FUNC_LIT)
            .map(|n| ((n.text_range().start, n.text_range().end), n))
            .collect();
        Self { dir: directory(path).to_owned(), package, imports: imports(tree), funcs }
    }
}

/// What [`targets`] reads: the project, through a context that records what is asked, and
/// the file of the body.
#[derive(Debug)]
pub struct GoView<'c, 'a, 't> {
    pub cx: &'c mut ProjectContext<'a>,
    pub file: &'c GoFile<'t>,
}

/// The type of a value, as far as the pass knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ty {
    Known(GoType),
    /// Several types reach the value.
    Mixed,
}

struct Pass<'v, 'c, 'a, 't> {
    view: &'v mut GoView<'c, 'a, 't>,
    body: &'v Body,
    types: Vec<Option<Ty>>,
    /// Declared types of the variables of the enclosing function by name, as written;
    /// `None` where two declarations of a name disagree.
    declared: HashMap<String, Option<String>>,
}

/// Names declared in a function with a type: parameters, results, variables, and type
/// parameters (by their constraint).
fn declared_names(
    func: SyntaxNode<'_>,
    imports: &HashMap<String, String>,
) -> HashMap<String, Option<String>> {
    let mut out: HashMap<String, Option<String>> = HashMap::new();
    let mut add = |name: String, ty: Option<String>| match out.get(&name) {
        Some(old) if *old != ty => {
            out.insert(name, None);
        }
        Some(_) => {}
        None => {
            out.insert(name, ty);
        }
    };
    let mut constraints: HashMap<String, Option<String>> = HashMap::new();
    for tp in func.children().filter(|c| c.kind() == TYPE_PARAMS).flat_map(SyntaxNode::children) {
        if tp.kind() != TYPE_PARAM {
            continue;
        }
        let constraint = tp.children().last().and_then(|c| written(c, imports));
        for ident in tp.child_tokens().filter(|t| t.kind() == IDENT) {
            constraints.insert(text(ident), constraint.clone());
        }
    }
    let resolve = |ty: Option<String>| -> Option<String> {
        match ty {
            Some(t) if constraints.contains_key(&t) => constraints[&t].clone(),
            other => other,
        }
    };
    for node in func.descendants() {
        let k = node.kind();
        if k == PARAM_DECL || k == VAR_SPEC {
            let ty = node
                .children()
                .find(|c| c.kind() == TYPE_NAME || c.kind() == POINTER_TYPE)
                .and_then(|t| written(t, imports));
            let ty = resolve(ty);
            for ident in node.child_tokens().filter(|t| t.kind() == IDENT) {
                add(text(ident), ty.clone());
            }
        }
    }
    out
}

/// The types of the parameters of a function node, in order, with the receiver first.
fn param_types(func: SyntaxNode<'_>, declared: &HashMap<String, Option<String>>) -> Vec<Option<String>> {
    let mut out = Vec::new();
    for part in func.children().filter(|p| p.kind() == RECEIVER || p.kind() == PARAM_LIST) {
        for decl in part.children().filter(|n| n.kind() == PARAM_DECL) {
            let names: Vec<_> = decl.child_tokens().filter(|t| t.kind() == IDENT).collect();
            if names.is_empty() {
                out.push(None);
            }
            for n in names {
                out.push(declared.get(&text(n)).cloned().flatten());
            }
        }
    }
    out
}

impl Pass<'_, '_, '_, '_> {
    fn resolve(&mut self, dir: &str, written: &str) -> Option<GoType> {
        self.view.cx.go_resolve(dir, written)
    }

    fn own(&mut self, written: &str) -> Option<Ty> {
        let dir = self.view.file.dir.clone();
        self.resolve(&dir, written).map(Ty::Known)
    }

    fn set(&mut self, v: ValueId, ty: Option<Ty>) -> bool {
        let Some(ty) = ty else { return false };
        let slot = &mut self.types[v.index()];
        match slot {
            None => {
                *slot = Some(ty);
                true
            }
            Some(Ty::Mixed) => false,
            Some(old) if *old == ty => false,
            Some(_) => {
                *slot = Some(Ty::Mixed);
                true
            }
        }
    }

    fn known(&self, v: ValueId) -> Option<&GoType> {
        match self.types.get(v.index()) {
            Some(Some(Ty::Known(t))) => Some(t),
            _ => None,
        }
    }

    /// A static callee symbol: the function of the project with its directory, or a
    /// function outside it, or a type.
    fn static_target(&mut self, symbol: &str) -> StaticTarget {
        let Some((qualifier, name)) = symbol.rsplit_once('.') else { return StaticTarget::Unknown };
        let local = qualifier == self.view.file.package && !qualifier.contains('/');
        let dir = if local {
            self.view.file.dir.clone()
        } else {
            match self.view.cx.go_package(qualifier) {
                tx0_project::calls::GoPackage::Dir(d) => d.into(),
                tx0_project::calls::GoPackage::External => {
                    return StaticTarget::External(qualifier.to_owned(), name.to_owned());
                }
                tx0_project::calls::GoPackage::Ambiguous => return StaticTarget::Unknown,
            }
        };
        let key = format!("{dir}|{name}");
        if self.view.cx.go_is_type(&key) {
            return StaticTarget::Type(key);
        }
        match self.view.cx.go_func(&key) {
            Some((file, member)) => StaticTarget::Func { dir, name: name.to_owned(), file, member },
            None => StaticTarget::Unknown,
        }
    }

    fn result_of(&mut self, call: &tx0_ir::Call<tx0_ir::Pooled>) -> Option<Ty> {
        match call.callee {
            Callee::Static(sym) => match self.static_target(self.body.symbol(sym)) {
                StaticTarget::Type(key) => Some(Ty::Known(GoType::Named(key.into()))),
                StaticTarget::Func { dir, file, member, .. } => {
                    let s = self.view.cx.summary_unrecorded(file);
                    let ty = s.str(s.members[member as usize].ty).to_owned();
                    self.resolve(&dir, &ty).map(Ty::Known)
                }
                _ => None,
            },
            Callee::Virtual { receiver, selector } => {
                let Some(GoType::Named(key)) = self.known(receiver).cloned() else { return None };
                let name = self.body.symbol(selector);
                let set = self.view.cx.go_method_set(&key);
                let m = set.iter().find(|m| &*m.name == name)?.clone();
                let s = self.view.cx.summary_unrecorded(m.file);
                let ty = s.str(s.members[m.member as usize].ty).to_owned();
                let dir = m.owner.split('|').next().unwrap_or("").to_owned();
                self.resolve(&dir, &ty).map(Ty::Known)
            }
            _ => None,
        }
    }

    /// The type of the field `name` of a value of type `key`, promoted or not.
    fn field_of(&mut self, key: &str, name: &str, depth: u32) -> Option<Ty> {
        if depth > 6 {
            return None;
        }
        let (s, t) = self.view.cx.go_type(key)?;
        let decl = &s.types[t.decl as usize];
        if decl.kind != TypeKind::Struct {
            return None;
        }
        let dir = key.split('|').next().unwrap_or("").to_owned();
        let members: Vec<(String, String, bool)> = s
            .members_of(decl)
            .iter()
            .filter(|m| m.kind == MemberKind::Field)
            .map(|m| (s.str(m.name).to_owned(), s.str(m.ty).to_owned(), m.flags & flag::IMPLICIT != 0))
            .collect();
        if let Some((_, ty, _)) = members.iter().find(|(n, _, _)| n == name) {
            return self.resolve(&dir, ty).map(Ty::Known);
        }
        for (_, ty, implicit) in &members {
            if *implicit
                && let Some(GoType::Named(inner)) = self.resolve(&dir, ty)
                && let Some(found) = self.field_of(&inner, name, depth + 1)
            {
                return Some(found);
            }
        }
        None
    }

    fn global(&mut self, symbol: &str) -> Option<Ty> {
        let (qualifier, name) = symbol.rsplit_once('.')?;
        let dir = if qualifier == self.view.file.package && !qualifier.contains('/') {
            self.view.file.dir.clone()
        } else {
            match self.view.cx.go_package(qualifier) {
                tx0_project::calls::GoPackage::Dir(d) => d.into(),
                _ => return None,
            }
        };
        let (file, member) = self.view.cx.go_func(&format!("{dir}|{name}"))?;
        let s = self.view.cx.summary_unrecorded(file);
        let m = &s.members[member as usize];
        if m.kind != MemberKind::Variable {
            return None;
        }
        let ty = s.str(m.ty).to_owned();
        self.resolve(&dir, &ty).map(Ty::Known)
    }

    fn infer(&mut self, params: &[Option<String>]) {
        let body = self.body;
        let entry = body.params_of(BlockId::ENTRY);
        for (i, &v) in entry.iter().enumerate() {
            let written = if i < body.params.len() {
                params.get(i).cloned().flatten()
            } else {
                body.captures
                    .get(i - body.params.len())
                    .and_then(|c| self.declared.get(body.symbol(c.name)).cloned().flatten())
            };
            if let Some(w) = written {
                let ty = self.own(&w);
                self.set(v, ty);
            }
        }
        let imports = &self.view.file.imports;
        for _ in 0..4 {
            let mut changed = false;
            for id in body.block_ids() {
                for inst in body.insts_of(id) {
                    let ty = match inst {
                        Inst::Alloc { dst, ty: Some(ty), .. }
                        | Inst::Op { dst, op: OpKind::Convert(ty) | OpKind::TypeAssert(ty), .. } => {
                            let w = from_lowering(body.symbol(*ty), imports);
                            (*dst, w.and_then(|w| self.own(&w)))
                        }
                        Inst::Load { dst, place } => match body.place(*place) {
                            Place::Field { base, field } => {
                                let key = match self.known(*base) {
                                    Some(GoType::Named(k)) => Some(k.clone()),
                                    _ => None,
                                };
                                (*dst, key.and_then(|k| self.field_of(&k, body.symbol(*field), 0)))
                            }
                            Place::Global(sym) => (*dst, self.global(body.symbol(*sym))),
                            _ => continue,
                        },
                        Inst::Call(call) => match body.list(call.dsts).first() {
                            Some(&dst) => (dst, self.result_of(call)),
                            None => continue,
                        },
                        _ => continue,
                    };
                    changed |= self.set(ty.0, ty.1);
                }
                let block = body.block(id);
                if let Terminator::Call { call, .. } = &block.term
                    && let Some(&dst) = body.list(call.dsts).first()
                {
                    let ty = self.result_of(call);
                    changed |= self.set(dst, ty);
                }
                for (edge, kind) in block.term.edges() {
                    let offset = usize::from(kind == EdgeKind::Unwind);
                    let targets = body.params_of(edge.block);
                    for (j, &arg) in body.list(edge.args).iter().enumerate() {
                        if let Some(&param) = targets.get(j + offset) {
                            let ty = self.types[arg.index()].clone();
                            changed |= self.set(param, ty);
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        // A value whose type the pass could not settle has the declared type of its
        // variable, which is its static type.
        for (i, info) in body.values.iter().enumerate() {
            if matches!(self.types[i], None | Some(Ty::Mixed))
                && let Some(name) = info.name
                && let Some(Some(w)) = self.declared.get(body.symbol(name)).cloned()
            {
                self.types[i] = self.own(&w);
            }
        }
    }

    fn method_key(&mut self, owner: &str, name: &str) -> FuncKey {
        let (dir, ty) = owner.split_once('|').unwrap_or(("", owner));
        let _ = self;
        FuncKey { package: dir.into(), path: format!("{ty}.{name}").into() }
    }

    /// The targets of `receiver.selector(...)`.
    fn virtual_targets(&mut self, receiver: ValueId, selector: &str) -> Targets {
        let Some(GoType::Named(key)) = self.known(receiver).cloned() else { return Targets::Unknown };
        let iface = self
            .view
            .cx
            .go_type(&key)
            .is_some_and(|(s, t)| s.types[t.decl as usize].kind == TypeKind::Interface);
        let set = self.view.cx.go_method_set(&key);
        let Some(m) = set.iter().find(|m| &*m.name == selector).cloned() else { return Targets::Unknown };
        if !iface {
            if m.iface {
                // A method of an interface embedded in a struct: chosen at run time.
                return self.interface_targets(&m.owner.clone(), selector);
            }
            return Targets::known(vec![self.method_key(&m.owner, selector)]);
        }
        self.interface_targets(&key, selector)
    }

    /// The targets of a call of `selector` on the interface `key`: the methods of created
    /// types whose method set covers the interface.
    fn interface_targets(&mut self, key: &str, selector: &str) -> Targets {
        let wanted: Vec<Box<str>> = self.view.cx.go_method_set(key).iter().map(|m| m.name.clone()).collect();
        if wanted.is_empty() {
            return Targets::Unknown;
        }
        // The rarest method of the interface narrows the candidates most.
        let mut best: Option<(usize, Box<str>)> = None;
        for w in &wanted {
            let n = self.view.cx.go_implementers_count(w);
            if best.as_ref().is_none_or(|(b, _)| n < *b) {
                best = Some((n, w.clone()));
            }
        }
        let Some((_, rare)) = best else { return Targets::Unknown };
        let candidates: Vec<Box<str>> = self.view.cx.go_implementers(&rare).to_vec();
        let mut out = Vec::new();
        for c in candidates {
            let set = self.view.cx.go_method_set(&c);
            if !wanted.iter().all(|w| set.iter().any(|m| m.name == *w)) {
                continue;
            }
            let Some(m) = set.iter().find(|m| &*m.name == selector).cloned() else { continue };
            if !self.view.cx.created(&c) {
                continue;
            }
            if m.iface {
                return Targets::Unknown;
            }
            out.push(self.method_key(&m.owner, selector));
            if out.len() > tx0_project::calls::MAX_TARGETS {
                return Targets::Unknown;
            }
        }
        Targets::known(out)
    }
}

enum StaticTarget {
    Func { dir: String, name: String, file: u32, member: u32 },
    External(String, String),
    Type(String),
    Unknown,
}

/// The targets of every call site of `body`, sorted by site. See the
/// [module documentation](self).
pub fn targets(body: &Body, view: &mut GoView<'_, '_, '_>) -> Vec<CallTargets> {
    let file = view.file;
    let node = file.funcs.get(&(body.span.start, body.span.end)).copied();
    let outer = node
        .map(|n| n.ancestors().filter(|a| a.kind() == FUNC_DECL || a.kind() == FUNC_LIT).last().unwrap_or(n));
    let declared = outer.map(|o| declared_names(o, &file.imports)).unwrap_or_default();
    let params = node.map(|n| param_types(n, &declared)).unwrap_or_default();
    let mut pass = Pass { view, body, types: vec![None; body.values.len()], declared };
    pass.infer(&params);
    let mut out = Vec::new();
    let mut calls: Vec<&tx0_ir::Call<tx0_ir::Pooled>> = Vec::new();
    for id in body.block_ids() {
        for inst in body.insts_of(id) {
            if let Inst::Call(call) = inst {
                calls.push(call);
            }
        }
        if let Terminator::Call { call, .. } = &body.block(id).term {
            calls.push(call);
        }
    }
    for call in calls {
        let targets = match call.callee {
            Callee::Static(sym) => match pass.static_target(body.symbol(sym)) {
                StaticTarget::Func { dir, name, .. } => {
                    Targets::known(vec![FuncKey { package: dir.into(), path: name.into() }])
                }
                StaticTarget::External(path, name) => {
                    Targets::known(vec![FuncKey { package: path.into(), path: name.into() }])
                }
                StaticTarget::Type(_) => Targets::known(Vec::new()),
                StaticTarget::Unknown => Targets::Unknown,
            },
            Callee::Virtual { receiver, selector } => pass.virtual_targets(receiver, body.symbol(selector)),
            Callee::Value(v) => match body.def_inst(v) {
                Some(Inst::MakeClosure { func, .. }) => {
                    let path = body.symbol(*func);
                    let path = path.strip_prefix(&format!("{}.", file.package)).unwrap_or(path);
                    Targets::known(vec![FuncKey { package: file.dir.as_str().into(), path: path.into() }])
                }
                _ => Targets::Unknown,
            },
            Callee::Unknown(_) => Targets::Unknown,
        };
        out.push(CallTargets { site: call.site, targets });
    }
    out.sort_by_key(|c| c.site);
    out
}
