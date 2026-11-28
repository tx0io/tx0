use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, COMPARE_EXPR, GT, GT_EQ, LT, LT_EQ};
use tx0_rule::{Context, Rule};

use crate::syntax::{If, same_tokens, unparen};

use super::info;

/// `if x > best: best = x` keeps the larger of two values, which is `best = max(best, x)`; the
/// same with `<` is `min`. The builtin names the intent.
pub(crate) struct ConditionalMaxMin(RuleInfo);

impl ConditionalMaxMin {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-max-min",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an `if` only replaces a variable when another value is larger or smaller, which `max` or `min` says directly",
        ))
    }
}

impl Default for ConditionalMaxMin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalMaxMin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(tx0_python::kind::IF_STMT) {
            let Some(chain) = If::of(stmt) else { continue };
            let ([(condition, block)], None) = (chain.branches.as_slice(), chain.otherwise) else { continue };
            let condition = unparen(*condition);
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            if condition.kind() != COMPARE_EXPR || only.kind() != ASSIGN_STMT {
                continue;
            }
            let ops: Vec<_> = condition.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
            let [op] = ops.as_slice() else { continue };
            if ![GT, GT_EQ, LT, LT_EQ].contains(op) {
                continue;
            }
            let sides: Vec<_> = condition.children().collect();
            let assigned: Vec<_> = only.children().collect();
            let ([left, right], [target, value]) = (sides.as_slice(), assigned.as_slice()) else { continue };
            let keeps = same_tokens(*left, *value) && same_tokens(*right, *target)
                || same_tokens(*left, *target) && same_tokens(*right, *value);
            if keeps && target.kind() == tx0_python::kind::NAME {
                cx.report(
                    stmt.first_child().unwrap_or(stmt),
                    "this `if` keeps the larger or smaller value; `max` or `min` says so",
                )
                .emit();
            }
        }
    }
}
