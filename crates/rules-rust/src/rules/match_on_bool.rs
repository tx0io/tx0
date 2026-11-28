use tx0_rule::Context;

use crate::syntax::report_at;
use tx0_rust::kind::{
    FALSE_KW, LITERAL_PAT, MATCH_ARM, MATCH_ARM_LIST, MATCH_EXPR, MATCH_GUARD, TRUE_KW, WILDCARD_PAT,
};

declare! {
    /// `match done { true => a, false => b }` is `if done { a } else { b }`. The `if` is
    /// the form readers expect for a boolean.
    MatchOnBool, "match-on-bool", Strict, Note, ["style"],
    "a `match` on a boolean has arms for `true` and `false`"
}

impl MatchOnBool {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(MATCH_EXPR) {
            let Some(list) = expr.child(MATCH_ARM_LIST) else { continue };
            let arms: Vec<_> = list.children().filter(|c| c.kind() == MATCH_ARM).collect();
            if arms.len() != 2 || arms.iter().any(|a| a.child(MATCH_GUARD).is_some()) {
                continue;
            }
            let is_bool = |arm: &tx0_syntax::SyntaxNode<'_>| {
                arm.first_child().is_some_and(|p| {
                    p.kind() == LITERAL_PAT
                        && p.tokens().next().is_some_and(|t| t.kind() == TRUE_KW || t.kind() == FALSE_KW)
                })
            };
            let is_wild = |arm: &tx0_syntax::SyntaxNode<'_>| {
                arm.first_child().is_some_and(|p| p.kind() == WILDCARD_PAT)
            };
            if is_bool(&arms[0])
                && (is_bool(&arms[1]) || is_wild(&arms[1]))
                && let Some(keyword) = expr.first_token()
            {
                report_at(cx, keyword, "this `match` on a boolean is an `if`").emit();
            }
        }
    }
}
