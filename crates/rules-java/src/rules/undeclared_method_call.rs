use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{MemberKind, RefKind, flag};
use tx0_project::{NONE, ProjectContext, ProjectRule, Resolved, TypeId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{hierarchy, implicit_method, implicit_supers, methods};

/// A call of a method that the type of its receiver does not have, nor any of its
/// supertypes, does not compile. The rule checks calls whose receiver has a type this file
/// states (a variable declared with a class type, `new T()`, `this`, `super`, a type name,
/// or no receiver at all) when that type and its whole hierarchy are declared in the
/// project: this is the call an agent writes for a helper that it assumed exists.
///
/// It reports a name that no method of the hierarchy has, and a number of arguments that no
/// method of that name takes when none of them has variable arity. A call without a
/// receiver also searches the classes around the call, and is left alone when the file
/// imports static members that could supply the name. Neither is a receiver whose simple
/// name a static import could make a field, nor a hierarchy with a stub of a JDK type.
pub(crate) struct UndeclaredMethodCall(RuleInfo);

impl UndeclaredMethodCall {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "undeclared-method-call",
                Tier::Default,
                Level::Error,
                &["bug"],
                "a call names a method that its receiver's type and supertypes do not declare",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for UndeclaredMethodCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndeclaredMethodCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

/// Whether a static import of the file could bring in a field named `name`: an import on
/// demand, or a single import of that name.
fn static_field_possible(summary: &tx0_project::Summary, name: &str) -> bool {
    summary.imports.iter().any(|i| {
        i.flags & tx0_project::summary::flag::IMPORT_STATIC != 0
            && (i.flags & tx0_project::summary::flag::ON_DEMAND != 0 || summary.str(i.name) == name)
    })
}

/// What a method name finds in a set of hierarchies.
enum Lookup {
    /// No method of that name.
    Missing,
    /// Methods of that name, none taking that many arguments and none of variable arity.
    WrongArity(Vec<usize>),
    Found,
}

impl ProjectRule for UndeclaredMethodCall {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for r in &summary.refs {
            let name = summary.str(r.name);
            let owner = summary.str(r.owner);
            // The types whose hierarchies the name is looked up in, and how to name them.
            let (roots, shown): (Vec<TypeId>, String) = match r.kind {
                // `JvmMetrics.name()` with `import static ...JvmMetricsInfo.*`: the receiver may
                // be a static field of that name rather than the type.
                RefKind::Call | RefKind::StaticCall
                    if !owner.contains('.') && static_field_possible(summary, owner) =>
                {
                    continue;
                }
                RefKind::Call | RefKind::StaticCall => match cx.resolve(r.ctx, owner) {
                    Resolved::Type(t) => (vec![t], format!("`{}`", cx.decl(t).0.nested_name(t.decl))),
                    _ => continue,
                },
                RefKind::LocalCall if owner == "this" => {
                    let t = cx.own_type(r.ctx);
                    (vec![t], format!("`{}`", summary.nested_name(r.ctx)))
                }
                RefKind::LocalCall => {
                    let static_imports = summary.imports.iter().any(|i| {
                        i.flags & tx0_project::summary::flag::IMPORT_STATIC != 0
                            && (i.flags & tx0_project::summary::flag::ON_DEMAND != 0
                                || summary.str(i.name) == name)
                    });
                    if static_imports {
                        continue;
                    }
                    let mut roots = Vec::new();
                    let mut at = r.ctx;
                    while at != NONE && roots.len() <= summary.types.len() {
                        roots.push(cx.own_type(at));
                        at = summary.types[at as usize].outer;
                    }
                    let shown = if roots.len() > 1 {
                        format!("`{}` or the classes around it", summary.nested_name(r.ctx))
                    } else {
                        format!("`{}`", summary.nested_name(r.ctx))
                    };
                    (roots, shown)
                }
                RefKind::SuperCall => {
                    let t = cx.own_type(r.ctx);
                    (vec![t], format!("the supertypes of `{}`", summary.nested_name(r.ctx)))
                }
            };
            let Some(found) = lookup(cx, &roots, name, r.arity as usize, r.kind == RefKind::SuperCall) else {
                continue;
            };
            match found {
                Lookup::Found => {}
                Lookup::Missing => {
                    cx.report(r.anchor, format!("{shown} has no method `{name}`"))
                        .note("the call does not compile; the method may have been renamed or never written")
                        .emit();
                }
                Lookup::WrongArity(arities) => {
                    let takes: Vec<String> = arities.iter().map(ToString::to_string).collect();
                    cx.report(
                        r.anchor,
                        format!(
                            "no method `{name}` of {shown} takes {} arguments; it takes {}",
                            r.arity,
                            takes.join(" or ")
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}

/// Looks a method up in the hierarchies of `roots`; `None` if one of them is not fully known.
/// With `skip_own`, the methods the roots declare themselves do not count, as for `super`.
fn lookup(
    cx: &mut ProjectContext<'_>,
    roots: &[TypeId],
    name: &str,
    arity: usize,
    skip_own: bool,
) -> Option<Lookup> {
    let mut arities = Vec::new();
    let mut varargs = false;
    for &root in roots {
        let types = hierarchy(cx, root)?;
        let implicit = implicit_supers(cx, &types);
        if implicit_method(name, arity, implicit) {
            return Some(Lookup::Found);
        }
        if implicit_method(name, 0, implicit)
            || implicit_method(name, 1, implicit)
            || implicit_method(name, 2, implicit)
        {
            // An overload of `Object` or `Enum` with another arity: leave the count alone.
            varargs = true;
        }
        let searched = if skip_own { &types[1..] } else { &types[..] };
        for (_, s, m) in methods(cx, searched) {
            if m.kind != MemberKind::Method || s.str(m.name) != name {
                continue;
            }
            let n = s.params_of(m).len();
            if n == arity {
                return Some(Lookup::Found);
            }
            varargs |= m.flags & flag::VARARGS != 0;
            if !arities.contains(&n) {
                arities.push(n);
            }
        }
    }
    if arities.is_empty() && !varargs {
        return Some(Lookup::Missing);
    }
    if varargs {
        return Some(Lookup::Found);
    }
    arities.sort_unstable();
    Some(Lookup::WrongArity(arities))
}
