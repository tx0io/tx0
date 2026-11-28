use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{hierarchy, implicit_method, implicit_supers, methods};

/// A method annotated `@Override` must override or implement a method of a supertype
/// (JLS 9.6.4.4), or the class does not compile. It usually means that the method of the
/// supertype was renamed or its parameters changed in another file, and the subclass was
/// not updated.
///
/// The whole hierarchy must be declared in the project. A method of the same name and
/// number of parameters anywhere above, or one that every object or enum has, counts as
/// overridden. The accessor of a record component may carry `@Override` too.
pub(crate) struct OverrideWithoutSupermethod(RuleInfo);

impl OverrideWithoutSupermethod {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "override-without-supermethod",
                Tier::Default,
                Level::Error,
                &["bug"],
                "a method marked `@Override` matches no method of its supertypes",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for OverrideWithoutSupermethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverrideWithoutSupermethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for OverrideWithoutSupermethod {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind == TypeKind::Annotation || ty.flags & flag::GENERATED_MEMBERS != 0 {
                continue;
            }
            let marked: Vec<_> = summary
                .members_of(ty)
                .iter()
                .filter(|m| m.kind == MemberKind::Method && m.flags & flag::OVERRIDE != 0)
                .collect();
            if marked.is_empty() {
                continue;
            }
            let t = cx.own_type(decl);
            let Some(types) = hierarchy(cx, t) else { continue };
            let implicit = implicit_supers(cx, &types);
            let above = methods(cx, &types[1..]);
            for m in marked {
                let name = summary.str(m.name);
                let arity = summary.params_of(m).len();
                let accessor = ty.kind == TypeKind::Record
                    && arity == 0
                    && summary.members_of(ty).iter().any(|c| {
                        c.kind == MemberKind::Method
                            && c.flags & flag::IMPLICIT != 0
                            && summary.str(c.name) == name
                    });
                let overridden = implicit_method(name, arity, implicit)
                    || accessor
                    || above.iter().any(|(_, s, a)| {
                        s.str(a.name) == name && s.params_of(a).len() == arity && a.flags & flag::PRIVATE == 0
                    });
                if !overridden {
                    let class = summary.nested_name(decl);
                    cx.report(
                        m.anchor,
                        format!("`{name}` in `{class}` is marked `@Override`, but no supertype declares it"),
                    )
                    .note("the class does not compile; the method above may have been renamed or changed")
                    .emit();
                }
            }
        }
    }
}
