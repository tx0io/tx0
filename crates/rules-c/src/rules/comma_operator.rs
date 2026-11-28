use tx0_c::kind::{BINARY_EXPR, COMMA, FOR_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `a = 1, b = 2;` or `return close(fd), -1;`: the comma operator evaluates its left
/// operand only for its effects and is easily mistaken for the comma between arguments or
/// declarators. Outside the head of a `for` loop, two statements say the same.
pub(crate) struct CommaOperator(RuleInfo);

impl CommaOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "comma-operator",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "two expressions are joined with the comma operator outside the head of a `for`",
        ))
    }
}

impl Default for CommaOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommaOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == COMMA))
            // The outermost comma of a chain only.
            .filter(|e| {
                e.parent()
                    .is_none_or(|p| p.kind() != BINARY_EXPR || operation(p).is_none_or(|o| o.op() != COMMA))
            })
            .filter(|e| e.parent().is_none_or(|p| p.kind() != FOR_STMT))
            .collect();
        for expr in found {
            if !super::as_written(&scopes, expr) {
                continue;
            }
            let Some(op) = operation(expr) else { continue };
            let range = op.operator.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(expr),
                "the comma operator joins two expressions here",
            )
            .emit();
        }
    }
}
