use tx0_c::kind::{COMPOUND_STMT, FUNCTION_DEF, RETURN_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};

use super::info;

/// `void reset(struct s *p) { p->n = 0; return; }`: a function without a value returns
/// after its last statement anyway, so the `return` does nothing.
pub(crate) struct RedundantReturn(RuleInfo);

impl RedundantReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `return` without a value is the last statement of a function, which returns there anyway",
        ))
    }
}

impl Default for RedundantReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(RETURN_STMT).collect();
        for stmt in found {
            if stmt.first_child().is_some() {
                continue;
            }
            let Some(body) = stmt.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            if body.parent().is_none_or(|f| f.kind() != FUNCTION_DEF)
                || body.children().last() != Some(stmt)
                || body.children().count() < 2
            {
                continue;
            }
            cx.report(stmt, "this `return` is the last statement of the function and does nothing")
                .fix(Applicability::Safe, "remove the `return`", vec![tx0_rule::replace(stmt, "")])
                .emit();
        }
    }
}
