use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ, LITERAL, NAME};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{operator, unparen};

/// `if nil == err` or `if "admin" == role`: putting the constant first guards against
/// assigning by mistake in languages where `=` is allowed in a condition, which Go
/// rejects anyway. In Go it only reverses the usual reading order, the variable first.
///
/// Reported are comparisons with `==` or `!=` whose left operand is a literal or the
/// predeclared `nil`, `true` or `false`, and whose right operand is not. The fix swaps the
/// operands, which keeps the result, so it is safe.
pub(crate) struct YodaCondition(RuleInfo);

impl YodaCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "yoda-condition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a comparison puts the constant before the value it tests",
        ))
    }
}

impl Default for YodaCondition {
    fn default() -> Self {
        Self::new()
    }
}

fn constant(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL
        || (node.kind() == NAME && matches!(scopes.resolve(node), Target::Builtin("nil" | "true" | "false")))
}

impl Rule for YodaCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr).filter(|op| *op == EQ_EQ || *op == BANG_EQ) else { continue };
            let operands: Vec<_> = expr.children().collect();
            let [left, right] = operands.as_slice() else { continue };
            if !constant(&scopes, *left) || constant(&scopes, *right) {
                continue;
            }
            let symbol = if op == EQ_EQ { "==" } else { "!=" };
            let swapped = format!("{} {symbol} {}", cx.text_of(*right), cx.text_of(*left));
            let shown = cx.text_of(*left).to_owned();
            cx.report(expr, format!("the constant `{shown}` comes before the value it is compared with"))
                .fix(Applicability::Safe, "swap the operands", vec![replace(expr, swapped)])
                .emit();
        }
    }
}
