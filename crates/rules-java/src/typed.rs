//! Helpers for the rules of the second phase that work with the types of
//! [`tx0_project::java`].

use tx0_project::java::{ClassRef, JType, Java, Lookup};
use tx0_project::summary::{Member, MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, Summary, TypeId};

/// The box of a primitive type; other types as they are.
pub(crate) fn boxed(j: &mut Java<'_, '_>, t: &JType) -> JType {
    match t {
        JType::Prim(p) => match p.boxed().and_then(|q| j.named(q)) {
            Some(c) => JType::Class(c, Vec::new()),
            None => JType::Unknown,
        },
        other => other.clone(),
    }
}

/// The type argument `index` of `t` seen as its supertype `qualified`, such as the
/// element type of a `java.util.Collection`.
pub(crate) fn type_arg(j: &mut Java<'_, '_>, t: &JType, qualified: &str, index: usize) -> Option<JType> {
    let target = j.named(qualified)?;
    let seen = j.as_super(t, &target)?;
    seen.args().get(index).cloned().filter(JType::is_known)
}

/// Whether `t` is known to be a subtype of the class `qualified`.
pub(crate) fn is_a(j: &mut Java<'_, '_>, t: &ClassRef, qualified: &str) -> Option<bool> {
    let target = j.named(qualified)?;
    j.is_subclass(t, &target)
}

/// Whether no instance of `c` can be serialized: a class (not an interface) that is not
/// `Serializable`, and either final or a class of the project none of whose subclasses
/// in the project is `Serializable`.
pub(crate) fn never_serializable(j: &mut Java<'_, '_>, c: &ClassRef) -> bool {
    if j.is_interface(c) || is_a(j, c, "java.io.Serializable") != Some(false) {
        return false;
    }
    if j.kind(c).is_some_and(|(_, f)| f & flag::ABSTRACT != 0) {
        return false;
    }
    if j.is_final(c) {
        return true;
    }
    let ClassRef::Project(t) = c else { return false };
    let descendants = j.cx().descendants(*t);
    descendants.into_iter().all(|d| is_a(j, &ClassRef::Project(d), "java.io.Serializable") == Some(false))
}

/// The methods of a type declaration of the project named `name` with `params` parameters.
pub(crate) fn declared<'s>(summary: &'s Summary, ty: u32, name: &str, params: usize) -> Option<&'s Member> {
    let decl = summary.types.get(ty as usize)?;
    summary.members_of(decl).iter().find(|m| {
        m.kind == MemberKind::Method && summary.str(m.name) == name && summary.params_of(m).len() == params
    })
}

/// The project classes and JDK classes above a class, nearest first, or `None` if not all
/// are known.
pub(crate) fn superclasses(j: &mut Java<'_, '_>, t: TypeId) -> Option<Vec<JType>> {
    let mut out = Vec::new();
    let mut at = j.own(t);
    while let Some(next) = j.superclass(&at) {
        if out.len() > 64 {
            return None;
        }
        out.push(next.clone());
        if next.class().is_some_and(|c| j.is(c, "java.lang.Object")) {
            return Some(out);
        }
        at = next;
    }
    None
}

/// Whether a project class or one above it declares a method `name` with these parameter
/// types as written, up to the first class of the JDK.
pub(crate) fn chain_declares(j: &mut Java<'_, '_>, t: TypeId, name: &str, params: &[&str]) -> Option<bool> {
    let mut types = vec![t];
    for s in superclasses(j, t)? {
        match s.class() {
            Some(ClassRef::Project(p)) => types.push(*p),
            _ => break,
        }
    }
    for ty in types {
        let (summary, decl) = j.cx().decl(ty);
        let found = summary.members_of(decl).iter().any(|m| {
            m.kind == MemberKind::Method
                && summary.str(m.name) == name
                && summary.params_of(m).len() == params.len()
                && summary.params_of(m).iter().zip(params).all(|(p, q)| summary.str(*p) == *q)
        });
        if found {
            return Some(true);
        }
    }
    Some(false)
}

/// Whether a type of the project is a class that may have instances, whose file is
/// complete and whose members no tool generates.
pub(crate) fn plain_class(summary: &Summary, ty: u32) -> bool {
    summary.types.get(ty as usize).is_some_and(|d| {
        d.kind == TypeKind::Class && d.flags & flag::GENERATED_MEMBERS == 0 && !summary.has(flag::INCOMPLETE)
    })
}

/// The methods `name` of a type with any of the given arities, if they are all known.
pub(crate) fn methods_with_arity(
    j: &mut Java<'_, '_>,
    t: &JType,
    name: &str,
    arity: usize,
) -> Option<Vec<tx0_project::java::Method>> {
    match j.methods(t, name) {
        Lookup::Found(ms) => Some(
            ms.into_iter()
                .filter(|m| m.params.len() == arity || (m.is_varargs() && arity + 1 >= m.params.len()))
                .collect(),
        ),
        Lookup::Absent => Some(Vec::new()),
        Lookup::Unknown => None,
    }
}

/// Whether a class is nested in another type.
pub(crate) fn is_nested(j: &mut Java<'_, '_>, c: &ClassRef) -> bool {
    match c {
        ClassRef::Project(t) => j.cx().decl(*t).1.outer != tx0_project::NONE,
        other => {
            let q = j.qualified(other);
            q.rsplit('.').nth(1).is_some_and(|outer| outer.starts_with(|ch: char| ch.is_ascii_uppercase()))
        }
    }
}

/// Whether a type declaration of the project names a superclass with `extends`, a check
/// that costs nothing before the hierarchy is followed.
pub(crate) fn has_extends(summary: &Summary, ty: u32) -> bool {
    summary.types.get(ty as usize).is_some_and(|d| {
        summary.supers_of(d).iter().any(|s| s.kind == tx0_project::summary::SuperKind::Extends)
    })
}

/// Whether `t` or a type of the project above it declares a member named `name` with all
/// bits of `flags`. Only declarations of the project can carry such a mark here, and the JDK
/// never extends them, so a walk over the declarations of the project decides it cheaply.
pub(crate) fn project_chain_declares(cx: &mut ProjectContext<'_>, t: TypeId, name: &str, flags: u32) -> bool {
    let mut queue = vec![t];
    let mut seen = vec![t];
    while let Some(at) = queue.pop() {
        let (summary, decl) = cx.decl(at);
        if summary.members_of(decl).iter().any(|m| m.flags & flags == flags && summary.str(m.name) == name) {
            return true;
        }
        for s in cx.supertypes(at) {
            if let tx0_project::Resolved::Type(st) = s
                && !seen.contains(st)
                && seen.len() < 256
            {
                seen.push(*st);
                queue.push(*st);
            }
        }
    }
    false
}
