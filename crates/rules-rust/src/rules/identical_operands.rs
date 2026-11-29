use tx0_rule::Context;
use tx0_rust::kind::{BIN_EXPR, CAST_EXPR, LITERAL, PAREN_EXPR, PATH, PATH_EXPR, PREFIX_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{is_type, may_vary, operation, path_text, recovered, same_tokens};

declare! {
    /// `a == a`, `x - x`, `done && done`: an operator applied to two copies of the same
    /// expression gives a constant or one of its operands, and usually stands for a
    /// comparison with something else, often a field of another value written in a hurry,
    /// as `self.x == self.x` for `self.x == other.x`.
    ///
    /// Operands that call functions, methods or macros, or contain blocks, can give different
    /// values each time and are left alone, and so are operands made of literals and
    /// constants only, as `u64::MAX % u64::MAX`, which tests write on purpose.
    IdenticalOperands, "identical-operands", Default, Warning, ["bug"],
    "both operands of a binary operator are the same expression"
}

/// Operators for which equal operands are a mistake: comparisons, logic, and the bitwise
/// and arithmetic operators that give a constant or the operand itself.
const OPERATORS: [&str; 14] = ["==", "!=", "<", "<=", ">", ">=", "&&", "||", "&", "|", "^", "-", "/", "%"];

/// Whether an expression is made of literals and paths to constants only: names whose last
/// segment has no lowercase letter.
fn constant(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).all(|n| match n.kind() {
        PATH_EXPR => {
            path_text(n).rsplit("::").next().is_some_and(|last| !last.bytes().any(|b| b.is_ascii_lowercase()))
        }
        PATH | LITERAL | BIN_EXPR | PREFIX_EXPR | PAREN_EXPR | CAST_EXPR => true,
        k => is_type(k) || n.ancestors().any(|a| is_type(a.kind())),
    })
}

impl IdenticalOperands {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !OPERATORS.contains(&op.operator) || !same_tokens(op.left, op.right) || may_vary(op.left) {
                continue;
            }
            if recovered(expr) || constant(op.left) {
                continue;
            }
            let operand = one_line_cut(cx, op.left);
            let operator = op.operator;
            cx.report(expr, format!("both sides of `{operator}` are `{operand}`"))
                .note("one side was probably meant to be something else")
                .emit();
        }
    }
}
