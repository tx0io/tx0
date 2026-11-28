//! Types of Java code across files.
//!
//! [`Java`] answers type questions for a rule of the second phase: what a type name as
//! written means (a declaration of the project, a type of the JDK [model](jdk), or a name
//! outside both), the supertypes of a type with its type arguments substituted, subtype
//! queries, the members a type declares or inherits, overload resolution by arity and
//! assignability, and the types of the [expressions](crate::summary::Expr) a file records.
//!
//! Generics are tracked as far as erasure-level precision needs: a type keeps its type
//! arguments, and the members of a parameterized type have its arguments substituted for
//! its parameters, through every supertype. Type variables that nothing binds stay
//! [`JType::Var`], wildcards read as their upper bound, and inference of generic method
//! calls is not attempted: what such a call returns is unknown unless its type does not
//! depend on the method's own type parameters.
//!
//! Every question about the project goes through the [`ProjectContext`], which records it
//! as a dependency of the file being checked; the JDK model is part of the tool and needs
//! no record. An answer that depends on something unknown, such as a supertype outside the
//! project and the model or a class whose members a tool generates, is unknown, never a
//! guess.

pub mod jdk;
pub mod written;

use std::collections::HashMap;

use crate::rule::ProjectContext;
use crate::summary::{ExprKind, MemberKind, NONE, SuperKind, TypeKind, flag};
use crate::view::{Resolved, TypeId};
use jdk::Jdk;
use written::{Prim, Written};

/// A class or interface.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClassRef {
    /// A declaration of the project.
    Project(TypeId),
    /// A type of the JDK model, by index.
    Jdk(u32),
    /// A type known only by its qualified name.
    External(Box<str>),
}

/// A static type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JType {
    Prim(Prim),
    /// A class or interface with its type arguments; none for a raw type or a diamond.
    Class(ClassRef, Vec<JType>),
    Array(Box<JType>),
    /// A type variable that nothing binds here.
    Var(Box<str>),
    /// The type of `null`.
    Null,
    Unknown,
}

impl JType {
    #[must_use]
    pub fn class(&self) -> Option<&ClassRef> {
        match self {
            Self::Class(c, _) => Some(c),
            _ => None,
        }
    }

    #[must_use]
    pub fn args(&self) -> &[JType] {
        match self {
            Self::Class(_, a) => a,
            _ => &[],
        }
    }

    /// Whether the type is known: not unknown and not an unbound type variable.
    #[must_use]
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown | Self::Var(_))
    }
}

/// A method or constructor of a type, with the receiver's type arguments substituted.
/// Parameter types are erased where they depend on type variables nothing binds.
#[derive(Clone, Debug)]
pub struct Method {
    pub owner: ClassRef,
    pub name: Box<str>,
    pub kind: MemberKind,
    /// Flags of the declaration, see [`flag`].
    pub flags: u32,
    pub params: Vec<JType>,
    pub ret: JType,
    /// For a member of the project, its type and its index in the summary's members.
    pub member: Option<(TypeId, u32)>,
}

impl Method {
    #[must_use]
    pub fn is_varargs(&self) -> bool {
        self.flags & flag::VARARGS != 0
    }
}

/// A field of a type, with the receiver's type arguments substituted.
#[derive(Clone, Debug)]
pub struct Field {
    pub owner: ClassRef,
    pub ty: JType,
    pub flags: u32,
    pub member: Option<(TypeId, u32)>,
}

/// The answer to a lookup that may not be decidable.
#[derive(Clone, Debug)]
pub enum Lookup<T> {
    Found(T),
    /// Certainly not there.
    Absent,
    /// Some type on the way is not known.
    Unknown,
}

/// Where the names of a written type resolve.
#[derive(Clone, Copy, Debug)]
enum Scope {
    /// In a file of the project, inside its type `ctx` (or at the top with [`NONE`]).
    Project { file: u32, ctx: u32 },
    /// In the JDK model, where names are qualified.
    Jdk,
}

/// Type variables and what they stand for.
type Env = Vec<(Box<str>, JType)>;

/// A member as either source declares it, before its types are lowered.
struct RawMember<'s> {
    name: &'s str,
    kind: MemberKind,
    flags: u32,
    params: Vec<Written>,
    ty: Written,
    /// Type parameters of a generic method.
    tparams: Vec<Box<str>>,
    member: Option<(TypeId, u32)>,
}

/// How deep expressions and hierarchies are followed.
const DEPTH: u32 = 48;
/// How many types a walk of a hierarchy visits at most.
const WALK: usize = 256;

/// See the [module documentation](self).
pub struct Java<'c, 'a> {
    cx: &'c mut ProjectContext<'a>,
    jdk: &'static Jdk,
    memo: HashMap<u32, JType>,
    /// Supertypes already worked out, see [`Java::supertypes`].
    supers: HashMap<JType, Option<Vec<JType>>>,
    depth: u32,
}

impl std::fmt::Debug for Java<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Java").field("path", &self.cx.path()).finish_non_exhaustive()
    }
}

fn object() -> JType {
    JType::Class(ClassRef::Jdk(Jdk::get().find("java.lang.Object").unwrap_or(0)), Vec::new())
}

impl<'a> ProjectContext<'a> {
    /// The types of Java code, see [`Java`].
    pub fn java(&mut self) -> Java<'_, 'a> {
        Java { cx: self, jdk: Jdk::get(), memo: HashMap::new(), supers: HashMap::new(), depth: 0 }
    }
}

impl<'a> Java<'_, 'a> {
    /// The context the questions are recorded in.
    pub fn cx(&mut self) -> &mut ProjectContext<'a> {
        self.cx
    }

    #[must_use]
    pub fn jdk(&self) -> &'static Jdk {
        self.jdk
    }

    /// The class of the model with this qualified name, or a project class of that name if
    /// the model has none.
    pub fn named(&mut self, qualified: &str) -> Option<ClassRef> {
        if let Some(i) = self.jdk.find(qualified) {
            return Some(ClassRef::Jdk(i));
        }
        match self.cx.view().types_named(qualified).as_slice() {
            [one] => Some(ClassRef::Project(*one)),
            _ => None,
        }
    }

    /// The qualified name of a class.
    pub fn qualified(&mut self, c: &ClassRef) -> String {
        match c {
            ClassRef::Project(t) => self.cx.qualified(*t).to_owned(),
            ClassRef::Jdk(i) => self.jdk.ty(*i).name.to_string(),
            ClassRef::External(q) => q.to_string(),
        }
    }

    /// Whether a class is the one with this qualified name.
    pub fn is(&mut self, c: &ClassRef, qualified: &str) -> bool {
        match c {
            ClassRef::Jdk(i) => &*self.jdk.ty(*i).name == qualified,
            ClassRef::External(q) => &**q == qualified,
            ClassRef::Project(t) => self.cx.qualified(*t) == qualified,
        }
    }

    /// The simple name of a class.
    pub fn simple_name(&mut self, c: &ClassRef) -> String {
        let q = self.qualified(c);
        q.rsplit('.').next().unwrap_or(&q).to_owned()
    }

    /// The kind and flags of a class, if it is known.
    pub fn kind(&mut self, c: &ClassRef) -> Option<(TypeKind, u32)> {
        match c {
            ClassRef::Project(t) => {
                let (_, d) = self.cx.decl(*t);
                Some((d.kind, d.flags))
            }
            ClassRef::Jdk(i) => {
                let t = self.jdk.ty(*i);
                Some((t.kind, t.flags))
            }
            ClassRef::External(_) => None,
        }
    }

    /// Whether no class can extend `c`: it is final, an enum or a record.
    pub fn is_final(&mut self, c: &ClassRef) -> bool {
        self.kind(c).is_some_and(|(k, f)| {
            matches!(k, TypeKind::Enum | TypeKind::Record) || (k == TypeKind::Class && f & flag::FINAL != 0)
        })
    }

    pub fn is_interface(&mut self, c: &ClassRef) -> bool {
        self.kind(c).is_some_and(|(k, _)| matches!(k, TypeKind::Interface | TypeKind::Annotation))
    }

    /// A type as written in the file `file` inside its type `ctx`, such as the declared
    /// type of a member as a summary records it.
    pub fn written(&mut self, file: u32, ctx: u32, text: &str) -> JType {
        let Some(w) = Written::parse(text, &|_| false) else { return JType::Unknown };
        self.lower(&w, Scope::Project { file, ctx }, &Vec::new(), false)
    }

    /// The type of a type declaration of the project as seen from inside it, with its type
    /// parameters as variables.
    pub fn own(&mut self, t: TypeId) -> JType {
        let (summary, decl) = self.cx.decl(t);
        let args = summary.tparams_of(decl).map(|p| JType::Var(p.into())).collect();
        JType::Class(self.declared(t), args)
    }

    /// The class itself, with a declaration of the project that the JDK model also declares
    /// replaced by the class of the model.
    #[must_use]
    pub fn canonical(&self, c: &ClassRef) -> ClassRef {
        match c {
            ClassRef::Project(t) => self.declared(*t),
            other => other.clone(),
        }
    }

    fn lower(&mut self, w: &Written, scope: Scope, env: &Env, erase: bool) -> JType {
        match w {
            Written::Prim(p) => JType::Prim(*p),
            Written::Var(n) => match env.iter().find(|(k, _)| k == n) {
                Some((_, t)) => t.clone(),
                None if erase => object(),
                None => JType::Var(n.clone()),
            },
            Written::Array(e) => JType::Array(Box::new(self.lower(e, scope, env, erase))),
            Written::Wildcard(Some(b)) => self.lower(b, scope, env, erase),
            Written::Wildcard(None) => {
                if erase {
                    object()
                } else {
                    JType::Unknown
                }
            }
            Written::Named(name, args) => {
                let Some(c) = self.class_named(name, scope) else { return JType::Unknown };
                let args = args.iter().map(|a| self.lower(a, scope, env, erase)).collect();
                JType::Class(c, args)
            }
        }
    }

    /// A declaration of the project a name resolves to. A tree that holds the sources of the
    /// JDK itself declares the types of the model again; the model stands for them, so that a
    /// type is one class wherever it is named from.
    fn declared(&self, t: TypeId) -> ClassRef {
        let q = self.cx.view().qualified(t);
        if q.starts_with("java.")
            && let Some(i) = self.jdk.find(q)
        {
            return ClassRef::Jdk(i);
        }
        ClassRef::Project(t)
    }

    fn class_named(&mut self, name: &str, scope: Scope) -> Option<ClassRef> {
        match scope {
            Scope::Jdk => {
                Some(self.jdk.find(name).map_or_else(|| ClassRef::External(name.into()), ClassRef::Jdk))
            }
            Scope::Project { file, ctx } => match self.cx.resolve_in(file, ctx, name) {
                Resolved::Type(t) => Some(self.declared(t)),
                Resolved::External(q) => {
                    Some(self.jdk.find(&q).map_or_else(|| ClassRef::External(q), ClassRef::Jdk))
                }
                Resolved::Unknown => self.fallback(file, name),
            },
        }
    }

    /// A name the project view leaves unknown that a package of the model imported on
    /// demand, or `java.lang`, declares, while no type of the project could mean it.
    fn fallback(&mut self, file: u32, name: &str) -> Option<ClassRef> {
        let (first, rest) = name.split_once('.').map_or((name, None), |(f, r)| (f, Some(r)));
        if !first.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let summary = self.cx.summary_in(file);
        let package = summary.str(summary.module);
        let mut packages = vec!["java.lang".to_owned()];
        for i in &summary.imports {
            if i.flags & flag::ON_DEMAND != 0 && i.flags & flag::IMPORT_STATIC == 0 {
                packages.push(summary.str(i.module).to_owned());
            }
        }
        let view = self.cx.view();
        let own = if package.is_empty() { first.to_owned() } else { format!("{package}.{first}") };
        if !view.types_named(&own).is_empty() {
            return None;
        }
        let mut found = None;
        for p in &packages {
            let q = format!("{p}.{first}");
            let model = self.jdk.find(&q);
            if model.is_none() && !view.types_named(&q).is_empty() {
                return None;
            }
            if let Some(i) = model {
                if found.is_some_and(|f| f != i) {
                    return None;
                }
                found = Some(i);
            }
        }
        let base = found?;
        match rest {
            None => Some(ClassRef::Jdk(base)),
            Some(r) => self.jdk.find(&format!("{}.{r}", self.jdk.ty(base).name)).map(ClassRef::Jdk),
        }
    }

    /// The members of a class as declared that `want` accepts by name and kind, with the type
    /// parameters of the class.
    fn raw_members(
        &mut self,
        c: &ClassRef,
        want: &dyn Fn(&str, MemberKind) -> bool,
    ) -> Option<(Vec<RawMember<'a>>, Vec<Box<str>>, Scope)> {
        match c {
            ClassRef::Project(t) => {
                let (summary, decl) = self.cx.decl(*t);
                if decl.flags & flag::GENERATED_MEMBERS != 0 {
                    return None;
                }
                let tparams: Vec<Box<str>> = summary.tparams_of(decl).map(Into::into).collect();
                let none = |_: &str| false;
                let start = decl.members.0;
                let members = (start..)
                    .zip(summary.members_of(decl))
                    .filter(|(_, m)| want(summary.str(m.name), m.kind))
                    .map(|(i, m)| {
                        let text = if summary.str(m.generic).is_empty() { m.ty } else { m.generic };
                        RawMember {
                            name: summary.str(m.name),
                            kind: m.kind,
                            flags: m.flags,
                            params: summary
                                .params_of(m)
                                .iter()
                                .map(|p| {
                                    Written::parse(summary.str(*p), &none).unwrap_or(Written::Wildcard(None))
                                })
                                .collect(),
                            ty: Written::parse(summary.str(text), &none).unwrap_or(Written::Wildcard(None)),
                            tparams: Vec::new(),
                            member: Some((*t, i)),
                        }
                    })
                    .collect();
                Some((members, tparams, Scope::Project { file: t.file, ctx: t.decl }))
            }
            ClassRef::Jdk(i) => {
                let t = self.jdk.ty(*i);
                let members = t
                    .members
                    .iter()
                    .filter(|m| want(&m.name, m.kind))
                    .map(|m| RawMember {
                        name: &m.name,
                        kind: m.kind,
                        flags: m.flags,
                        params: m.params.clone(),
                        ty: m.ty.clone(),
                        tparams: m.tparams.clone(),
                        member: None,
                    })
                    .collect();
                Some((members, t.tparams.clone(), Scope::Jdk))
            }
            ClassRef::External(_) => None,
        }
    }

    fn env(tparams: &[Box<str>], args: &[JType]) -> Env {
        if tparams.len() == args.len() {
            tparams.iter().cloned().zip(args.iter().cloned()).collect()
        } else {
            Vec::new()
        }
    }

    /// The direct supertypes of a type, superclass first, with its type arguments
    /// substituted, including the implicit ones: `Object`, `Enum<E>` for an enum, `Record`
    /// for a record. `None` if any of them is unknown.
    pub fn supertypes(&mut self, t: &JType) -> Option<Vec<JType>> {
        if let Some(known) = self.supers.get(t) {
            return known.clone();
        }
        let found = self.supertypes_uncached(t);
        self.supers.insert(t.clone(), found.clone());
        found
    }

    fn supertypes_uncached(&mut self, t: &JType) -> Option<Vec<JType>> {
        let JType::Class(c, args) = t else { return None };
        match c {
            ClassRef::Project(id) => {
                let (summary, decl) = self.cx.decl(*id);
                if summary.has(flag::INCOMPLETE) {
                    return None;
                }
                let tparams: Vec<Box<str>> = summary.tparams_of(decl).map(Into::into).collect();
                let env = Self::env(&tparams, args);
                let kind = decl.kind;
                let outer = decl.outer;
                let written: Vec<(SuperKind, &str, &str)> = summary
                    .supers_of(decl)
                    .iter()
                    .map(|s| (s.kind, summary.str(s.name), summary.str(s.generic)))
                    .collect();
                let resolved = self.cx.supertypes(*id).to_vec();
                let scope = Scope::Project { file: id.file, ctx: outer };
                let mut out = Vec::new();
                let mut has_class = false;
                for ((kind, name, generic), r) in written.iter().zip(&resolved) {
                    let cref = match r {
                        Resolved::Type(t) => self.declared(*t),
                        Resolved::External(q) => {
                            self.jdk.find(q).map_or_else(|| ClassRef::External(q.clone()), ClassRef::Jdk)
                        }
                        Resolved::Unknown => self.fallback(id.file, name)?,
                    };
                    if let ClassRef::External(_) = cref {
                        return None;
                    }
                    let args = match Written::parse(generic, &|_| false) {
                        Some(Written::Named(_, a)) => {
                            a.iter().map(|a| self.lower(a, scope, &env, false)).collect()
                        }
                        _ => Vec::new(),
                    };
                    has_class |= *kind == SuperKind::Extends;
                    let ty = JType::Class(cref, args);
                    if *kind == SuperKind::Extends {
                        out.insert(0, ty);
                    } else {
                        out.push(ty);
                    }
                }
                match kind {
                    TypeKind::Enum => {
                        let e = self.jdk.find("java.lang.Enum")?;
                        out.insert(
                            0,
                            JType::Class(ClassRef::Jdk(e), vec![JType::Class(c.clone(), Vec::new())]),
                        );
                    }
                    TypeKind::Record => {
                        let r = self.jdk.find("java.lang.Record")?;
                        out.insert(0, JType::Class(ClassRef::Jdk(r), Vec::new()));
                    }
                    _ if !has_class => out.insert(0, object()),
                    _ => {}
                }
                Some(out)
            }
            ClassRef::Jdk(i) => {
                let jt = self.jdk.ty(*i);
                if &*jt.name == "java.lang.Object" {
                    return Some(Vec::new());
                }
                let env = Self::env(&jt.tparams, args);
                let mut out: Vec<JType> =
                    jt.supers.iter().map(|s| self.lower(s, Scope::Jdk, &env, false)).collect();
                let first_is_class = out
                    .first()
                    .and_then(JType::class)
                    .is_some_and(|c| self.kind(c).is_some_and(|(k, _)| k == TypeKind::Class));
                if jt.kind == TypeKind::Enum {
                    let e = self.jdk.find("java.lang.Enum")?;
                    out.insert(0, JType::Class(ClassRef::Jdk(e), vec![JType::Class(c.clone(), Vec::new())]));
                } else if !(first_is_class && jt.kind == TypeKind::Class) {
                    out.insert(0, object());
                }
                Some(out)
            }
            ClassRef::External(_) => None,
        }
    }

    /// The superclass of a class type.
    pub fn superclass(&mut self, t: &JType) -> Option<JType> {
        let supers = self.supertypes(t)?;
        let first = supers.into_iter().next()?;
        let c = first.class()?.clone();
        (!self.is_interface(&c)).then_some(first)
    }

    /// `t` seen as its supertype `target`, with type arguments: `ArrayList<String>` as
    /// `java.util.Collection` is `Collection<String>`. `None` if `t` is not known to be a
    /// subtype of `target`.
    pub fn as_super(&mut self, t: &JType, target: &ClassRef) -> Option<JType> {
        let target = &self.canonical(target);
        let mut queue = std::collections::VecDeque::from([t.clone()]);
        let mut seen: Vec<ClassRef> = Vec::new();
        while let Some(at) = queue.pop_front() {
            let c = at.class()?.clone();
            if &c == target {
                return Some(at);
            }
            if seen.contains(&c) {
                continue;
            }
            seen.push(c);
            if seen.len() > WALK {
                return None;
            }
            if let Some(supers) = self.supertypes(&at) {
                queue.extend(supers);
            }
        }
        None
    }

    /// Whether `a` is `b` or a subtype of it. `None` when the supertypes of `a` are not all
    /// known and `b` is not among those that are.
    pub fn is_subclass(&mut self, a: &ClassRef, b: &ClassRef) -> Option<bool> {
        let (a, b) = (&self.canonical(a), &self.canonical(b));
        if a == b {
            return Some(true);
        }
        if let ClassRef::Jdk(i) = b
            && &*self.jdk.ty(*i).name == "java.lang.Object"
        {
            return Some(true);
        }
        let mut queue = vec![JType::Class(a.clone(), Vec::new())];
        let mut seen: Vec<ClassRef> = Vec::new();
        let mut complete = true;
        while let Some(at) = queue.pop() {
            let Some(c) = at.class().cloned() else { continue };
            if &c == b {
                return Some(true);
            }
            if seen.contains(&c) {
                continue;
            }
            seen.push(c);
            if seen.len() > WALK {
                return None;
            }
            match self.supertypes(&at) {
                Some(s) => queue.extend(s),
                None => complete = false,
            }
        }
        complete.then_some(false)
    }

    /// All supertypes of a class, nearest first, erased; `None` unless all are known.
    pub fn ancestors(&mut self, c: &ClassRef) -> Option<Vec<ClassRef>> {
        let mut out: Vec<ClassRef> = Vec::new();
        let mut queue = std::collections::VecDeque::from([JType::Class(c.clone(), Vec::new())]);
        while let Some(at) = queue.pop_front() {
            for s in self.supertypes(&at)? {
                let sc = s.class()?.clone();
                if &sc != c && !out.contains(&sc) {
                    out.push(sc);
                    queue.push_back(s);
                }
            }
            if out.len() > WALK {
                return None;
            }
        }
        Some(out)
    }

    /// Whether no value can have both types: neither is a subtype of the other, and no
    /// class could extend one and implement the other.
    pub fn unrelated(&mut self, a: &ClassRef, b: &ClassRef) -> bool {
        if self.is_subclass(a, b) != Some(false) || self.is_subclass(b, a) != Some(false) {
            return false;
        }
        let (ia, ib) = (self.is_interface(a), self.is_interface(b));
        match (ia, ib) {
            (false, false) => true,
            (true, false) => self.is_final(b),
            (false, true) => self.is_final(a),
            (true, true) => false,
        }
    }

    /// The methods named `name` that a type declares or inherits, nearest first, without
    /// those that a nearer one overrides. `Unknown` if some type on the way is unknown.
    pub fn methods(&mut self, t: &JType, name: &str) -> Lookup<Vec<Method>> {
        self.members(t, name, MemberKind::Method)
    }

    /// The methods named `name` that a class type declares itself, without those it
    /// inherits. `Unknown` if the class is not known.
    pub fn declared_methods(&mut self, t: &JType, name: &str) -> Lookup<Vec<Method>> {
        let JType::Class(c, args) = t else { return Lookup::Unknown };
        let want = |n: &str, k: MemberKind| k == MemberKind::Method && n == name;
        let Some((raw, tparams, scope)) = self.raw_members(c, &want) else { return Lookup::Unknown };
        let env = Self::env(&tparams, args);
        let found: Vec<Method> = raw
            .iter()
            .filter(|m| m.kind == MemberKind::Method && m.name == name)
            .map(|m| self.method_of(c, m, scope, &env))
            .collect();
        if found.is_empty() { Lookup::Absent } else { Lookup::Found(found) }
    }

    /// The constructors of a class type.
    pub fn constructors(&mut self, t: &JType) -> Lookup<Vec<Method>> {
        let JType::Class(c, args) = t else { return Lookup::Unknown };
        let want = |_: &str, k: MemberKind| k == MemberKind::Constructor;
        let Some((raw, tparams, scope)) = self.raw_members(c, &want) else { return Lookup::Unknown };
        let env = Self::env(&tparams, args);
        let found: Vec<Method> = raw
            .iter()
            .filter(|m| m.kind == MemberKind::Constructor)
            .map(|m| self.method_of(c, m, scope, &env))
            .collect();
        if found.is_empty() { Lookup::Absent } else { Lookup::Found(found) }
    }

    fn method_of(&mut self, owner: &ClassRef, m: &RawMember<'_>, scope: Scope, env: &Env) -> Method {
        let mut erased = env.clone();
        let mut open = env.clone();
        for v in &m.tparams {
            erased.push((v.clone(), object()));
            open.push((v.clone(), JType::Unknown));
        }
        let params = m.params.iter().map(|p| self.lower(p, scope, &erased, true)).collect();
        let ret = self.lower(&m.ty, scope, &open, false);
        Method {
            owner: owner.clone(),
            name: m.name.into(),
            kind: m.kind,
            flags: m.flags,
            params,
            ret,
            member: m.member,
        }
    }

    fn members(&mut self, t: &JType, name: &str, kind: MemberKind) -> Lookup<Vec<Method>> {
        let t = match t {
            JType::Array(_) | JType::Var(_) => object(),
            other => other.clone(),
        };
        let mut queue = std::collections::VecDeque::from([t]);
        let mut seen: Vec<ClassRef> = Vec::new();
        let mut found: Vec<Method> = Vec::new();
        while let Some(at) = queue.pop_front() {
            let JType::Class(c, args) = &at else { return Lookup::Unknown };
            if seen.contains(c) {
                continue;
            }
            seen.push(c.clone());
            if seen.len() > WALK {
                return Lookup::Unknown;
            }
            let want = |n: &str, k: MemberKind| k == kind && n == name;
            let Some((raw, tparams, scope)) = self.raw_members(c, &want) else { return Lookup::Unknown };
            let env = Self::env(&tparams, args);
            for m in &raw {
                let method = self.method_of(c, m, scope, &env);
                if !found.iter().any(|f| f.params == method.params) {
                    found.push(method);
                }
            }
            match self.supertypes(&at) {
                Some(s) => queue.extend(s),
                None => return Lookup::Unknown,
            }
        }
        if found.is_empty() { Lookup::Absent } else { Lookup::Found(found) }
    }

    /// The field named `name` that a type declares or inherits, the nearest one.
    pub fn field(&mut self, t: &JType, name: &str) -> Lookup<Field> {
        let mut queue = std::collections::VecDeque::from([t.clone()]);
        let mut seen: Vec<ClassRef> = Vec::new();
        while let Some(at) = queue.pop_front() {
            let JType::Class(c, args) = &at else { return Lookup::Unknown };
            if seen.contains(c) {
                continue;
            }
            seen.push(c.clone());
            if seen.len() > WALK {
                return Lookup::Unknown;
            }
            let want = |n: &str, k: MemberKind| {
                matches!(k, MemberKind::Field | MemberKind::EnumConstant) && n == name
            };
            let Some((raw, tparams, scope)) = self.raw_members(c, &want) else { return Lookup::Unknown };
            let env = Self::env(&tparams, args);
            if let Some(m) = raw
                .iter()
                .find(|m| matches!(m.kind, MemberKind::Field | MemberKind::EnumConstant) && m.name == name)
            {
                let ty = self.lower(&m.ty, scope, &env, false);
                return Lookup::Found(Field { owner: c.clone(), ty, flags: m.flags, member: m.member });
            }
            match self.supertypes(&at) {
                Some(s) => queue.extend(s),
                None => return Lookup::Unknown,
            }
        }
        Lookup::Absent
    }

    /// Whether a value of type `from` can be passed where `to` is expected, with boxing and
    /// unboxing when `boxing` is set. `None` when it depends on something unknown.
    pub fn assignable(&mut self, from: &JType, to: &JType, boxing: bool) -> Option<bool> {
        match (from, to) {
            (JType::Unknown | JType::Var(_), _) | (_, JType::Unknown | JType::Var(_)) => None,
            (JType::Prim(a), JType::Prim(b)) => Some(a.widens_to(*b)),
            (JType::Null | JType::Array(_), JType::Prim(_))
            | (_, JType::Null)
            | (JType::Class(..) | JType::Prim(_), JType::Array(_)) => Some(false),
            (JType::Null, _) => Some(true),
            (JType::Prim(p), JType::Class(..)) => {
                if !boxing {
                    return Some(false);
                }
                let boxed = self.jdk.find(p.boxed()?)?;
                self.assignable(&JType::Class(ClassRef::Jdk(boxed), Vec::new()), to, false)
            }
            (JType::Class(c, _), JType::Prim(p)) => {
                if !boxing {
                    return Some(false);
                }
                let q = self.qualified(c);
                match Prim::unboxed(&q) {
                    Some(u) => Some(u.widens_to(*p)),
                    None => match c {
                        ClassRef::External(_) => None,
                        _ => Some(false),
                    },
                }
            }
            (JType::Class(a, _), JType::Class(b, _)) => self.is_subclass(a, b),
            (JType::Array(_), JType::Class(b, _)) => {
                let q = self.qualified(b);
                Some(matches!(
                    q.as_str(),
                    "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable"
                ))
            }
            (JType::Array(a), JType::Array(b)) => match (&**a, &**b) {
                (JType::Prim(x), JType::Prim(y)) => Some(x == y),
                (JType::Prim(_), _) | (_, JType::Prim(_)) => Some(false),
                (x, y) => self.assignable(x, y, false),
            },
        }
    }

    /// The method a call with arguments of the given types selects among the methods named
    /// `name` of `t`: by arity, then by applicability without boxing, then with boxing, and
    /// among several applicable ones the most specific. `None` when the choice depends on
    /// something unknown.
    pub fn call(&mut self, t: &JType, name: &str, args: &[JType]) -> Option<Method> {
        let Lookup::Found(candidates) = self.methods(t, name) else { return None };
        self.select(candidates, args)
    }

    fn select(&mut self, candidates: Vec<Method>, args: &[JType]) -> Option<Method> {
        let by_arity: Vec<Method> = candidates
            .into_iter()
            .filter(|m| m.params.len() == args.len() || (m.is_varargs() && args.len() + 1 >= m.params.len()))
            .collect();
        if by_arity.len() <= 1 {
            return by_arity.into_iter().next();
        }
        for boxing in [false, true] {
            let mut applicable = Vec::new();
            for m in &by_arity {
                if m.is_varargs() && m.params.len() != args.len() {
                    continue;
                }
                let mut all = Some(true);
                for (a, p) in args.iter().zip(&m.params) {
                    match self.assignable(a, p, boxing) {
                        Some(true) => {}
                        Some(false) => {
                            all = Some(false);
                            break;
                        }
                        None => all = None,
                    }
                }
                match all {
                    Some(true) => applicable.push(m.clone()),
                    Some(false) => {}
                    None => return None,
                }
            }
            match applicable.len() {
                0 => {}
                1 => return applicable.pop(),
                _ => return self.most_specific(&applicable),
            }
        }
        None
    }

    fn most_specific(&mut self, ms: &[Method]) -> Option<Method> {
        let mut best: Option<Method> = None;
        'outer: for m in ms {
            for other in ms {
                if std::ptr::eq(m, other) {
                    continue;
                }
                for (p, q) in m.params.iter().zip(&other.params) {
                    if self.assignable(p, q, false) != Some(true) {
                        continue 'outer;
                    }
                }
            }
            if best.is_some() {
                return None;
            }
            best = Some(m.clone());
        }
        best
    }

    /// The type of an expression of the file being checked.
    pub fn expr(&mut self, i: u32) -> JType {
        if let Some(t) = self.memo.get(&i) {
            return t.clone();
        }
        if self.depth > DEPTH {
            return JType::Unknown;
        }
        self.depth += 1;
        let t = self.expr_uncached(i);
        self.depth -= 1;
        self.memo.insert(i, t.clone());
        t
    }

    fn expr_uncached(&mut self, i: u32) -> JType {
        let file = self.cx.file();
        let summary = self.cx.summary();
        let Some(e) = summary.exprs.get(i as usize).copied() else { return JType::Unknown };
        let text = summary.str(e.text);
        match e.kind {
            ExprKind::Unknown => JType::Unknown,
            ExprKind::Typed | ExprKind::New | ExprKind::TypeName => self.written(file, e.ctx, text),
            ExprKind::This => match e.ctx {
                NONE => JType::Unknown,
                ctx => self.own(TypeId { file, decl: ctx }),
            },
            ExprKind::Super => match e.ctx {
                NONE => JType::Unknown,
                ctx => {
                    let own = self.own(TypeId { file, decl: ctx });
                    self.superclass(&own).unwrap_or(JType::Unknown)
                }
            },
            ExprKind::Element => match self.expr(e.a) {
                JType::Array(el) => *el,
                _ => JType::Unknown,
            },
            ExprKind::Name => {
                let mut at = e.ctx;
                let mut steps = 0;
                while at != NONE && steps < 32 {
                    steps += 1;
                    let own = self.own(TypeId { file, decl: at });
                    match self.field(&own, text) {
                        Lookup::Found(f) => return f.ty,
                        Lookup::Unknown => return JType::Unknown,
                        Lookup::Absent => {}
                    }
                    at = self.cx.summary().types.get(at as usize).map_or(NONE, |d| d.outer);
                }
                JType::Unknown
            }
            ExprKind::Field => {
                let base = self.expr(e.a);
                if let JType::Array(_) = base {
                    return if text == "length" { JType::Prim(Prim::Int) } else { JType::Unknown };
                }
                match self.field(&base, text) {
                    Lookup::Found(f) => f.ty,
                    _ => JType::Unknown,
                }
            }
            ExprKind::Call => {
                let args: Vec<u32> = self.cx.summary().args_of(&e).to_vec();
                let arg_types: Vec<JType> = args.iter().map(|&a| self.expr(a)).collect();
                if e.a == NONE {
                    let mut at = e.ctx;
                    let mut steps = 0;
                    while at != NONE && steps < 32 {
                        steps += 1;
                        let own = self.own(TypeId { file, decl: at });
                        match self.methods(&own, text) {
                            Lookup::Found(ms) => {
                                return self.select(ms, &arg_types).map_or(JType::Unknown, |m| m.ret);
                            }
                            Lookup::Unknown => return JType::Unknown,
                            Lookup::Absent => {}
                        }
                        at = self.cx.summary().types.get(at as usize).map_or(NONE, |d| d.outer);
                    }
                    return JType::Unknown;
                }
                let recv = self.expr(e.a);
                if text == "getClass" && args.is_empty() {
                    let class = self.jdk.find("java.lang.Class").map(ClassRef::Jdk);
                    return class.map_or(JType::Unknown, |c| JType::Class(c, vec![JType::Unknown]));
                }
                self.call(&recv, text, &arg_types).map_or(JType::Unknown, |m| m.ret)
            }
        }
    }
}
