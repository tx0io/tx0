use tx0_c::kind::{
    AMP2, BINARY_EXPR, CASE_KW, CASE_LABEL, CONDITIONAL_EXPR, DO_KW, DO_STMT, FOR_KW, FOR_STMT, FUNCTION_DEF,
    IF_KW, IF_STMT, PIPE2, QUESTION, WHILE_KW, WHILE_STMT,
};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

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

/// The first token of each kind of decision: `if`, `for`, `while`, `do`, `case`, the `?` of a
/// conditional and the operators `&&` and `||`.
const DECISION_TOKENS: [tx0_syntax::SyntaxKind; 8] =
    [IF_KW, FOR_KW, WHILE_KW, DO_KW, CASE_KW, QUESTION, AMP2, PIPE2];

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            // Each decision has a token of its own among these, so the count of the tokens
            // bounds the complexity from above.
            let tokens = body.tree().tokens();
            let bound =
                body.token_ids().filter(|&i| DECISION_TOKENS.contains(&tokens[i as usize].kind)).count();
            if i64::try_from(bound + 1).unwrap_or(i64::MAX) <= max {
                continue;
            }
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
