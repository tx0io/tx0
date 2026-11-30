//! Indexes for call targets, and the questions about them that the language packs ask.
//!
//! A language pack works out the targets of each call site of a body (see
//! `tx0_go_rules::calls` and `tx0_java_rules::calls`): what the receiver's static type is, and
//! which methods a call on it can reach. Within one body it uses what the body shows, such as
//! the type of an allocation or the closure a value holds. Beyond the body it asks the
//! questions of this module through a [`ProjectContext`], which records each one as a
//! [`DepKey`](crate::DepKey) with a fingerprint of its answer, so that the targets of a body
//! are computed again only when an answer they read changes.
//!
//! The indexes, built from the summaries when first asked for:
//!
//! - **Go packages**: which directory an import path means ([`DepKind::Package`]), what a
//!   directory declares under a name ([`DepKind::Declared`]), the method set of each named
//!   type with the methods promoted through embedded fields ([`DepKind::MethodSet`]), and
//!   for each method name the types whose method set has it ([`DepKind::Implementers`]).
//! - **Created types**: for each type, the files that create a value of it
//!   ([`DepKind::Created`]). In Java that is `new C(...)`. In Go it is what makes a value of a
//!   type exist without a conversion from another value of it: a composite literal, `new`,
//!   `make`, a variable or a field of the type that is not a pointer, and a conversion
//!   `T(x)`. This is the Go analogue of instantiated types: a value of a type can reach an
//!   interface only if one was created. An interface call goes to the methods of types
//!   whose method set covers the interface (class hierarchy analysis over method sets) and
//!   that are created somewhere (rapid type analysis). The key is per type, so creating a
//!   value of `C` in a new place invalidates only call sites that had `C` as a candidate.
//! - **Java functions**: anonymous classes by the type they extend, lambdas by the
//!   functional interface their file states for them or by arity when it states none, and
//!   method references ([`DepKind::Functions`]); and the project types that extend a type
//!   outside the project ([`DepKind::ExternalSubtypes`]).
//!
//! Go types are keyed as `dir|Name`, by the directory of the files that declare them, since
//! package names repeat across a tree; Go summaries write types as `Name` for the file's
//! own package and as `import/path.Name` for others.

use std::collections::{BTreeMap, HashMap, HashSet};

use tx0_fingerprint::StableHasher;
pub use tx0_interproc::{CallTargets, MAX_TARGETS, Targets};

use crate::rule::{DepKey, DepKind, ProjectContext};
use crate::summary::{Family, Member, MemberKind, Summary, TypeKind, flag};
use crate::view::{Project, Resolved, TypeId};

/// Kinds of [`Use`](crate::summary::Use) records that the indexes read. Language packs
/// number their own uses below 100.
pub mod uses {
    /// Go: a value of the type `name` is created, see the [module documentation](super).
    pub const GO_CREATED: u32 = 101;
    /// Go: a call with one argument of `name`, which creates a value of `name` if it is a
    /// type.
    pub const GO_CONVERTED: u32 = 102;
    /// Java: `new name(...)` without a class body, `name` as written without type
    /// arguments, inside the type `ctx`.
    pub const JAVA_NEW: u32 = 111;
    /// Java: an anonymous class extending or implementing `name`, inside the type `ctx`;
    /// the symbol of its anchor is the path of the class as bodies name it.
    pub const JAVA_ANON: u32 = 112;
    /// Java: a method of the anonymous class of the closest [`JAVA_ANON`] before it, by its
    /// name and parameter types as [`crate::calls::java_signature`] writes them.
    pub const JAVA_ANON_METHOD: u32 = 113;
    /// Java: a lambda, `name` its functional interface as written inside the type `ctx`, or
    /// `#n` for a lambda of `n` parameters whose type the file does not state; the symbol of
    /// its anchor is the path of its body.
    pub const JAVA_LAMBDA: u32 = 114;
    /// Java: a method reference, `name` as for [`JAVA_LAMBDA`], with `#` when the file does
    /// not state its type.
    pub const JAVA_METHOD_REF: u32 = 115;
}

/// Whether a dependency kind is answered by this module.
pub(crate) fn is_call_kind(kind: DepKind) -> bool {
    matches!(
        kind,
        DepKind::Package
            | DepKind::Declared
            | DepKind::MethodSet
            | DepKind::Implementers
            | DepKind::Created
            | DepKind::Functions
            | DepKind::ExternalSubtypes
    )
}

/// A Java function signature as the keys of call targets write it: the name and the
/// parameter types without type arguments, array brackets, variable arity dots, the mark of
/// a type parameter or white space, so that the form a lowering takes from the source and
/// the form a summary records agree: `m(List<String>, int...)` becomes `m(List,int)`.
#[must_use]
pub fn java_signature(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut angle = 0u32;
    let mut paren = 0u32;
    for c in path.chars() {
        match c {
            '(' => {
                paren += 1;
                out.push(c);
            }
            ')' => {
                paren = paren.saturating_sub(1);
                out.push(c);
            }
            '<' if paren > 0 => angle += 1,
            '>' if paren > 0 => angle = angle.saturating_sub(1),
            _ if angle > 0 => {}
            '[' | ']' | '\'' if paren > 0 => {}
            '.' if paren > 0 && out.ends_with('.') => {}
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    // `T...` leaves `T.`; a qualified name keeps single dots.
    out.replace(".,", ",").replace(".)", ")")
}

/// A method of a Go method set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoMethod {
    pub name: Box<str>,
    /// The type that declares it, `dir|Name`.
    pub owner: Box<str>,
    /// Whether the owner is an interface, so that the method is chosen at run time.
    pub iface: bool,
    /// Its declaration: file and index in the file's members.
    pub file: u32,
    pub member: u32,
    /// How many embedded fields it is promoted through.
    pub depth: u32,
}

/// What a Go import path means in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GoPackage {
    /// The directory of the package.
    Dir(Box<str>),
    /// No directory of the project: a package outside it.
    External,
    /// Several directories could be meant.
    Ambiguous,
}

/// A Go type as a summary writes it, resolved.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GoType {
    /// A named type of the project, `dir|Name`.
    Named(Box<str>),
    /// A type outside the project: import path and name.
    External(Box<str>, Box<str>),
}

/// An anonymous Java class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anon {
    pub file: u32,
    /// The path of the class as body keys name it, as `A.m(int).1`.
    pub path: Box<str>,
    /// Its methods, see [`java_signature`].
    pub methods: Vec<Box<str>>,
}

/// The lambdas, anonymous classes and method references for one Java key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Functions {
    pub anon: Vec<Anon>,
    /// File and body path of each lambda.
    pub lambdas: Vec<(u32, Box<str>)>,
    /// Files with method references for the key.
    pub refs: Vec<u32>,
}

/// The indexes of the module documentation.
#[derive(Debug, Default)]
pub struct Index {
    // Go.
    dirs: BTreeMap<Box<str>, Vec<u32>>,
    by_last: HashMap<Box<str>, Vec<Box<str>>>,
    go_types: HashMap<Box<str>, Vec<TypeId>>,
    /// Top-level functions and variables by `dir|Name`, and methods by `dir|Type.Name`.
    go_funcs: HashMap<Box<str>, Vec<(u32, u32)>>,
    /// Methods declared with a receiver, by `dir|Type`.
    go_methods: HashMap<Box<str>, Vec<(u32, u32)>>,
    method_sets: HashMap<Box<str>, Vec<GoMethod>>,
    implementers: HashMap<Box<str>, Vec<Box<str>>>,
    // Both.
    created: HashMap<Box<str>, Vec<u32>>,
    // Java.
    functions: HashMap<Box<str>, Functions>,
    external_subtypes: HashMap<Box<str>, Vec<TypeId>>,
}

/// Go predeclared types, which are not names of a package.
const GO_PREDECLARED: &[&str] = &[
    "bool",
    "byte",
    "complex64",
    "complex128",
    "error",
    "float32",
    "float64",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "rune",
    "string",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
    "any",
    "comparable",
];

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// A type as a Go summary writes it, without pointers and type arguments.
fn go_base(written: &str) -> &str {
    let w = written.trim_start_matches(['*', '&']).trim();
    w.split('[').next().unwrap_or(w)
}

impl Index {
    fn build(project: &Project) -> Self {
        let mut index = Self::default();
        match project.family() {
            Family::Go => index.build_go(project),
            Family::Java => index.build_java(project),
            _ => {}
        }
        index
    }

    fn build_go(&mut self, project: &Project) {
        for (file, f) in (0u32..).zip(project.files()) {
            let dir: Box<str> = dir_of(&f.path).into();
            self.dirs.entry(dir.clone()).or_default().push(file);
            let s = &f.summary;
            for decl in 0..u32::try_from(s.types.len()).unwrap_or(0) {
                let name = s.str(s.types[decl as usize].name);
                self.go_types.entry(format!("{dir}|{name}").into()).or_default().push(TypeId { file, decl });
            }
            for (i, m) in (s.top.0..).zip(s.top_members()) {
                let name = s.str(m.name);
                self.go_funcs.entry(format!("{dir}|{name}").into()).or_default().push((file, i));
                if m.kind == MemberKind::Method
                    && let Some((ty, _)) = name.split_once('.')
                {
                    self.go_methods.entry(format!("{dir}|{ty}").into()).or_default().push((file, i));
                }
            }
        }
        for dir in self.dirs.keys() {
            let last = dir.rsplit('/').next().unwrap_or(dir);
            self.by_last.entry(last.into()).or_default().push(dir.clone());
        }
        let keys: Vec<Box<str>> = self.go_types.keys().cloned().collect();
        let mut sets = HashMap::with_capacity(keys.len());
        for key in &keys {
            let mut seen = HashSet::new();
            let set = self.compute_method_set(project, key, 0, &mut seen);
            sets.insert(key.clone(), set);
        }
        self.method_sets = sets;
        let mut implementers: HashMap<Box<str>, Vec<Box<str>>> = HashMap::new();
        for (key, set) in &self.method_sets {
            if self.go_kind(project, key) == Some(TypeKind::Interface) {
                continue;
            }
            for m in set {
                implementers.entry(m.name.clone()).or_default().push(key.clone());
            }
        }
        for list in implementers.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        self.implementers = implementers;
        let mut created: HashMap<Box<str>, Vec<u32>> = HashMap::new();
        for (file, f) in (0u32..).zip(project.files()) {
            let dir = dir_of(&f.path);
            let s = &f.summary;
            for u in &s.uses {
                if u.kind != uses::GO_CREATED && u.kind != uses::GO_CONVERTED {
                    continue;
                }
                if let Some(GoType::Named(key)) = self.go_resolve(dir, s.str(u.name)) {
                    created.entry(key).or_default().push(file);
                }
            }
        }
        for list in created.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        self.created = created;
    }

    fn go_kind(&self, project: &Project, key: &str) -> Option<TypeKind> {
        match self.go_types.get(key).map(Vec::as_slice) {
            Some([t]) => Some(project.decl(*t).1.kind),
            _ => None,
        }
    }

    /// What an import path means, see [`GoPackage`]. A directory means the path if it ends
    /// with it, as with a module checked out under its path or a `staging` tree; failing
    /// that, if the path ends with the directory, as with a module path before the
    /// directories of the repository, where the longest such directory wins.
    #[must_use]
    pub fn go_package(&self, path: &str) -> GoPackage {
        let last = path.rsplit('/').next().unwrap_or(path);
        let mut found: Option<&str> = None;
        if let Some(dirs) = self.by_last.get(last) {
            for d in dirs {
                if &**d == path || d.ends_with(&format!("/{path}")) {
                    if found.is_some() {
                        return GoPackage::Ambiguous;
                    }
                    found = Some(d);
                }
            }
        }
        if let Some(d) = found {
            return GoPackage::Dir(d.into());
        }
        let segments: Vec<&str> = path.split('/').collect();
        for i in 1..segments.len() {
            let suffix = segments[i..].join("/");
            if self.dirs.contains_key(suffix.as_str()) {
                return GoPackage::Dir(suffix.into());
            }
        }
        GoPackage::External
    }

    /// A type as the summary of a file in `dir` writes it.
    fn go_resolve(&self, dir: &str, written: &str) -> Option<GoType> {
        let base = go_base(written);
        if base.is_empty() || base.contains(['(', ' ', '{']) {
            return None;
        }
        match base.rsplit_once('.') {
            None => {
                if GO_PREDECLARED.contains(&base) {
                    return None;
                }
                let key = format!("{dir}|{base}");
                self.go_types.contains_key(key.as_str()).then(|| GoType::Named(key.into()))
            }
            Some((path, name)) => match self.go_package(path) {
                GoPackage::Dir(d) => {
                    let key = format!("{d}|{name}");
                    self.go_types.contains_key(key.as_str()).then(|| GoType::Named(key.into()))
                }
                GoPackage::External => Some(GoType::External(path.into(), name.into())),
                GoPackage::Ambiguous => None,
            },
        }
    }

    fn compute_method_set(
        &self,
        project: &Project,
        key: &str,
        depth: u32,
        seen: &mut HashSet<Box<str>>,
    ) -> Vec<GoMethod> {
        let mut out: Vec<GoMethod> = Vec::new();
        // `seen` holds the path down here, aliases included, which do not count as depth.
        if depth > 8 || seen.len() >= 64 || !seen.insert(key.into()) {
            return out;
        }
        let Some([t]) = self.go_types.get(key).map(Vec::as_slice) else { return out };
        let dir = key.split('|').next().unwrap_or("");
        let (s, decl) = project.decl(*t);
        let iface = decl.kind == TypeKind::Interface;
        if decl.kind != TypeKind::Alias {
            for (i, m) in (decl.members.0..).zip(s.members_of(decl)) {
                if m.kind == MemberKind::Method {
                    out.push(GoMethod {
                        name: s.str(m.name).into(),
                        owner: key.into(),
                        iface,
                        file: t.file,
                        member: i,
                        depth,
                    });
                }
            }
            for &(file, member) in self.go_methods.get(key).map_or(&[][..], Vec::as_slice) {
                let ms = project.summary(file);
                let full = ms.str(ms.members[member as usize].name);
                let name = full.split_once('.').map_or(full, |(_, n)| n);
                if !out.iter().any(|m| &*m.name == name) {
                    out.push(GoMethod {
                        name: name.into(),
                        owner: key.into(),
                        iface: false,
                        file,
                        member,
                        depth,
                    });
                }
            }
        }
        // Embedded fields, and the type an alias names: their methods are promoted unless a
        // method of the same name is closer.
        for m in s.members_of(decl) {
            if m.kind != MemberKind::Field || m.flags & flag::IMPLICIT == 0 {
                continue;
            }
            let Some(GoType::Named(inner)) = self.go_resolve(dir, s.str(m.ty)) else { continue };
            let step = u32::from(decl.kind != TypeKind::Alias);
            for mut p in self.compute_method_set(project, &inner, depth + step, seen) {
                if !out.iter().any(|m| m.name == p.name) {
                    if decl.kind == TypeKind::Alias {
                        p.depth = depth;
                    }
                    out.push(p);
                }
            }
        }
        seen.remove(key);
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    fn build_java(&mut self, project: &Project) {
        let mut created: HashMap<Box<str>, Vec<u32>> = HashMap::new();
        let mut functions: HashMap<Box<str>, Functions> = HashMap::new();
        for (file, f) in (0u32..).zip(project.files()) {
            let s = &f.summary;
            let key_of = |ctx: u32, written: &str| -> Box<str> {
                match project.resolve(file, ctx, written) {
                    Resolved::Type(t) => project.qualified(t).into(),
                    Resolved::External(q) => q,
                    Resolved::Unknown => format!("?{}", written.rsplit('.').next().unwrap_or(written)).into(),
                }
            };
            let mut last_anon: Option<(Box<str>, usize)> = None;
            for u in &s.uses {
                let name = s.str(u.name);
                match u.kind {
                    uses::JAVA_NEW => created.entry(key_of(u.ctx, name)).or_default().push(file),
                    uses::JAVA_ANON => {
                        let key = key_of(u.ctx, name);
                        let path = s.anchor(u.anchor).map_or("", |a| s.str(a.symbol));
                        let entry = functions.entry(key.clone()).or_default();
                        entry.anon.push(Anon { file, path: path.into(), methods: Vec::new() });
                        last_anon = Some((key, entry.anon.len() - 1));
                    }
                    uses::JAVA_ANON_METHOD => {
                        if let Some((key, i)) = &last_anon
                            && let Some(a) = functions.get_mut(key).and_then(|e| e.anon.get_mut(*i))
                        {
                            a.methods.push(name.into());
                        }
                    }
                    uses::JAVA_LAMBDA => {
                        let key = if name.starts_with('#') { name.into() } else { key_of(u.ctx, name) };
                        let path = s.anchor(u.anchor).map_or("", |a| s.str(a.symbol));
                        functions.entry(key).or_default().lambdas.push((file, path.into()));
                    }
                    uses::JAVA_METHOD_REF => {
                        let key = if name == "#" { "#".into() } else { key_of(u.ctx, name) };
                        functions.entry(key).or_default().refs.push(file);
                    }
                    _ => {}
                }
            }
        }
        for list in created.values_mut() {
            list.sort_unstable();
            list.dedup();
        }
        for f in functions.values_mut() {
            f.refs.sort_unstable();
            f.refs.dedup();
        }
        let mut external: HashMap<Box<str>, Vec<TypeId>> = HashMap::new();
        for (file, f) in (0u32..).zip(project.files()) {
            for decl in 0..u32::try_from(f.summary.types.len()).unwrap_or(0) {
                let t = TypeId { file, decl };
                for s in project.supertypes(t) {
                    if let Resolved::External(q) = s {
                        external.entry(q.clone()).or_default().push(t);
                    }
                }
            }
        }
        self.created = created;
        self.functions = functions;
        self.external_subtypes = external;
    }
}

impl Project {
    pub(crate) fn call_index(&self) -> &Index {
        self.calls.get_or_init(|| self.once(|| Index::build(self)))
    }
}

fn hash_member(h: &mut StableHasher, s: &Summary, m: &Member) {
    h.write(s.str(m.name));
    h.write(&(m.kind as u32));
    h.write(&m.flags);
    h.write(s.str(m.ty));
    h.write(s.str(m.generic));
    let params = s.params_of(m);
    h.write(&params.len());
    for p in params {
        h.write(s.str(*p));
    }
}

/// The fingerprint of the answer to a dependency of this module.
pub(crate) fn print(project: &Project, dep: &DepKey, h: &mut StableHasher) {
    let index = project.call_index();
    let name = &*dep.name;
    match dep.kind {
        DepKind::Package => match index.go_package(name) {
            GoPackage::Dir(d) => {
                h.write(&1u8);
                h.write(&*d);
            }
            GoPackage::External => h.write(&2u8),
            GoPackage::Ambiguous => h.write(&3u8),
        },
        DepKind::Declared => {
            let types = index.go_types.get(name).map_or(&[][..], Vec::as_slice);
            h.write(&types.len());
            for t in types {
                h.write(&**project.path(t.file));
                h.write(&project.summary(t.file).type_print(t.decl));
            }
            let funcs = index.go_funcs.get(name).map_or(&[][..], Vec::as_slice);
            h.write(&funcs.len());
            for &(file, member) in funcs {
                let s = project.summary(file);
                h.write(&**project.path(file));
                hash_member(h, s, &s.members[member as usize]);
            }
        }
        DepKind::MethodSet => {
            let set = index.method_sets.get(name).map_or(&[][..], Vec::as_slice);
            h.write(&set.len());
            for m in set {
                h.write(&*m.name);
                h.write(&*m.owner);
                h.write(&m.iface);
                h.write(&m.depth);
                let s = project.summary(m.file);
                hash_member(h, s, &s.members[m.member as usize]);
            }
        }
        DepKind::Implementers => {
            let list = index.implementers.get(name).map_or(&[][..], Vec::as_slice);
            h.write(&list.len());
            for k in list {
                h.write(&**k);
            }
        }
        DepKind::Created => {
            let mut files: Vec<&str> = Vec::new();
            for key in created_keys(project, name) {
                for &f in index.created.get(key.as_str()).map_or(&[][..], Vec::as_slice) {
                    files.push(project.path(f));
                }
            }
            files.sort_unstable();
            files.dedup();
            h.write(&files.len());
            for f in files {
                h.write(f);
            }
        }
        DepKind::Functions => match index.functions.get(name) {
            None => h.write(&0u8),
            Some(f) => {
                h.write(&f.anon.len());
                for a in &f.anon {
                    h.write(&**project.path(a.file));
                    h.write(&*a.path);
                    h.write(&a.methods.len());
                    for m in &a.methods {
                        h.write(&**m);
                    }
                }
                h.write(&f.lambdas.len());
                for (file, path) in &f.lambdas {
                    h.write(&**project.path(*file));
                    h.write(&**path);
                }
                h.write(&f.refs.len());
                for file in &f.refs {
                    h.write(&**project.path(*file));
                }
            }
        },
        DepKind::ExternalSubtypes => {
            let list = index.external_subtypes.get(name).map_or(&[][..], Vec::as_slice);
            h.write(&list.len());
            for t in list {
                h.write(&**project.path(t.file));
                h.write(&t.decl);
            }
        }
        _ => {}
    }
}

/// The keys under which creations of a type are indexed: the key itself and, for Java,
/// the simple name of creations whose type name did not resolve.
fn created_keys(project: &Project, key: &str) -> Vec<String> {
    let mut keys = vec![key.to_owned()];
    if project.family() == Family::Java && !key.starts_with('?') {
        let simple = key.rsplit(['.', '$']).next().unwrap_or(key);
        keys.push(format!("?{simple}"));
    }
    keys
}

impl<'a> ProjectContext<'a> {
    fn record_call(&mut self, kind: DepKind, name: &str) {
        let file = self.file();
        self.record(kind, file, 0, name);
    }

    /// What a Go import path means.
    pub fn go_package(&mut self, path: &str) -> GoPackage {
        self.record_call(DepKind::Package, path);
        self.view().call_index().go_package(path)
    }

    /// A type as the Go summary of a file in `dir` writes it, resolved: `Name` in `dir`, or
    /// `import/path.Name`. `None` for a predeclared type, a name no package declares, or an
    /// import path that could mean several directories.
    pub fn go_resolve(&mut self, dir: &str, written: &str) -> Option<GoType> {
        let base = go_base(written);
        match base.rsplit_once('.') {
            None => {
                if GO_PREDECLARED.contains(&base) {
                    return None;
                }
                self.record_call(DepKind::Declared, &format!("{dir}|{base}"));
            }
            Some((path, name)) => {
                if let GoPackage::Dir(d) = self.go_package(path) {
                    self.record_call(DepKind::Declared, &format!("{d}|{name}"));
                }
            }
        }
        self.view().call_index().go_resolve(dir, written)
    }

    /// The type declared as `dir|Name`, if exactly one is.
    pub fn go_type(&mut self, key: &str) -> Option<(&'a Summary, TypeId)> {
        self.record_call(DepKind::Declared, key);
        let view = self.view();
        match view.call_index().go_types.get(key).map(Vec::as_slice) {
            Some([t]) => Some((view.summary(t.file), *t)),
            _ => None,
        }
    }

    /// The top-level function or variable declared as `dir|Name`, if exactly one is, and no
    /// type of that name: file and member index.
    pub fn go_func(&mut self, key: &str) -> Option<(u32, u32)> {
        self.record_call(DepKind::Declared, key);
        let index = self.view().call_index();
        if index.go_types.contains_key(key) {
            return None;
        }
        match index.go_funcs.get(key).map(Vec::as_slice) {
            Some([one]) => Some(*one),
            _ => None,
        }
    }

    /// Whether `dir|Name` is a type of the project.
    pub fn go_is_type(&mut self, key: &str) -> bool {
        self.record_call(DepKind::Declared, key);
        self.view().call_index().go_types.contains_key(key)
    }

    /// The method set of the Go type `dir|Name`, sorted by name: its own methods and those
    /// promoted through embedded fields of the project.
    pub fn go_method_set(&mut self, key: &str) -> &'a [GoMethod] {
        self.record_call(DepKind::MethodSet, key);
        self.view().call_index().method_sets.get(key).map_or(&[], Vec::as_slice)
    }

    /// The Go types that are not interfaces and whose method set has `method`, sorted.
    pub fn go_implementers(&mut self, method: &str) -> &'a [Box<str>] {
        self.record_call(DepKind::Implementers, method);
        self.view().call_index().implementers.get(method).map_or(&[], Vec::as_slice)
    }

    /// Whether some file creates a value of the type: `dir|Name` for Go, a qualified name
    /// for Java.
    pub fn created(&mut self, key: &str) -> bool {
        self.record_call(DepKind::Created, key);
        let view = self.view();
        let index = view.call_index();
        created_keys(view, key).iter().any(|k| index.created.get(k.as_str()).is_some_and(|l| !l.is_empty()))
    }

    /// The anonymous classes, lambdas and method references of a Java key: a qualified type
    /// name, `#n` for lambdas of `n` parameters whose type their file does not state, or `#`
    /// for such method references.
    pub fn java_functions(&mut self, key: &str) -> Option<&'a Functions> {
        self.record_call(DepKind::Functions, key);
        self.view().call_index().functions.get(key)
    }

    /// The Java types of the project that name a type outside it as a direct supertype.
    pub fn java_external_subtypes(&mut self, qualified: &str) -> &'a [TypeId] {
        self.record_call(DepKind::ExternalSubtypes, qualified);
        self.view().call_index().external_subtypes.get(qualified).map_or(&[], Vec::as_slice)
    }

    /// The number of Go types whose method set has `method`, without recording it: for
    /// choices that do not change an answer, only which questions lead to it.
    #[must_use]
    pub fn go_implementers_count(&self, method: &str) -> usize {
        self.view().call_index().implementers.get(method).map_or(0, Vec::len)
    }

    /// The summary of any file, without recording a dependency: for reading a declaration
    /// that an answer of this module, which is recorded, points to.
    #[must_use]
    pub fn summary_unrecorded(&self, file: u32) -> &'a Summary {
        self.view().summary(file)
    }
}

#[cfg(test)]
mod tests {
    use super::java_signature;

    #[test]
    fn java_signatures_agree_between_source_and_summary() {
        assert_eq!(java_signature("A.m(List<String>,int...)"), "A.m(List,int)");
        assert_eq!(java_signature("A.m(List,int[])"), "A.m(List,int)");
        assert_eq!(java_signature("m(Map.Entry<K, V>[], 'T)"), "m(Map.Entry,T)");
        assert_eq!(java_signature("A.m(Shape,List<String>).lambda1"), "A.m(Shape,List).lambda1");
        assert_eq!(java_signature("A.m(java.util.List<? extends B>).1.run()"), "A.m(java.util.List).1.run()");
    }
}
