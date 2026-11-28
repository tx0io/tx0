use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{hierarchy, names_external};

/// `Object.clone` throws `CloneNotSupportedException` unless the class of the object
/// implements `Cloneable`. A `clone` method that calls `super.clone()` in a class that does
/// not implement it, directly or through a supertype, fails every time it runs on an
/// instance of that class.
///
/// The whole hierarchy must be declared in the project, so that an interface elsewhere that
/// extends `Cloneable` is not missed, and no class of the project that extends the class may
/// implement `Cloneable`. Abstract classes are left alone: only their subclasses are
/// instantiated, and those may implement it.
pub(crate) struct CloneWithoutCloneable(RuleInfo);

impl CloneWithoutCloneable {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "clone-without-cloneable",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "`clone` calls `super.clone()` in a class that never implements `Cloneable`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for CloneWithoutCloneable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloneWithoutCloneable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for CloneWithoutCloneable {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind != TypeKind::Class || ty.flags & (flag::ABSTRACT | flag::GENERATED_MEMBERS) != 0 {
                continue;
            }
            let Some(clone) = summary.members_of(ty).iter().find(|m| {
                summary.str(m.name) == "clone"
                    && summary.params_of(m).is_empty()
                    && m.flags & flag::CALLS_SUPER != 0
                    && m.flags & flag::STATIC == 0
            }) else {
                continue;
            };
            let t = cx.own_type(decl);
            let Some(types) = hierarchy(cx, t) else { continue };
            if names_external(cx, &types, "java.lang.Cloneable") {
                continue;
            }
            // `super.clone()` reaches `Object.clone` only if no class above defines `clone`.
            let overridden_above = types[1..].iter().any(|&a| {
                let (s, d) = cx.decl(a);
                s.members_of(d).iter().any(|m| s.str(m.name) == "clone" && s.params_of(m).is_empty())
            });
            if overridden_above {
                continue;
            }
            let below = cx.descendants(t);
            let mut subclass_cloneable = false;
            for d in below {
                if let Some(h) = hierarchy(cx, d) {
                    subclass_cloneable |= names_external(cx, &h, "java.lang.Cloneable");
                } else {
                    subclass_cloneable = true;
                }
            }
            if subclass_cloneable {
                continue;
            }
            let class = summary.nested_name(decl);
            cx.report(
                clone.anchor,
                format!("`{class}` calls `super.clone()` but does not implement `Cloneable`"),
            )
            .note("`Object.clone` throws `CloneNotSupportedException` for such an object")
            .emit();
        }
    }
}
