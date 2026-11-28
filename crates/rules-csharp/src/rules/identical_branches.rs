use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, BREAK_STMT, CONDITIONAL_EXPR, CONTINUE_STMT, IF_STMT, RETURN_STMT, THROW_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, TriviaClass};

use super::info;
use crate::syntax::{has_name, one_line, recovered, report_token, same_tokens};

/// When `if (c) { a(); } else { a(); }` or `c ? x : x` does the same on both sides, the
/// condition decides nothing. Either one branch was meant to differ or the condition is
/// superfluous. Empty branches and single `return`, `break` and `continue` statements, which
/// are often repeated on purpose for symmetry, are left alone.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the two branches of an `if` or a conditional expression are the same",
        ))
    }
}

impl Default for IdenticalBranches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let branches: Vec<SyntaxNode<'_>> = stmt.children().skip(1).collect();
            let [then, other] = branches.as_slice() else { continue };
            if other.kind() == IF_STMT
                || !same_tokens(*then, *other)
                || trivial(*then)
                || recovered(stmt)
                || annotated(*then)
                || annotated(*other)
            {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            report_token(cx, keyword, stmt, "both branches of this `if` are the same")
                .label(*other, "the same as this")
                .note("one branch was probably meant to differ, or the condition is superfluous")
                .emit();
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [_, a, b] = parts.as_slice() else { continue };
            if same_tokens(*a, *b) && has_name(*a) {
                let shown = one_line(cx, *a);
                cx.report(expr, format!("both results of this conditional are `{shown}`")).emit();
            }
        }
    }
}

/// Whether a branch is empty or a lone jump, which is often repeated on purpose.
fn trivial(branch: SyntaxNode<'_>) -> bool {
    let inner = if branch.kind() == BLOCK {
        let statements: Vec<_> = branch.children().collect();
        match statements.as_slice() {
            [] => return true,
            [one] => *one,
            _ => return false,
        }
    } else {
        branch
    };
    [RETURN_STMT, BREAK_STMT, CONTINUE_STMT, THROW_STMT].contains(&inner.kind())
}

/// Whether a branch holds a comment, a directive or inactive text, which says that its
/// likeness to the other branch is known or that it differs under another configuration.
fn annotated(branch: SyntaxNode<'_>) -> bool {
    branch.tokens().any(|t| t.leading_trivia().any(|p| p.class() != TriviaClass::Whitespace))
}
