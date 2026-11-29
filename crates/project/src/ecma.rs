//! Declared types of TypeScript modules.
//!
//! [`Ecma`] reads the types that annotations, interfaces, type aliases and classes declare,
//! across modules, without being a type checker: it resolves type names through the
//! module's own declarations and its imports to the declarations of other modules, looks up
//! properties and methods on declared types and their supertypes, and knows unions,
//! optional members, arrays, functions and a few global types such as `Promise`.
//! Everything else, `any` and `unknown` included, is [`TsType::Unknown`], and inference is
//! limited to what a declaration states: the declared type of a variable or parameter, the
//! declared return type of a function or method, and `async` functions, which return a
//! promise.
//!
//! Like [`crate::java`], every question about other files goes through the
//! [`ProjectContext`], which records it as a dependency.

use std::collections::HashMap;

use crate::rule::ProjectContext;
use crate::summary::{ExportKind, ExprKind, MemberKind, NONE, SuperKind, TypeKind, flag};
use crate::view::TypeId;

/// A primitive type, or one of the special types TypeScript has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TsPrim {
    String,
    Number,
    Boolean,
    Bigint,
    Symbol,
    Undefined,
    Null,
    Void,
    Never,
    /// `object`.
    Object,
}

/// A declared type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsType {
    Prim(TsPrim),
    /// A literal type, by the primitive it belongs to.
    Literal(TsPrim),
    /// An interface, class, enum or type alias of the project, with type arguments.
    Decl(TypeId, Vec<TsType>),
    /// A global type by name, such as `Promise`, `Array`, `Map` or `Date`.
    Global(Box<str>, Vec<TsType>),
    Array(Box<TsType>),
    Union(Vec<TsType>),
    /// A function type with its return type.
    Function(Box<TsType>),
    Unknown,
}

/// Global types that are classes or interfaces of the standard library.
const GLOBALS: [&str; 22] = [
    "Promise",
    "PromiseLike",
    "Array",
    "ReadonlyArray",
    "Map",
    "ReadonlyMap",
    "Set",
    "ReadonlySet",
    "WeakMap",
    "WeakSet",
    "Date",
    "RegExp",
    "Error",
    "Record",
    "Partial",
    "Readonly",
    "Required",
    "Pick",
    "Omit",
    "Function",
    "Object",
    "Symbol",
];

impl TsType {
    /// The members of a union, or the type itself.
    #[must_use]
    pub fn parts(&self) -> Vec<&TsType> {
        match self {
            Self::Union(v) => v.iter().collect(),
            other => vec![other],
        }
    }

    /// Whether `undefined` or `null` is part of the type.
    #[must_use]
    pub fn nullable(&self) -> bool {
        self.parts().iter().any(|p| matches!(p, Self::Prim(TsPrim::Undefined | TsPrim::Null | TsPrim::Void)))
    }

    /// The type without `undefined` and `null`.
    #[must_use]
    pub fn non_null(&self) -> TsType {
        match self {
            Self::Union(v) => {
                let rest: Vec<TsType> = v
                    .iter()
                    .filter(|p| !matches!(p, Self::Prim(TsPrim::Undefined | TsPrim::Null | TsPrim::Void)))
                    .cloned()
                    .collect();
                match rest.len() {
                    0 => Self::Prim(TsPrim::Never),
                    1 => rest.into_iter().next().unwrap_or(Self::Unknown),
                    _ => Self::Union(rest),
                }
            }
            other => other.clone(),
        }
    }

    /// Whether the type or a part of it is unknown.
    #[must_use]
    pub fn has_unknown(&self) -> bool {
        self.parts().iter().any(|p| matches!(p, Self::Unknown))
    }
}

/// A type as written, before its names are resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Text {
    Name(String, Vec<Text>),
    Array(Box<Text>),
    Union(Vec<Text>),
    Function(Box<Text>),
    Literal(TsPrim),
    Unknown,
}

/// Parses the text of a TypeScript type, as far as this model reads types.
fn parse(text: &str) -> Text {
    let tokens = tokens(text);
    let mut p = Parser { t: &tokens, at: 0, depth: 0 };
    let ty = p.union();
    if p.at == tokens.len() { ty } else { Text::Unknown }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Word(String),
    Str,
    Num,
    Punct(char),
    Arrow,
}

fn tokens(text: &str) -> Vec<Tok> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
        } else if c == b'=' && b.get(i + 1) == Some(&b'>') {
            out.push(Tok::Arrow);
            i += 2;
        } else if c == b'"' || c == b'\'' || c == b'`' {
            let q = c;
            i += 1;
            while i < b.len() && b[i] != q {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push(Tok::Str);
        } else if c.is_ascii_digit() || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Num);
        } else if c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80 {
            let start = i;
            while i < b.len()
                && (b[i].is_ascii_alphanumeric()
                    || b[i] == b'_'
                    || b[i] == b'$'
                    || b[i] == b'.'
                    || b[i] >= 0x80)
            {
                i += 1;
            }
            out.push(Tok::Word(text[start..i].to_owned()));
        } else {
            out.push(Tok::Punct(c as char));
            i += 1;
        }
    }
    out
}

struct Parser<'t> {
    t: &'t [Tok],
    at: usize,
    depth: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.at)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::Punct(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn union(&mut self) -> Text {
        self.depth += 1;
        if self.depth > 24 {
            self.at = self.t.len() + 1;
            return Text::Unknown;
        }
        self.eat('|');
        let mut parts = vec![self.postfix()];
        while self.eat('|') {
            parts.push(self.postfix());
        }
        if self.peek() == Some(&Tok::Punct('&')) {
            while self.eat('&') {
                self.postfix();
            }
            self.depth -= 1;
            return Text::Unknown;
        }
        self.depth -= 1;
        if parts.len() == 1 { parts.pop().unwrap_or(Text::Unknown) } else { Text::Union(parts) }
    }

    fn postfix(&mut self) -> Text {
        let mut ty = self.primary();
        while self.peek() == Some(&Tok::Punct('[')) && self.t.get(self.at + 1) == Some(&Tok::Punct(']')) {
            self.at += 2;
            ty = Text::Array(Box::new(ty));
        }
        if self.peek() == Some(&Tok::Punct('[')) {
            // An indexed access type.
            self.skip_group('[', ']');
            return Text::Unknown;
        }
        ty
    }

    fn skip_group(&mut self, open: char, close: char) {
        let mut depth = 0;
        while let Some(t) = self.peek() {
            if *t == Tok::Punct(open) {
                depth += 1;
            } else if *t == Tok::Punct(close) {
                depth -= 1;
                if depth == 0 {
                    self.at += 1;
                    return;
                }
            }
            self.at += 1;
        }
    }

    fn primary(&mut self) -> Text {
        match self.peek().cloned() {
            Some(Tok::Str) => {
                self.at += 1;
                Text::Literal(TsPrim::String)
            }
            Some(Tok::Num) => {
                self.at += 1;
                Text::Literal(TsPrim::Number)
            }
            Some(Tok::Punct('(')) => {
                // A parenthesized type or the parameters of a function type.
                let start = self.at;
                self.skip_group('(', ')');
                if self.peek() == Some(&Tok::Arrow) {
                    self.at += 1;
                    return Text::Function(Box::new(self.union()));
                }
                let end = self.at;
                let mut inner = Parser { t: &self.t[start + 1..end - 1], at: 0, depth: self.depth };
                let ty = inner.union();
                if inner.at == inner.t.len() { ty } else { Text::Unknown }
            }
            Some(Tok::Punct('<')) => {
                self.skip_group('<', '>');
                if self.peek() == Some(&Tok::Punct('(')) {
                    self.skip_group('(', ')');
                    if self.peek() == Some(&Tok::Arrow) {
                        self.at += 1;
                        return Text::Function(Box::new(self.union()));
                    }
                }
                Text::Unknown
            }
            Some(Tok::Punct('{')) => {
                self.skip_group('{', '}');
                Text::Unknown
            }
            Some(Tok::Punct('[')) => {
                self.skip_group('[', ']');
                Text::Unknown
            }
            Some(Tok::Word(w)) => {
                self.at += 1;
                match w.as_str() {
                    "true" | "false" => return Text::Literal(TsPrim::Boolean),
                    "typeof" | "keyof" | "unique" | "readonly" | "infer" | "asserts" | "new" | "abstract" => {
                        // Not modelled: read the rest of the operand and give up.
                        self.postfix();
                        return Text::Unknown;
                    }
                    _ => {}
                }
                let mut args = Vec::new();
                if self.eat('<') {
                    loop {
                        args.push(self.union());
                        if self.eat(',') {
                            continue;
                        }
                        if self.eat('>') {
                            break;
                        }
                        self.at = self.t.len() + 1;
                        return Text::Unknown;
                    }
                }
                if let Some(Tok::Word(k)) = self.peek()
                    && k == "extends"
                {
                    // A conditional type.
                    self.at = self.t.len() + 1;
                    return Text::Unknown;
                }
                Text::Name(w, args)
            }
            _ => {
                self.at = self.t.len() + 1;
                Text::Unknown
            }
        }
    }
}

/// See the [module documentation](self).
pub struct Ecma<'c, 'a> {
    cx: &'c mut ProjectContext<'a>,
    memo: HashMap<u32, TsType>,
    depth: u32,
}

impl std::fmt::Debug for Ecma<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ecma").field("path", &self.cx.path()).finish_non_exhaustive()
    }
}

impl<'a> ProjectContext<'a> {
    /// The declared types of TypeScript, see [`Ecma`].
    pub fn ecma(&mut self) -> Ecma<'_, 'a> {
        Ecma { cx: self, memo: HashMap::new(), depth: 0 }
    }
}

/// A member found on a declared type.
#[derive(Clone, Debug)]
pub struct TsMember {
    pub owner: TypeId,
    pub kind: MemberKind,
    pub flags: u32,
    /// The declared type of a property, or the return type of a method.
    pub ty: TsType,
}

/// The answer to a lookup that may not be decidable.
#[derive(Clone, Debug)]
pub enum TsLookup<T> {
    Found(T),
    Absent,
    Unknown,
}

const DEPTH: u32 = 32;

impl<'a> Ecma<'_, 'a> {
    pub fn cx(&mut self) -> &mut ProjectContext<'a> {
        self.cx
    }

    /// A type as written in a file, with the names of `tparams` standing for unknown types.
    pub fn written(&mut self, file: u32, text: &str, tparams: &[&str]) -> TsType {
        let t = parse(text);
        self.lower(file, &t, tparams, 0)
    }

    fn lower(&mut self, file: u32, t: &Text, tparams: &[&str], depth: u32) -> TsType {
        if depth > DEPTH {
            return TsType::Unknown;
        }
        match t {
            Text::Unknown => TsType::Unknown,
            Text::Literal(p) => TsType::Literal(*p),
            Text::Array(e) => TsType::Array(Box::new(self.lower(file, e, tparams, depth + 1))),
            Text::Function(r) => TsType::Function(Box::new(self.lower(file, r, tparams, depth + 1))),
            Text::Union(v) => {
                let parts: Vec<TsType> = v.iter().map(|p| self.lower(file, p, tparams, depth + 1)).collect();
                TsType::Union(parts)
            }
            Text::Name(name, args) => {
                let prim = match name.as_str() {
                    "string" => Some(TsPrim::String),
                    "number" => Some(TsPrim::Number),
                    "boolean" => Some(TsPrim::Boolean),
                    "bigint" => Some(TsPrim::Bigint),
                    "symbol" => Some(TsPrim::Symbol),
                    "undefined" => Some(TsPrim::Undefined),
                    "null" => Some(TsPrim::Null),
                    "void" => Some(TsPrim::Void),
                    "never" => Some(TsPrim::Never),
                    "object" => Some(TsPrim::Object),
                    _ => None,
                };
                if let Some(p) = prim {
                    return TsType::Prim(p);
                }
                if matches!(name.as_str(), "any" | "unknown" | "this") || tparams.contains(&name.as_str()) {
                    return TsType::Unknown;
                }
                let args: Vec<TsType> =
                    args.iter().map(|a| self.lower(file, a, tparams, depth + 1)).collect();
                match self.resolve(file, name, 0) {
                    Some(t) => {
                        let (summary, decl) = self.cx.decl(t);
                        if decl.kind == TypeKind::Alias {
                            if !args.is_empty() || summary.tparams_of(decl).next().is_some() {
                                return TsType::Unknown;
                            }
                            let rhs = summary
                                .members_of(decl)
                                .first()
                                .map(|m| summary.str(m.ty).to_owned())
                                .unwrap_or_default();
                            let parsed = parse(&rhs);
                            return self.lower(t.file, &parsed, &[], depth + 1);
                        }
                        TsType::Decl(t, args)
                    }
                    None if !name.contains('.')
                        && GLOBALS.contains(&name.as_str())
                        && !self.declares_value(file, name) =>
                    {
                        if name == "Array" || name == "ReadonlyArray" {
                            return TsType::Array(Box::new(
                                args.into_iter().next().unwrap_or(TsType::Unknown),
                            ));
                        }
                        TsType::Global(name.as_str().into(), args)
                    }
                    None => TsType::Unknown,
                }
            }
        }
    }

    /// Whether the file declares or imports a name, which then hides a global of that name.
    fn declares_value(&mut self, file: u32, name: &str) -> bool {
        let summary = self.cx.summary_in(file);
        summary.imports.iter().any(|i| summary.str(i.local) == name)
            || summary.top_members().iter().any(|m| summary.str(m.name) == name)
            || summary.types.iter().any(|t| summary.str(t.name) == name)
    }

    /// The type declaration a type name means in a file: its own top-level declaration, or
    /// the declaration an import names in the module it resolves to.
    fn resolve(&mut self, file: u32, name: &str, depth: u32) -> Option<TypeId> {
        if depth > 6 || name.contains('.') {
            return None;
        }
        let summary = self.cx.summary_in(file);
        let own: Vec<u32> = (0u32..)
            .zip(&summary.types)
            .filter(|(_, t)| t.outer == NONE && summary.str(t.name) == name)
            .map(|(i, _)| i)
            .collect();
        if let [one] = own.as_slice() {
            let t = TypeId { file, decl: *one };
            if file != self.cx.file() {
                self.cx.decl(t);
            }
            return Some(t);
        }
        if own.len() > 1 {
            return None;
        }
        let import = (0u32..).zip(&summary.imports).find(|(_, i)| {
            summary.str(i.local) == name
                && i.flags & (flag::REEXPORT | flag::DYNAMIC | flag::REQUIRE | flag::AUGMENT) == 0
        });
        let (index, import) = import?;
        let imported = summary.str(import.name).to_owned();
        if imported == "*" {
            return None;
        }
        let targets = if file == self.cx.file() {
            self.cx.import_targets(index).to_vec()
        } else {
            self.cx.import_targets_in(file, index).to_vec()
        };
        let [target] = targets.as_slice() else { return None };
        self.exported(*target, &imported, depth + 1)
    }

    /// The declaration a module exports under `name`.
    fn exported(&mut self, file: u32, name: &str, depth: u32) -> Option<TypeId> {
        if depth > 6 {
            return None;
        }
        let summary = self.cx.summary_of(file);
        let export = summary.exports.iter().find(|e| summary.str(e.name) == name)?;
        match export.kind {
            ExportKind::Local => {
                let local = summary.str(export.local);
                let local = if local.is_empty() { name } else { local };
                if local == "default" || local.is_empty() {
                    return None;
                }
                let local = local.to_owned();
                self.resolve(file, &local, depth + 1)
            }
            ExportKind::Reexport => {
                let local = summary.str(export.local).to_owned();
                let from = summary.str(export.from).to_owned();
                let index = (0u32..).zip(&summary.imports).find(|(_, i)| {
                    i.flags & flag::REEXPORT != 0
                        && summary.str(i.module) == from
                        && summary.str(i.name) == local
                })?;
                let targets = self.cx.import_targets_in(file, index.0).to_vec();
                let [target] = targets.as_slice() else { return None };
                self.exported(*target, &local, depth + 1)
            }
            _ => None,
        }
    }

    /// The type parameters of a declaration.
    fn tparams(&mut self, t: TypeId) -> Vec<String> {
        let (summary, decl) = self.cx.decl(t);
        summary.tparams_of(decl).map(str::to_owned).collect()
    }

    /// The property or method `name` of a declared type, or of the declarations it extends
    /// or implements. `Unknown` when a supertype cannot be resolved, the type has an index
    /// signature, or the type is not a declaration of the project.
    pub fn member(&mut self, t: &TsType, name: &str) -> TsLookup<TsMember> {
        let TsType::Decl(id, _) = t else { return TsLookup::Unknown };
        let mut queue = vec![*id];
        let mut seen = Vec::new();
        while let Some(at) = queue.pop() {
            if seen.contains(&at) || seen.len() > 64 {
                continue;
            }
            seen.push(at);
            let (summary, decl) = self.cx.decl(at);
            if decl.flags & flag::GENERATED_MEMBERS != 0 || summary.has(flag::INCOMPLETE) {
                return TsLookup::Unknown;
            }
            if !matches!(decl.kind, TypeKind::Interface | TypeKind::Class) {
                return TsLookup::Unknown;
            }
            let tparams: Vec<String> = summary.tparams_of(decl).map(str::to_owned).collect();
            // Static members belong to the class, not to its objects.
            let candidates: Vec<_> = summary
                .members_of(decl)
                .iter()
                .filter(|m| m.flags & flag::STATIC == 0 && summary.str(m.name) == name)
                .copied()
                .collect();
            let found = match candidates.as_slice() {
                [] => None,
                [one] => Some(*one),
                // A getter with a setter: the getter states the type.
                [..] if candidates.iter().all(|m| m.kind == MemberKind::Field) => {
                    let Some(typed) = candidates.iter().find(|m| !summary.str(m.ty).is_empty()) else {
                        return TsLookup::Unknown;
                    };
                    Some(*typed)
                }
                // Overloads: which one applies is not decided here.
                [..] => return TsLookup::Unknown,
            };
            if let Some(m) = found {
                let text = summary.str(m.ty).to_owned();
                let names: Vec<&str> = tparams.iter().map(String::as_str).collect();
                let ty = if text.is_empty() { TsType::Unknown } else { self.written(at.file, &text, &names) };
                return TsLookup::Found(TsMember { owner: at, kind: m.kind, flags: m.flags, ty });
            }
            // The queue is a stack: interfaces go in first, so that the chain of superclasses,
            // which may implement what an interface leaves optional, is searched before them.
            let mut supers: Vec<(bool, String)> = summary
                .supers_of(decl)
                .iter()
                .map(|s| (s.kind == SuperKind::Extends, summary.str(s.name).to_owned()))
                .collect();
            supers.sort_by_key(|(extends, _)| *extends);
            for (_, s) in supers {
                match self.resolve(at.file, &s, 0) {
                    Some(st) => queue.push(st),
                    None => return TsLookup::Unknown,
                }
            }
        }
        TsLookup::Absent
    }

    /// Whether values of the type may be awaited for a result: `None` when unknown,
    /// `Some(false)` when no part of the type has a `then` member.
    pub fn thenable(&mut self, t: &TsType) -> Option<bool> {
        let mut any = false;
        for p in t.parts() {
            match p {
                TsType::Unknown | TsType::Prim(TsPrim::Object) | TsType::Union(_) => return None,
                TsType::Global(n, _) if matches!(&**n, "Promise" | "PromiseLike") => any = true,
                TsType::Global(n, _)
                    if matches!(
                        &**n,
                        "Object"
                            | "Function"
                            | "Record"
                            | "Partial"
                            | "Readonly"
                            | "Required"
                            | "Pick"
                            | "Omit"
                    ) =>
                {
                    return None;
                }
                TsType::Global(..)
                | TsType::Prim(_)
                | TsType::Literal(_)
                | TsType::Array(_)
                | TsType::Function(_) => {}
                TsType::Decl(..) => match self.member(p, "then") {
                    TsLookup::Found(_) => any = true,
                    TsLookup::Absent => {}
                    TsLookup::Unknown => return None,
                },
            }
        }
        Some(any)
    }

    /// The type of an expression of the file being checked.
    pub fn expr(&mut self, i: u32) -> TsType {
        if let Some(t) = self.memo.get(&i) {
            return t.clone();
        }
        if self.depth > DEPTH {
            return TsType::Unknown;
        }
        self.depth += 1;
        let t = self.expr_uncached(i);
        self.depth -= 1;
        self.memo.insert(i, t.clone());
        t
    }

    fn expr_uncached(&mut self, i: u32) -> TsType {
        let file = self.cx.file();
        let summary = self.cx.summary();
        let Some(e) = summary.exprs.get(i as usize).copied() else { return TsType::Unknown };
        let text = summary.str(e.text).to_owned();
        match e.kind {
            ExprKind::Typed => self.written(file, &text, &[]),
            ExprKind::New => match self.resolve(file, &text, 0) {
                Some(t) if self.tparams(t).is_empty() => TsType::Decl(t, Vec::new()),
                _ => TsType::Unknown,
            },
            ExprKind::Name => self.value_of(file, &text),
            ExprKind::Field => {
                let base = self.expr(e.a).non_null();
                match self.member(&base, &text) {
                    TsLookup::Found(m) if m.kind != MemberKind::Method => m.ty,
                    TsLookup::Found(m) => TsType::Function(Box::new(m.ty)),
                    _ => TsType::Unknown,
                }
            }
            ExprKind::Call => {
                if e.a == NONE {
                    return match self.value_of(file, &text) {
                        TsType::Function(r) => *r,
                        _ => TsType::Unknown,
                    };
                }
                let base = self.expr(e.a).non_null();
                match self.member(&base, &text) {
                    TsLookup::Found(m) if m.kind == MemberKind::Method => m.ty,
                    TsLookup::Found(m) => match m.ty.non_null() {
                        TsType::Function(r) => *r,
                        _ => TsType::Unknown,
                    },
                    _ => TsType::Unknown,
                }
            }
            _ => TsType::Unknown,
        }
    }

    /// The declared type of a top-level function or variable a name means in a file: its
    /// own, or the one an import names.
    fn value_of(&mut self, file: u32, name: &str) -> TsType {
        let Some((owner, m)) = self.value_decl(file, name, 0) else { return TsType::Unknown };
        let summary = self.cx.summary_in(owner);
        let Some(member) = summary.members.get(m as usize).copied() else { return TsType::Unknown };
        let text = summary.str(member.ty).to_owned();
        if text.is_empty() {
            return TsType::Unknown;
        }
        let ty = self.written(owner, &text, &[]);
        if member.kind == MemberKind::Function { TsType::Function(Box::new(ty)) } else { ty }
    }

    fn value_decl(&mut self, file: u32, name: &str, depth: u32) -> Option<(u32, u32)> {
        if depth > 6 {
            return None;
        }
        let summary = self.cx.summary_in(file);
        let top = summary.top;
        let own: Vec<u32> = (top.0..)
            .zip(summary.top_members())
            .filter(|(_, m)| summary.str(m.name) == name)
            .map(|(i, _)| i)
            .collect();
        if let [one] = own.as_slice() {
            if file != self.cx.file() {
                self.cx.summary_of(file);
            }
            return Some((file, *one));
        }
        if !own.is_empty() {
            return None;
        }
        let (index, import) = (0u32..).zip(&summary.imports).find(|(_, i)| {
            summary.str(i.local) == name
                && i.flags
                    & (flag::REEXPORT | flag::DYNAMIC | flag::REQUIRE | flag::AUGMENT | flag::TYPE_ONLY)
                    == 0
        })?;
        let imported = summary.str(import.name).to_owned();
        if imported == "*" || imported == "default" {
            return None;
        }
        let targets = if file == self.cx.file() {
            self.cx.import_targets(index).to_vec()
        } else {
            self.cx.import_targets_in(file, index).to_vec()
        };
        let [target] = targets.as_slice() else { return None };
        let target_summary = self.cx.summary_of(*target);
        let export = target_summary.exports.iter().find(|e| target_summary.str(e.name) == imported)?;
        if export.kind != ExportKind::Local {
            return None;
        }
        let local = target_summary.str(export.local).to_owned();
        let local = if local.is_empty() { imported } else { local };
        self.value_decl(*target, &local, depth + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::{Text, TsPrim, parse};

    fn name(n: &str) -> Text {
        Text::Name(n.to_owned(), Vec::new())
    }

    fn generic(n: &str, args: Vec<Text>) -> Text {
        Text::Name(n.to_owned(), args)
    }

    #[test]
    fn names_generics_arrays_and_unions_are_read() {
        assert_eq!(parse("string"), name("string"));
        assert_eq!(parse("ns.Inner.Type"), name("ns.Inner.Type"), "qualified names are one name");
        assert_eq!(parse("Größe"), name("Größe"));
        assert_eq!(
            parse("Map<string, number[]>"),
            generic("Map", vec![name("string"), Text::Array(Box::new(name("number")))])
        );
        assert_eq!(
            parse("Promise<Promise<T>>"),
            generic("Promise", vec![generic("Promise", vec![name("T")])])
        );
        assert_eq!(parse("T[][]"), Text::Array(Box::new(Text::Array(Box::new(name("T"))))));
        assert_eq!(parse("| A | B"), Text::Union(vec![name("A"), name("B")]), "a leading bar");
        assert_eq!(parse("(A | B)[]"), Text::Array(Box::new(Text::Union(vec![name("A"), name("B")]))));
        assert_eq!(parse("((string))"), name("string"));
    }

    #[test]
    fn literals_are_their_primitive() {
        assert_eq!(parse("'a' | \"b\\\"c\" | `t`"), Text::Union(vec![Text::Literal(TsPrim::String); 3]));
        assert_eq!(parse("1 | -2.5 | 0x1F"), Text::Union(vec![Text::Literal(TsPrim::Number); 3]));
        assert_eq!(parse("true | false"), Text::Union(vec![Text::Literal(TsPrim::Boolean); 2]));
    }

    #[test]
    fn function_types_keep_only_what_they_return() {
        assert_eq!(parse("(a: number, b?: string) => void"), Text::Function(Box::new(name("void"))));
        assert_eq!(parse("<T>(x: T) => T[]"), Text::Function(Box::new(Text::Array(Box::new(name("T"))))));
        assert_eq!(
            parse("() => () => Promise<void>"),
            Text::Function(Box::new(Text::Function(Box::new(generic("Promise", vec![name("void")])))))
        );
    }

    #[test]
    fn comments_are_skipped() {
        assert_eq!(parse("/* the id */ string // trailing"), name("string"));
        assert_eq!(parse("A /* or */ | B"), Text::Union(vec![name("A"), name("B")]));
    }

    /// What the model does not read is unknown, never a wrong type.
    #[test]
    fn types_the_model_does_not_read_are_unknown() {
        for text in [
            "A & B",
            "T[K]",
            "{ a: string }",
            "[string, number]",
            "<T>",
            "keyof T",
            "typeof value",
            "readonly string[]",
            "T extends string ? A : B",
            "Promise<string",
            "Map<string number>",
            "string )",
            "",
            "?",
            "(a, b",
        ] {
            assert_eq!(parse(text), Text::Unknown, "{text:?}");
        }
        // Nesting beyond what any declaration needs gives up instead of recursing on.
        let deep = format!("{}string{}", "(".repeat(40), ")".repeat(40));
        assert_eq!(parse(&deep), Text::Unknown);
        let shallow = format!("{}string{}", "(".repeat(10), ")".repeat(10));
        assert_eq!(parse(&shallow), name("string"));
    }
}
