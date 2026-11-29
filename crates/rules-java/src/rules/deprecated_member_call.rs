use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType};
use tx0_project::summary::{RefKind, flag};

use crate::typed::{methods_with_arity, project_chain_declares};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A method marked `@Deprecated` is on its way out.
/// Calls are resolved across files by the declared type of their receiver, or through the
/// class they name for a static call, and reported when every method of that name and arity is
/// deprecated and declared in another file. Calls of the JDK are left to other rules.
pub(crate) struct DeprecatedMemberCall(RuleInfo);

impl DeprecatedMemberCall {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "obsolete-api-call",
                Tier::Strict,
                Level::Note,
                &["smell"],
                "a call resolves to a method that another file marks `@Deprecated`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for DeprecatedMemberCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedMemberCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for DeprecatedMemberCall {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let file = cx.file();
        let mut j = cx.java();
        for r in summary.refs.iter().filter(|r| matches!(r.kind, RefKind::Call | RefKind::StaticCall)) {
            let owner = summary.str(r.owner);
            let name = summary.str(r.name);
            let Some(t) = j.cx().resolve(r.ctx, owner).project() else { continue };
            if t.file == file || !project_chain_declares(j.cx(), t, name, flag::DEPRECATED) {
                continue;
            }
            let own = JType::Class(ClassRef::Project(t), Vec::new());
            let Some(ms) = methods_with_arity(&mut j, &own, name, r.arity as usize) else { continue };
            if ms.is_empty()
                || ms.iter().any(|m| {
                    m.flags & flag::DEPRECATED == 0 || !matches!(m.member, Some((o, _)) if o.file != file)
                })
            {
                continue;
            }
            let declaring = j.simple_name(&ms[0].owner);
            j.cx().report(r.anchor, format!("`{declaring}.{name}` is deprecated")).emit();
        }
    }
}
