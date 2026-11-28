//! Questions about class hierarchies that the rules of the second phase ask.

use tx0_project::summary::{Member, MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, Summary, TypeId};

/// The methods every class and interface has from `java.lang.Object`, by name and number
/// of parameters.
pub(crate) const OBJECT_METHODS: [(&str, usize); 11] = [
    ("equals", 1),
    ("hashCode", 0),
    ("toString", 0),
    ("getClass", 0),
    ("notify", 0),
    ("notifyAll", 0),
    ("wait", 0),
    ("wait", 1),
    ("wait", 2),
    ("clone", 0),
    ("finalize", 0),
];

/// The methods every enum has from `java.lang.Enum`, besides those of `Object`.
pub(crate) const ENUM_METHODS: [(&str, usize); 6] = [
    ("name", 0),
    ("ordinal", 0),
    ("compareTo", 1),
    ("getDeclaringClass", 0),
    ("describeConstable", 0),
    ("valueOf", 2),
];

/// A type and all its supertypes, the type first, if every one of them is known (see
/// [`ProjectContext::ancestors`]) and none is a stub of a JDK type that the project declares.
pub(crate) fn hierarchy(cx: &mut ProjectContext<'_>, t: TypeId) -> Option<Vec<TypeId>> {
    let mut all = vec![t];
    all.extend(cx.ancestors(t)?);
    // A project that declares a type of the platform, as `java.lang.invoke.MethodHandle` or
    // `com.sun.tools.javac.util.List`, holds a stub to compile against: it lists only what
    // the project needs, so it says nothing about the members the real type has.
    if all.iter().any(|&t| platform(cx.qualified(t))) {
        return None;
    }
    Some(all)
}

/// Whether a qualified name belongs to the packages of the JDK.
fn platform(qualified: &str) -> bool {
    ["java.", "javax.", "jdk.", "sun.", "com.sun."].iter().any(|p| qualified.starts_with(p))
}

/// The methods and constructors declared by the given types, with the type of each.
pub(crate) fn methods<'a>(
    cx: &mut ProjectContext<'a>,
    types: &[TypeId],
) -> Vec<(TypeId, &'a Summary, &'a Member)> {
    let mut out = Vec::new();
    for &t in types {
        let (summary, decl) = cx.decl(t);
        for m in summary.members_of(decl) {
            if m.kind == MemberKind::Method {
                out.push((t, summary, m));
            }
        }
    }
    out
}

/// The supertypes a hierarchy has without naming them: `Enum` for an enum, `Annotation`
/// for an annotation type.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Implicit {
    is_enum: bool,
    annotation: bool,
}

pub(crate) fn implicit_supers(cx: &mut ProjectContext<'_>, types: &[TypeId]) -> Implicit {
    let mut implicit = Implicit::default();
    for &t in types {
        match cx.decl(t).1.kind {
            TypeKind::Enum => implicit.is_enum = true,
            TypeKind::Annotation => implicit.annotation = true,
            _ => {}
        }
    }
    implicit
}

/// Whether a method with this name and number of arguments exists on every class and
/// interface, or comes with the implicit supertypes of a hierarchy.
pub(crate) fn implicit_method(name: &str, arity: usize, implicit: Implicit) -> bool {
    OBJECT_METHODS.contains(&(name, arity))
        || (implicit.is_enum && ENUM_METHODS.contains(&(name, arity)))
        || (implicit.annotation && (name, arity) == ("annotationType", 0))
}

/// The superclass a class extends in the project, if it names one there.
pub(crate) fn superclass(cx: &mut ProjectContext<'_>, t: TypeId) -> Option<TypeId> {
    let (summary, decl) = cx.decl(t);
    let written = summary.supers_of(decl);
    let resolved = cx.supertypes(t);
    written
        .iter()
        .zip(resolved)
        .find(|(w, _)| w.kind == tx0_project::summary::SuperKind::Extends)
        .and_then(|(_, r)| r.project())
}

/// Whether one of `types` names the type `qualified` outside the project as a supertype.
pub(crate) fn names_external(cx: &mut ProjectContext<'_>, types: &[TypeId], qualified: &str) -> bool {
    types.iter().any(|&t| {
        let supers = cx.supertypes(t);
        supers.iter().any(|r| cx.is_type(r, qualified))
    })
}

/// Whether a parameter type as written means `java.lang.Object` in the file of the method.
pub(crate) fn is_object(cx: &mut ProjectContext<'_>, t: TypeId, written: &str) -> bool {
    let resolved = cx.resolve_in(t.file, t.decl, written);
    cx.is_type(&resolved, "java.lang.Object")
}

/// The visibility of a member as a rank: private 0, package 1, protected 2, public 3.
pub(crate) fn access_rank(flags: u32) -> u8 {
    if flags & flag::PUBLIC != 0 {
        3
    } else if flags & flag::PROTECTED != 0 {
        2
    } else {
        u8::from(flags & flag::PRIVATE == 0)
    }
}

/// The word for a visibility rank, for messages.
pub(crate) fn access_word(rank: u8) -> &'static str {
    match rank {
        3 => "public",
        2 => "protected",
        1 => "package-private",
        _ => "private",
    }
}

/// A short form of a method for messages, as `run(int, String)`.
pub(crate) fn signature(summary: &Summary, m: &Member) -> String {
    let params: Vec<&str> =
        summary.params_of(m).iter().map(|p| summary.str(*p).trim_start_matches('\'')).collect();
    format!("{}({})", summary.str(m.name), params.join(", "))
}
