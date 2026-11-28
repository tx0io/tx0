use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, FOR_STMT, NAME_REF};

use super::info;
use crate::syntax::{Constant, constant, operation, unparen};

/// `for (i = 0; i !== n; i += 2)` stops only if `i` hits `n` exactly. With an odd `n` it
/// steps over it and runs forever. `<` or `>` stop as soon as the counter passes the
/// bound.
///
/// Reported are `for` loops whose condition compares the counter with `!==` or `!=` and
/// whose update changes it by a step other than one.
pub(crate) struct ForLoopEqualityTest(RuleInfo);

impl ForLoopEqualityTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-loop-equality-test",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `for` loop that steps by more than one tests its end with `!==`, so it can step past the end and never stop",
        ))
    }
}

impl Default for ForLoopEqualityTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForLoopEqualityTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let Some(update) = parts.iter().copied().find(|p| p.kind() == ASSIGN_EXPR) else { continue };
            let Some(step) = operation(update).filter(|o| o.operator == "+=" || o.operator == "-=") else {
                continue;
            };
            let counter = unparen(step.left);
            if counter.kind() != NAME_REF
                || matches!(constant(step.right), Some(Constant::Number(n)) if (n - 1.0).abs() < f64::EPSILON)
            {
                continue;
            }
            let Some(condition) =
                parts.iter().copied().filter_map(operation).find(|o| matches!(o.operator, "!==" | "!="))
            else {
                continue;
            };
            if crate::syntax::same_tokens(unparen(condition.left), counter)
                || crate::syntax::same_tokens(unparen(condition.right), counter)
            {
                cx.report(update, "this loop steps by more than one but stops only on exact equality").emit();
            }
        }
    }
}
