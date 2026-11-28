use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, Lookup};
use tx0_project::summary::{MemberKind, NONE, RefKind, TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// Inside an inner class, `refresh()` calls the method its superclass declares, even when the
/// enclosing class declares a `refresh` too; readers often expect the enclosing one. The
/// superclass is resolved across files. Writing `super.refresh()` or `Outer.this.refresh()`
/// says which is meant.
pub(crate) struct AmbiguousInheritedCall(RuleInfo);

impl AmbiguousInheritedCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "inherited-call-shadows-outer-method",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "an inner class calls an inherited method without a receiver while an enclosing class declares one of the same name",
        )
        .at_depth(tx0_config::Depth::Project))
    }
}

impl Default for AmbiguousInheritedCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AmbiguousInheritedCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for AmbiguousInheritedCall {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for r in
            summary.refs.iter().filter(|r| r.kind == RefKind::LocalCall && summary.str(r.owner).is_empty())
        {
            let Some(inner) = summary.types.get(r.ctx as usize) else { continue };
            if inner.outer == NONE || inner.kind != TypeKind::Class || inner.flags & flag::STATIC != 0 {
                continue;
            }
            let name = summary.str(r.name);
            let mut outer = inner.outer;
            let mut in_outer = false;
            while let Some(o) = summary.types.get(outer as usize) {
                in_outer |= summary
                    .members_of(o)
                    .iter()
                    .any(|m| m.kind == MemberKind::Method && summary.str(m.name) == name);
                outer = o.outer;
            }
            if !in_outer {
                continue;
            }
            let t = j.cx().own_type(r.ctx);
            let own = j.own(t);
            let Lookup::Found(ms) = j.methods(&own, name) else { continue };
            let Some(first) = ms.first() else { continue };
            if first.owner == ClassRef::Project(t) || j.is(&first.owner, "java.lang.Object") {
                continue;
            }
            let declaring = j.simple_name(&first.owner);
            j.cx()
                .report(r.anchor, format!("`{name}` here calls the method inherited from `{declaring}`, not the one of the enclosing class"))
                .note("qualify the call with `super.` or `Outer.this.` to say which is meant")
                .emit();
        }
    }
}
