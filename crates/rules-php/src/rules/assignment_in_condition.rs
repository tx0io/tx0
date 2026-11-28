use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{condition, unparen};

rule! {
    /// `if ($user = find($id))`: an assignment used as the condition of an `if` reads like
    /// a mistyped comparison, and a reader has to check which was meant. Assigning first
    /// and testing after says it plainly. Loops that read until the end, as
    /// `while ($row = fetch())`, are a common idiom and are left alone.
    AssignmentInCondition,
    "assignment-in-condition",
    Strict,
    Note,
    ["style"],
    "a variable is assigned in the condition of an `if`",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(IF_STMT).chain(cx.nodes_of(ELSEIF_CLAUSE)) {
        let Some(cond) = condition(stmt) else { continue };
        let mut work = vec![cond];
        while let Some(node) = work.pop() {
            let node = unparen(node);
            match node.kind() {
                ASSIGN_EXPR => found.push(node),
                BINARY_EXPR
                    if node
                        .child_tokens()
                        .next()
                        .is_some_and(|t| matches!(t.kind(), AMP2 | PIPE2 | AND_KW | OR_KW)) =>
                {
                    work.extend(node.children());
                }
                PREFIX_EXPR => work.extend(node.first_child()),
                _ => {}
            }
        }
    }
    for node in found {
        cx.report(node, "a variable is assigned inside this condition")
            .note("assign before the `if` and test the variable")
            .emit();
    }
}
