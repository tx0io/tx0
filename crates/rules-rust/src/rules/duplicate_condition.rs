use tx0_rule::Context;
use tx0_rust::kind::IF_EXPR;
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{may_vary, same_tokens};

declare! {
    /// `if a { .. } else if a { .. }`: the second branch can never run, since the first
    /// condition already took every case where it holds. The second condition was meant to
    /// test something else.
    ///
    /// Conditions that call functions or methods may change between the tests and are left
    /// alone.
    DuplicateCondition, "duplicate-condition", Default, Warning, ["bug"],
    "a condition in an `else if` chain repeats an earlier one"
}

impl DuplicateCondition {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            // Start at the head of each chain.
            if expr.parent().is_some_and(|p| p.kind() == IF_EXPR) {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut link = Some(expr);
            while let Some(current) = link {
                let Some(condition) = current.first_child() else { break };
                if let Some(earlier) = seen.iter().find(|e| same_tokens(**e, condition)) {
                    if !may_vary(condition) {
                        let text = one_line_cut(cx, condition);
                        cx.report(condition, format!("`{text}` was already tested in this chain"))
                            .label(*earlier, "tested first here")
                            .note("this branch never runs")
                            .emit();
                    }
                } else {
                    seen.push(condition);
                }
                link = current.children().nth(2).filter(|c| c.kind() == IF_EXPR);
            }
        }
    }
}
