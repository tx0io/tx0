use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, ARROW_FUNCTION, BINARY_EXPR, FUNCTION_EXPR, OBJECT_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `<`, `>`, `<=` and `>=` convert their operands to numbers or strings. `undefined`
/// converts to `NaN`, for which every comparison is false, and objects and functions
/// compare by their string forms, such as `"[object Object]"`.
///
/// Reported are relational comparisons with an operand that is `undefined`, an object or
/// array literal, or a function.
pub(crate) struct ComparisonWithNonNumber(RuleInfo);

impl ComparisonWithNonNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-with-non-number",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a relational comparison has `undefined`, an object or array literal or a function as an operand, so it is always false or meaningless",
        ))
    }
}

impl Default for ComparisonWithNonNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonWithNonNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::syntax::flow_file(cx.text()) {
            return;
        }
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| matches!(o.operator, "<" | ">" | "<=" | ">=")) else {
                continue;
            };
            if crate::syntax::recovered(expr) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let bad = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                scopes.global(n) == Some("undefined")
                    || [OBJECT_EXPR, ARRAY_EXPR, ARROW_FUNCTION, FUNCTION_EXPR].contains(&n.kind())
            };
            if bad(op.left) || bad(op.right) {
                cx.report(expr, "this comparison has an operand that is not a number, so it is meaningless")
                    .emit();
            }
        }
    }
}
