use tx0_c::kind::{COMPOUND_STMT, CONTINUE_STMT, DO_STMT, FOR_STMT, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};

use super::info;

/// `for (...) { work(); continue; }`: the loop goes on to its next pass after the last
/// statement in any case, so the `continue` does nothing.
pub(crate) struct RedundantContinue(RuleInfo);

impl RedundantContinue {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-continue",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `continue` is the last statement of a loop body, where the next pass starts anyway",
        ))
    }
}

impl Default for RedundantContinue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantContinue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(CONTINUE_STMT).collect();
        for stmt in found {
            let Some(body) = stmt.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            let Some(owner) = body.parent() else { continue };
            let is_body = match owner.kind() {
                k if k == FOR_STMT || k == WHILE_STMT => owner.children().last() == Some(body),
                k if k == DO_STMT => owner.first_child() == Some(body),
                _ => false,
            };
            if !is_body
                || body.children().last() != Some(stmt)
                || body.children().count() < 2
                || crate::syntax::has_directive(body)
            {
                continue;
            }
            cx.report(stmt, "this `continue` is the last statement of the loop and does nothing")
                .fix(Applicability::Safe, "remove the `continue`", vec![tx0_rule::replace(stmt, "")])
                .emit();
        }
    }
}
