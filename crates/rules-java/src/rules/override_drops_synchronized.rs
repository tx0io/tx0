use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, Lookup};
use tx0_project::summary::{MemberKind, flag};

use crate::typed::{has_extends, plain_class};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A superclass that makes a method `synchronized` relies on the lock for its state. An
/// override that is not `synchronized` runs without the lock, so calls through the subclass
/// race with the other synchronized methods. Methods of the project are compared across files;
/// overrides that call `super` with the same name are left alone, since the lock is then taken
/// for the part that needs it.
pub(crate) struct OverrideDropsSynchronized(RuleInfo);

impl OverrideDropsSynchronized {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "override-drops-synchronized",
                Tier::Recommended,
                Level::Warning,
                &["bug", "concurrency"],
                "a method overrides a `synchronized` method without being `synchronized` itself",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for OverrideDropsSynchronized {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverrideDropsSynchronized {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for OverrideDropsSynchronized {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl) || !has_extends(summary, decl) {
                continue;
            }
            let t = j.cx().own_type(decl);
            let own = j.own(t);
            let Some(parent) = j.superclass(&own) else { continue };
            for (index, m) in (ty.members.0..).zip(summary.members_of(ty)) {
                if m.kind != MemberKind::Method
                    || m.flags
                        & (flag::STATIC
                            | flag::PRIVATE
                            | flag::SYNCHRONIZED
                            | flag::CALLS_SUPER
                            | flag::ABSTRACT)
                        != 0
                {
                    continue;
                }
                let name = summary.str(m.name);
                let Lookup::Found(mine) = j.methods(&own, name) else { continue };
                let Some(me) = mine.iter().find(|x| x.member == Some((t, index))) else { continue };
                let Lookup::Found(inherited) = j.methods(&parent, name) else { continue };
                let Some(theirs) = inherited.iter().find(|x| x.params == me.params) else { continue };
                if theirs.flags & flag::SYNCHRONIZED == 0 {
                    continue;
                }
                let ClassRef::Project(_) = theirs.owner else { continue };
                let owner = j.qualified(&theirs.owner);
                let owner = owner.rsplit('.').next().unwrap_or(&owner).to_owned();
                j.cx()
                    .report(
                        m.anchor,
                        format!(
                            "`{name}` overrides the `synchronized` `{owner}.{name}` without taking the lock"
                        ),
                    )
                    .note(
                        "callers through this class run the method without the lock the superclass relies on",
                    )
                    .emit();
            }
        }
    }
}
