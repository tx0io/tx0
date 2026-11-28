use tx0_c::kind::{
    AMP, BANG, BINARY_EXPR, CARET, COMMA, EQ2, EXPR_STMT, GT, GT_EQ, GT2, LT, LT_EQ, LT2, MINUS, NEQ,
    PERCENT, PIPE, PLUS, PREFIX_EXPR, SLASH, STAR, TILDE,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, names_resolve};
use crate::scope::Scopes;
use crate::syntax::{may_vary, operation, unparen};

/// `x == 0;` or `count + 1;`: the statement computes a value and does nothing with it,
/// so it has no effect. A comparison often stands where an assignment was meant.
///
/// The expression must be a comparison, arithmetic or a negation without calls,
/// assignments or increments, whose names all refer to declarations in the file; a
/// dereference alone, which may read a device register, and the value at the end of a
/// statement expression are left alone, and so is a statement that is not in a block, and
/// every statement of a file with syntax errors.
pub(crate) struct ExpressionWithoutEffect(RuleInfo);

impl ExpressionWithoutEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "expression-without-effect",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an expression statement computes a value and throws it away",
        ))
    }
}

impl Default for ExpressionWithoutEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpressionWithoutEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        // A file the parser could not read is often not C at all, as pseudo-code in a sample.
        if !cx.tree().errors().is_empty() {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            // A statement of a block; a body of an `if` without braces may be what is left
            // of a macro the parser could not read, as in `if DEB(x) !y;`.
            if stmt.parent().is_none_or(|p| p.kind() != tx0_c::kind::COMPOUND_STMT) {
                continue;
            }
            let Some(expr) = stmt.first_child().map(unparen) else { continue };
            let pointless = if expr.kind() == BINARY_EXPR {
                operation(expr).is_some_and(|o| {
                    [
                        EQ2, NEQ, LT, GT, LT_EQ, GT_EQ, PLUS, MINUS, STAR, SLASH, PERCENT, LT2, GT2, AMP,
                        PIPE, CARET,
                    ]
                    .contains(&o.op())
                        && o.op() != COMMA
                })
            } else {
                expr.kind() == PREFIX_EXPR
                    && expr.first_token().is_some_and(|t| [MINUS, BANG, TILDE].contains(&t.kind()))
            };
            // The last statement of a statement expression is its value.
            let value_of_block = stmt.next_sibling().is_none()
                && stmt
                    .parent()
                    .and_then(tx0_syntax::SyntaxNode::parent)
                    .is_some_and(|p| p.kind() == tx0_c::kind::STMT_EXPR);
            if !pointless
                || value_of_block
                || may_vary(expr)
                || !names_resolve(&scopes, expr)
                || !as_written(&scopes, stmt)
            {
                continue;
            }
            let comparison = operation(expr).is_some_and(|o| o.op() == EQ2);
            let report = cx.report(expr, "the value of this expression is not used");
            if comparison {
                report.note("`==` compares; `=` assigns").emit();
            } else {
                report.emit();
            }
        }
    }
}
