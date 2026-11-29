use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::ecma::TsLookup;
use tx0_project::summary::flag;

use crate::summary::uses;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `handler.onClose()` where the interface declares `onClose?(): void` throws a `TypeError`
/// whenever the object leaves the method out. The declared type is resolved across modules;
/// reported when nothing else in the function mentions `handler.onClose`, as a test would, and
/// the call does not use `?.`. Projects compiled with `strictNullChecks` reject such calls
/// already; this rule catches them where the compiler does not.
pub(crate) struct UncheckedOptionalCall(RuleInfo);

impl UncheckedOptionalCall {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "optional-method-called-unchecked",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "a method that its declared type marks optional is called without a check",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for UncheckedOptionalCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedOptionalCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for UncheckedOptionalCall {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut ts = cx.ecma();
        for u in summary.uses.iter().filter(|u| u.kind == uses::UNCHECKED_CALL) {
            let [e] = summary.use_args(u) else { continue };
            let name = summary.str(u.name);
            let ty = ts.expr(*e).non_null();
            let TsLookup::Found(m) = ts.member(&ty, name) else { continue };
            if m.flags & flag::OPTIONAL == 0 {
                continue;
            }
            let (os, od) = ts.cx().decl(m.owner);
            let owner = os.str(od.name).to_owned();
            ts.cx().report(
                u.anchor,
                format!("`{owner}` declares `{name}` as optional, but it is called here without a check"),
            )
            .note("the call throws a `TypeError` when the member is missing; test it or call it with `?.()`")
            .emit();
        }
    }
}
