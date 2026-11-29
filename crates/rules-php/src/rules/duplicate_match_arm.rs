use tx0_php::kind::{DEFAULT_KW, MATCH_ARM, MATCH_EXPR};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{may_vary, same_tokens_any_case, snippet};

rule! {
    /// `match ($s) { 'a' => 1, 'b' => 2, 'a' => 3 }`: `match` takes the first arm whose
    /// condition is identical, so a later arm with the same condition never runs. It was
    /// meant for another value.
    DuplicateMatchArm,
    "duplicate-match-arm",
    Default,
    Error,
    ["bug"],
    "a `match` arm repeats a condition of an earlier arm",
}

fn check(cx: &mut Context<'_>) {
    if cx.nodes_of(MATCH_EXPR).next().is_none() {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(MATCH_EXPR) {
        let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
        for arm in expr.children().filter(|c| c.kind() == MATCH_ARM) {
            if arm.child_tokens().any(|t| t.kind() == DEFAULT_KW) {
                continue;
            }
            let conditions: Vec<_> = arm.children().collect();
            // The last child is the result.
            for condition in &conditions[..conditions.len().saturating_sub(1)] {
                if may_vary(*condition) {
                    continue;
                }
                if seen.iter().any(|s| same_tokens_any_case(*s, *condition)) {
                    found.push(*condition);
                } else {
                    seen.push(*condition);
                }
            }
        }
    }
    for condition in found {
        let text = snippet(condition);
        cx.report(condition, format!("an earlier arm already matches `{text}`")).emit();
    }
}
