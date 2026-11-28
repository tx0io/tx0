use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BINARY_EXPR, FOR_STMT, FOR_UPDATE, INT_LITERAL, LITERAL, MINUS2, NAME_REF, PLUS2, POSTFIX_EXPR,
    PREFIX_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, same_tokens, unparen};

/// `for (int i = 0; i < n; i--)` counts away from `n`: the loop runs until the counter
/// overflows, or forever. The update was meant to go the other way.
pub(crate) struct WrongLoopDirection(RuleInfo);

impl WrongLoopDirection {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrong-loop-direction",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `for` loop moves its counter away from the bound of its condition",
        ))
    }
}

impl Default for WrongLoopDirection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WrongLoopDirection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(cond) = stmt.children().find(|c| c.kind() == BINARY_EXPR) else { continue };
            let Some(update) = stmt.child(FOR_UPDATE) else { continue };
            let Some(op) = operation(cond) else { continue };
            let [step] = update.children().collect::<Vec<_>>()[..] else { continue };
            let Some((counter, up)) = step_direction(step) else { continue };
            let (bound_is_upper, var) = match op.operator {
                "<" | "<=" => (true, op.left),
                ">" | ">=" => (false, op.left),
                _ => continue,
            };
            if !same_tokens(unparen(var), counter) || var.kind() != NAME_REF {
                continue;
            }
            if bound_is_upper != up {
                let shown = one_line(cx, step);
                cx.report(step, format!("`{shown}` moves the counter away from the bound in the condition"))
                    .label(cond, "the condition")
                    .emit();
            }
        }
    }
}

/// The counter a step changes and whether it goes up: `i++`, `--i`, `i += 1`, `i -= 2`.
fn step_direction(step: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, bool)> {
    let kind = step.kind();
    if kind == POSTFIX_EXPR || kind == PREFIX_EXPR {
        let operand = step.first_child()?;
        let token = step.child_tokens().next()?;
        return match token.kind() {
            k if k == PLUS2 => Some((operand, true)),
            k if k == MINUS2 => Some((operand, false)),
            _ => None,
        };
    }
    let op = operation(step)?;
    let amount = op.right.first_token()?;
    if op.right.kind() != LITERAL || amount.kind() != INT_LITERAL || amount.text() == b"0" {
        return None;
    }
    match op.operator {
        "+=" => Some((op.left, true)),
        "-=" => Some((op.left, false)),
        _ => None,
    }
}
