use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType};
use tx0_project::summary::{RefKind, flag};

use crate::typed::{declared, methods_with_arity};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `Child.create()` where `create` is a static method of `Parent` reads as if `Child` had its
/// own `create`. Static methods are not inherited polymorphically: the call always runs
/// `Parent.create`, even if a reader expects a version for `Child`. Calls are resolved across
/// files; reported when every method of that name and arity is static and declared in the same
/// class above the named one.
pub(crate) struct StaticCallViaSubclass(RuleInfo);

impl StaticCallViaSubclass {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "static-call-names-subtype",
                Tier::Strict,
                Level::Note,
                &["smell"],
                "a static method is called through a subclass of the class that declares it",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for StaticCallViaSubclass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticCallViaSubclass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for StaticCallViaSubclass {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for r in summary.refs.iter().filter(|r| r.kind == RefKind::StaticCall) {
            let owner = summary.str(r.owner);
            let name = summary.str(r.name);
            let Some(t) = j.cx().resolve(r.ctx, owner).project() else { continue };
            let (ts, _) = j.cx().decl(t);
            if declared(ts, t.decl, name, r.arity as usize).is_some() {
                continue;
            }
            let own = JType::Class(ClassRef::Project(t), Vec::new());
            let Some(ms) = methods_with_arity(&mut j, &own, name, r.arity as usize) else { continue };
            let Some(first) = ms.first() else { continue };
            if ms.iter().any(|m| m.flags & flag::STATIC == 0 || m.owner != first.owner)
                || first.owner == ClassRef::Project(t)
            {
                continue;
            }
            let declaring = j.simple_name(&first.owner);
            j.cx()
                .report(
                    r.anchor,
                    format!("`{name}` is a static method of `{declaring}`, called here through `{owner}`"),
                )
                .note(format!("call it as `{declaring}.{name}` to show which method runs"))
                .emit();
        }
    }
}
