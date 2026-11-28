use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BINARY_EXPR, BLOCK, EXPR_STMT, LITERAL, MODULE_BLOCK, PREFIX_EXPR, SOURCE_FILE, STRING, TEMPLATE_EXPR,
    THIS_EXPR, VOID_KW,
};

use super::info;
use crate::syntax::{FUNCTIONS, may_vary, operation, recovered, unparen};

/// `x === 1;`, `count + 1;`, `!done;`: an expression statement whose value is computed
/// and thrown away, with no effect. Usually an assignment or a `return` was meant, as
/// `x = 1` or `return count + 1`.
///
/// Reported are comparisons, arithmetic and other binary operators, unary operators other
/// than `void`, `delete`, `++` and `--`, `this`, literals and templates, as long as
/// nothing in them calls, assigns or creates anything. Logical operators are reported only
/// when their right side has no effect either, since `ready && start()` is a common if
/// statement. Member accesses are left alone, as reading a property can run a getter on
/// purpose, and so are bare names, a common way to mark a variable as used or to check
/// that a `switch` is exhaustive, and so are the string directives such as `"use strict"` at the start of a
/// file or function. Files with syntax errors are skipped, since a syntax the parser does
/// not know can leave pieces that look like expressions.
pub(crate) struct UselessExpression(RuleInfo);

impl UselessExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "useless-expression",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an expression statement has no effect",
        ))
    }
}

impl Default for UselessExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().map(unparen) else { continue };
            if !without_effect(expr) || may_vary(expr) || directive(stmt, expr) || recovered(stmt) {
                continue;
            }
            cx.report(expr, "this expression has no effect; its value is thrown away").emit();
        }
    }
}

fn without_effect(expr: SyntaxNode<'_>) -> bool {
    let kind = expr.kind();
    if kind == BINARY_EXPR {
        return operation(expr).is_some();
    }
    if kind == PREFIX_EXPR {
        return expr.first_token().is_none_or(|t| t.kind() != VOID_KW);
    }
    [THIS_EXPR, LITERAL, TEMPLATE_EXPR].contains(&kind)
}

/// Whether a statement is a string directive: a string literal in the prologue of a file,
/// namespace or function body.
fn directive(stmt: SyntaxNode<'_>, expr: SyntaxNode<'_>) -> bool {
    if expr.kind() != LITERAL || expr.first_token().is_none_or(|t| t.kind() != STRING) {
        return false;
    }
    let Some(list) = stmt.parent() else { return false };
    let prologue = list.kind() == SOURCE_FILE
        || list.kind() == MODULE_BLOCK
        || (list.kind() == BLOCK && list.parent().is_some_and(|f| FUNCTIONS.contains(&f.kind())));
    prologue
        && list.children().take_while(|c| *c != stmt).all(|c| {
            c.kind() == EXPR_STMT
                && c.first_child().is_some_and(|e| {
                    e.kind() == LITERAL && e.first_token().is_some_and(|t| t.kind() == STRING)
                })
        })
}
