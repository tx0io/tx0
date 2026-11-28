use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, IF_EXPR, LET_EXPR};

use crate::syntax::{block_items, recovered, report_at, same_tokens};

declare! {
    /// `if c { a() } else { a() }` does the same thing either way: the condition decides
    /// nothing. One of the branches was usually meant to differ, after a copy and paste.
    ///
    /// Empty branches are left to other rules, and so are branches of `if let`, where the
    /// same names can refer to the pattern's bindings in one branch and to other variables
    /// in the other.
    IdenticalBranches, "identical-branches", Default, Warning, ["bug"],
    "both branches of an `if` are the same"
}

impl IdenticalBranches {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let mut children = expr.children().skip(1);
            let (Some(then), Some(otherwise)) = (children.next(), children.next()) else { continue };
            if then.kind() != BLOCK || otherwise.kind() != BLOCK || block_items(then).next().is_none() {
                continue;
            }
            // With `if let`, the same names in both branches may be different bindings.
            if expr
                .first_child()
                .is_some_and(|c| c.kind() == LET_EXPR || c.descendants().any(|d| d.kind() == LET_EXPR))
            {
                continue;
            }
            // With `if let`, the same names in both branches may be different bindings.
            if expr
                .first_child()
                .is_some_and(|c| c.kind() == LET_EXPR || c.descendants().any(|d| d.kind() == LET_EXPR))
            {
                continue;
            }
            // With `if let`, the same names in both branches may be different bindings.
            if expr
                .first_child()
                .is_some_and(|c| c.kind() == LET_EXPR || c.descendants().any(|d| d.kind() == LET_EXPR))
            {
                continue;
            }
            if same_tokens(then, otherwise) && !recovered(expr) {
                let Some(keyword) = expr.first_token() else { continue };
                report_at(cx, keyword, "both branches of this `if` are the same")
                    .label(otherwise, "the same as the first branch")
                    .emit();
            }
        }
    }
}
