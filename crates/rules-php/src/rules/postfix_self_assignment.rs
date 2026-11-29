use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{same_tokens_any_case, unparen};

rule! {
    /// `$i = $i++;`: the postfix increment returns the old value, which the assignment then
    /// writes back, so `$i` does not change. `$i++` alone, or `$i = $i + 1`, was meant.
    PostfixSelfAssignment,
    "postfix-self-assignment",
    Default,
    Error,
    ["bug"],
    "a variable is assigned its own postfix increment or decrement",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("++") && !cx.text().contains("--") {
        return;
    }
    let mut found = Vec::new();
    for assign in cx.nodes_of(ASSIGN_EXPR) {
        if assign.child_tokens().next().is_none_or(|t| t.kind() != EQ) {
            continue;
        }
        let mut children = assign.children();
        let (Some(target), Some(value)) = (children.next(), children.next()) else { continue };
        let value = unparen(value);
        if value.kind() == POSTFIX_EXPR
            && value.first_child().is_some_and(|inner| same_tokens_any_case(inner, target))
        {
            found.push(assign);
        }
    }
    for assign in found {
        cx.report(assign, "the variable gets its old value back").note("write the increment alone").emit();
    }
}
