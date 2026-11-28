use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, COMPARE_EXPR, EQ_EQ, LITERAL, OR_KW, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::syntax::{may_vary, same_tokens, unparen};

use super::info;

/// `x == 1 or x == 2 or x == 3` repeats `x` and the operator; `x in (1, 2, 3)` tests the same
/// values and evaluates `x` once.
pub(crate) struct EqualityChainToMembership(RuleInfo);

impl EqualityChainToMembership {
    pub(crate) fn new() -> Self {
        Self(info(
            "equality-chain-to-membership",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a value is compared with `==` to several literals joined with `or`, which a membership test says at once",
        ))
    }
}

impl Default for EqualityChainToMembership {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualityChainToMembership {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(" or ") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !expr.child_tokens().any(|t| t.kind() == OR_KW)
                || expr.parent().is_some_and(|p| p.kind() == BINARY_EXPR)
            {
                continue;
            }
            let mut subjects = Vec::new();
            let mut all = true;
            let mut stack = vec![expr];
            while let Some(node) = stack.pop() {
                if node.kind() == BINARY_EXPR && node.child_tokens().any(|t| t.kind() == OR_KW) {
                    stack.extend(node.children().map(unparen));
                    continue;
                }
                let ops: Vec<_> = node.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
                let parts: Vec<_> = node.children().collect();
                match (node.kind() == COMPARE_EXPR, ops.as_slice(), parts.as_slice()) {
                    (true, [op], [subject, value])
                        if *op == EQ_EQ && (value.kind() == LITERAL || value.kind() == STRING_LIT) =>
                    {
                        subjects.push(*subject);
                    }
                    _ => all = false,
                }
            }
            if all
                && subjects.len() >= 2
                && subjects.windows(2).all(|w| same_tokens(w[0], w[1]))
                && !may_vary(subjects[0])
            {
                cx.report(expr, "a membership test with `in` compares with all these values at once").emit();
            }
        }
    }
}
