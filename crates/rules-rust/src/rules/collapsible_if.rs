use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, IF_EXPR, LET_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{commented, report_at, sole_expression};

declare! {
    /// `if a { if b { .. } }` without `else` on either is `if a && b { .. }`, and
    /// `else { if b { .. } }` is `else if b { .. }`. The nested form adds a level of
    /// indentation for nothing.
    CollapsibleIf, "collapsible-if", Strict, Warning, ["style"],
    "an `if` is the only content of another `if` or `else` and could be merged with it"
}

fn has_let(condition: SyntaxNode<'_>) -> bool {
    condition.kind() == LET_EXPR || condition.descendants().any(|d| d.kind() == LET_EXPR)
}

impl CollapsibleIf {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let children: Vec<SyntaxNode<'_>> = expr.children().collect();
            match children.as_slice() {
                [condition, then] if then.kind() == BLOCK => {
                    let Some(inner) = sole_expression(*then).filter(|i| i.kind() == IF_EXPR) else {
                        continue;
                    };
                    if inner.children().count() != 2
                        || has_let(*condition)
                        || inner.first_child().is_some_and(has_let)
                    {
                        continue;
                    }
                    let (Some(keyword), Some(close)) = (inner.first_token(), then.last_token()) else {
                        continue;
                    };
                    if commented(keyword) || commented(close) {
                        continue;
                    }
                    report_at(cx, keyword, "this `if` can be merged into the one around it with `&&`").emit();
                }
                [_, _, otherwise] if otherwise.kind() == BLOCK => {
                    let Some(inner) = sole_expression(*otherwise).filter(|i| i.kind() == IF_EXPR) else {
                        continue;
                    };
                    let (Some(keyword), Some(close)) = (inner.first_token(), otherwise.last_token()) else {
                        continue;
                    };
                    if commented(keyword) || commented(close) {
                        continue;
                    }
                    report_at(cx, keyword, "this `if` can be written as `else if`").emit();
                }
                _ => {}
            }
        }
    }
}
