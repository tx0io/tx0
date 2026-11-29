use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{hierarchy, is_object, superclass};

/// Equal objects must have equal hash codes (the contract of `Object.hashCode`). A class
/// that redefines `equals(Object)` while neither it nor any class above it defines
/// `hashCode()` keeps the identity hash code of `Object`, so two equal instances land in
/// different buckets of a `HashMap` or `HashSet`.
///
/// The rule covers the case the rule for one file cannot see: a class that extends another
/// class of the project. Every class above it must be declared in the project, so that a
/// `hashCode` in a superclass elsewhere is not missed. An `equals` that calls
/// `super.equals`, abstract classes and classes with members that a tool adds are left
/// alone.
pub(crate) struct EqualsWithoutHashcodeInHierarchy(RuleInfo);

impl EqualsWithoutHashcodeInHierarchy {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "equals-without-hashcode-in-hierarchy",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "a subclass redefines `equals` while no class in its chain defines `hashCode`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for EqualsWithoutHashcodeInHierarchy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsWithoutHashcodeInHierarchy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for EqualsWithoutHashcodeInHierarchy {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind != TypeKind::Class || ty.flags & (flag::ABSTRACT | flag::GENERATED_MEMBERS) != 0 {
                continue;
            }
            let t = cx.own_type(decl);
            let Some(equals) = summary.members_of(ty).iter().find(|m| {
                summary.str(m.name) == "equals"
                    && m.flags & (flag::STATIC | flag::ABSTRACT | flag::CALLS_SUPER) == 0
                    && summary.params_of(m).len() == 1
            }) else {
                continue;
            };
            let param = summary.str(summary.params_of(equals)[0]);
            if !is_object(cx, t, param) || superclass(cx, t).is_none() {
                continue;
            }
            let Some(types) = hierarchy(cx, t) else { continue };
            let defines_hash = types.iter().any(|&a| {
                let (s, d) = cx.decl(a);
                s.members_of(d).iter().any(|m| s.str(m.name) == "hashCode" && s.params_of(m).is_empty())
            });
            if defines_hash {
                continue;
            }
            let class = summary.nested_name(decl);
            cx.report(
                equals.anchor,
                format!(
                    "`{class}` redefines `equals`, but neither it nor a class above it defines `hashCode`"
                ),
            )
            .note("equal objects keep different identity hash codes, so hash-based collections lose them")
            .emit();
        }
    }
}
