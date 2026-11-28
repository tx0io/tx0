use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, MATCH_ARM, MATCH_ARM_LIST, MATCH_EXPR, MATCH_GUARD, TUPLE_EXPR, WILDCARD_PAT};
use tx0_syntax::SyntaxNode;

use crate::syntax::{block_items, commented, report_at};

declare! {
    /// A `match` with one arm that does something and `_ => {}` is an `if let`, which says
    /// that only one case matters without the empty arm.
    SingleArmMatch, "single-arm-match", Strict, Note, ["style"],
    "a `match` has one arm and an empty catch-all arm"
}

fn empty(body: SyntaxNode<'_>) -> bool {
    (body.kind() == BLOCK && block_items(body).next().is_none())
        || (body.kind() == TUPLE_EXPR && body.children().next().is_none())
}

impl SingleArmMatch {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(MATCH_EXPR) {
            let Some(list) = expr.child(MATCH_ARM_LIST) else { continue };
            let arms: Vec<_> = list.children().filter(|c| c.kind() == MATCH_ARM).collect();
            let [first, second] = arms.as_slice() else { continue };
            if first.child(MATCH_GUARD).is_some()
                || second.first_child().is_none_or(|p| p.kind() != WILDCARD_PAT)
            {
                continue;
            }
            let Some(body) = second.children().last() else { continue };
            if !empty(body) || first.first_child().is_some_and(|p| p.kind() == WILDCARD_PAT) {
                continue;
            }
            if second.tokens().any(commented) || list.last_token().is_some_and(commented) {
                continue;
            }
            let Some(keyword) = expr.first_token() else { continue };
            report_at(cx, keyword, "this `match` with one meaningful arm is an `if let`").emit();
        }
    }
}
