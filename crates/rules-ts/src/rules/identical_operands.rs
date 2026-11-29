use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, IDENT, MEMBER_EXPR, NAME_REF};

use super::info;
use crate::syntax::{FUNCTIONS, has_name, may_vary, one_line, operation, recovered, same_tokens, unparen};

/// `a && a`, `x < x`, `a ?? a`, `n - n`: an operator applied to the same operand twice
/// gives a fixed or redundant result, which usually means one side was meant to be
/// something else.
///
/// The operators are the logical ones, the relational ones, `-`, `/`, `%` and `^`. Left
/// out are `+` and `*`, which double and square; `&` and `|`, since `x & x` converts to a
/// 32-bit integer; the equality operators, whose use on one operand is the test for NaN
/// that `self-comparison` covers; and `instanceof` and `in`. Operands that call,
/// construct, await, yield, assign or create anything may give different values each
/// time, and operands without names are constants that read as intended. A comparison
/// inside the arguments of `expect` or of a function whose name starts with `assert` tests
/// the operator itself.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "both operands of an operator are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

const OPERATORS: [&str; 11] = ["&&", "||", "??", "<", "<=", ">", ">=", "-", "/", "%", "^"];

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !OPERATORS.contains(&op.operator) {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            // Comparing the tokens stops at the first difference, so it goes first: in a long
            // chain the left operand is the whole chain before it.
            if !same_tokens(left, right)
                || !has_name(left)
                || may_vary(left)
                || asserted(expr)
                || recovered(expr)
            {
                continue;
            }
            let operand = one_line(cx, left);
            cx.report(expr, format!("both operands of `{}` are `{operand}`", op.operator)).emit();
        }
    }
}

/// Whether an expression is among the arguments of `expect`, or of a function or method
/// whose name starts with `assert`.
pub(crate) fn asserted(expr: SyntaxNode<'_>) -> bool {
    expr.ancestors().take_while(|a| !FUNCTIONS.contains(&a.kind())).filter(|a| a.kind() == CALL_EXPR).any(
        |call| {
            let Some(callee) = call.first_child() else { return false };
            let name = match callee.kind() {
                k if k == NAME_REF => callee.first_token(),
                k if k == MEMBER_EXPR => callee.last_token().filter(|t| t.kind() == IDENT),
                _ => None,
            };
            name.is_some_and(|n| n.text() == b"expect" || n.text().starts_with(b"assert"))
        },
    )
}
