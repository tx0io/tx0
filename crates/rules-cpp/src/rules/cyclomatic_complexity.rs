use tx0_config::{RuleInfo, Tier};
use tx0_cpp::kind::{
    AMP2, BINARY_EXPR, CASE_LABEL, CONDITIONAL_EXPR, DO_STMT, FOR_STMT, FUNCTION_DEF, IF_STMT, PIPE2,
    WHILE_STMT,
};
use tx0_rule::{Context, Rule};

use super::{defined_name, info_with};
use crate::syntax::operation;

/// The complexity is one more than the number of decisions in the function: each `if`,
/// `for`, `while`, `do`, `case`, `&&`, `||` and conditional expression. It is the number of
/// paths a test has to cover to run every branch. The maximum is the parameter `max`, 25 by
/// default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "cyclomatic-complexity",
            Tier::Strict,
            &["maintainability"],
            "a function has more independent paths than the configured maximum",
            &[("max", 25, "the highest cyclomatic complexity a function may have")],
        ))
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            let nested = body.descendants().any(|n| n.kind() == FUNCTION_DEF);
            let decisions = body
                .descendants()
                .filter(|n| {
                    let kind = n.kind();
                    [IF_STMT, FOR_STMT, WHILE_STMT, DO_STMT, CASE_LABEL, CONDITIONAL_EXPR].contains(&kind)
                        || (kind == BINARY_EXPR
                            && operation(*n).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2))
                })
                .filter(|n| !nested || crate::facts::function_of(*n) == Some(def))
                .count();
            let complexity = decisions + 1;
            if i64::try_from(complexity).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` has a cyclomatic complexity of {complexity}, more than {max}"))
                .note("split the decisions into smaller functions")
                .emit();
        }
    }
}
