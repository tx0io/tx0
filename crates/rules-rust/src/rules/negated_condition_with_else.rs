use tx0_rule::Context;
use tx0_rust::kind::{BANG, BLOCK, IF_EXPR, PREFIX_EXPR};

use crate::syntax::operation;

declare! {
    /// `if !ready { a } else { b }` reads more easily as `if ready { b } else { a }`: the
    /// negation, and the "not not" of the else branch, go away.
    NegatedConditionWithElse, "negated-condition-with-else", Strict, Note, ["style"],
    "an `if` with an `else` branch tests a negated condition"
}

impl NegatedConditionWithElse {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let children: Vec<_> = expr.children().collect();
            let [condition, _, otherwise] = children.as_slice() else { continue };
            if otherwise.kind() != BLOCK || expr.parent().is_some_and(|p| p.kind() == IF_EXPR) {
                continue;
            }
            let negated = (condition.kind() == PREFIX_EXPR
                && condition.first_token().is_some_and(|t| t.kind() == BANG))
                || operation(*condition).is_some_and(|op| op.operator == "!=");
            if negated {
                cx.report(*condition, "this condition is negated although the `if` has an `else`")
                    .note("swap the branches and drop the negation")
                    .emit();
            }
        }
    }
}
