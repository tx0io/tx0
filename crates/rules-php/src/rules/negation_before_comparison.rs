use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::operation;

rule! {
    /// `!$count == 0` or `!$a < $b`: `!` binds tighter than the comparison, so the code
    /// compares the negated boolean, not the value. `!($count == 0)` or `$count != 0`
    /// says what was meant.
    NegationBeforeComparison,
    "negation-before-comparison",
    Default,
    Error,
    ["bug"],
    "`!` applies to the left operand of a comparison instead of the comparison",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains('!') {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2 | LT | GT | LT_EQ | GT_EQ) {
            continue;
        }
        let negated =
            op.left.kind() == PREFIX_EXPR && op.left.first_token().is_some_and(|t| t.kind() == BANG);
        // `!$x === true` compares a boolean on purpose, if clumsily.
        let with_bool = crate::syntax::literal_keyword(op.right).is_some_and(|k| k != NULL_KW);
        if negated && !with_bool {
            found.push((expr, op.left));
        }
    }
    for (expr, left) in found {
        cx.report(left, "`!` negates only the left operand of this comparison")
            .label(expr, "the comparison")
            .note("put the comparison in parentheses after `!`, or use the opposite operator")
            .emit();
    }
}
