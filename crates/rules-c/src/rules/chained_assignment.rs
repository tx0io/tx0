use tx0_c::kind::ASSIGN_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `low = high = 0;`: one statement changes two variables, and with types of different
/// width the value assigned to the first is the one converted for the second.
pub(crate) struct ChainedAssignment(RuleInfo);

impl ChainedAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "chained-assignment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an assignment's value is assigned again, as in `a = b = c`",
        ))
    }
}

impl Default for ChainedAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ChainedAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(ASSIGN_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| unparen(o.right).kind() == ASSIGN_EXPR))
            .filter(|e| e.parent().is_none_or(|p| p.kind() != ASSIGN_EXPR))
            .collect();
        for expr in found {
            if super::as_written(&scopes, expr) {
                cx.report(expr, "this statement assigns one value to several variables").emit();
            }
        }
    }
}
