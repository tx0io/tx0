use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BANG, BINARY_EXPR, PREFIX_EXPR};

use super::info;
use crate::syntax::{Constant, constant, flow_file, operation, recovered, token_span, unparen};

/// `if (a > 0 | b > 0)`, `ok = isValid(x) & isReady`: `|` and `&` on two boolean operands
/// give `0` or `1` and evaluate both sides, where `||` and `&&` would give a boolean and
/// stop early. With comparisons on both sides, the bitwise operator is a typo.
///
/// Reported are `|` and `&` whose two operands are both comparisons, negations or boolean
/// literals. Files marked `@flow` are left alone: their type arguments, as in
/// `useRef<Node | null>(null)`, read as comparisons. The fix to `||` or `&&` skips the right side when the left decides, which
/// changes behaviour if it has effects, and is unsafe.
pub(crate) struct BitwiseLogic(RuleInfo);

impl BitwiseLogic {
    pub(crate) fn new() -> Self {
        Self(info(
            "bitwise-logic",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`|` or `&` combines two boolean conditions where `||` or `&&` was meant",
        ))
    }
}

impl Default for BitwiseLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BitwiseLogic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let logical = match op.operator {
                "|" => "||",
                "&" => "&&",
                _ => continue,
            };
            if !boolean(op.left) || !boolean(op.right) || flow_file(cx.text()) || recovered(expr) {
                continue;
            }
            cx.report(expr, format!("`{}` on two conditions; did you mean `{logical}`?", op.operator))
                .fix(
                    Applicability::Unsafe,
                    format!("use `{logical}`"),
                    vec![Edit { span: token_span(op.token), replacement: logical.to_owned() }],
                )
                .emit();
        }
    }
}

/// Whether an expression certainly gives a boolean: a comparison, a negation or a boolean
/// literal.
fn boolean(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if matches!(constant(expr), Some(Constant::Bool(_))) {
        return true;
    }
    if expr.kind() == PREFIX_EXPR {
        return expr.first_token().is_some_and(|t| t.kind() == BANG);
    }
    operation(expr).is_some_and(|op| {
        matches!(op.operator, "==" | "===" | "!=" | "!==" | "<" | "<=" | ">" | ">=" | "instanceof" | "in")
    })
}
