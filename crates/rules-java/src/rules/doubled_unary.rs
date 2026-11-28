use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{BANG, MINUS, PLUS, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::syntax::one_line;

/// `!!ready` and `- -n` apply an operator twice, which cancels out: the value is the
/// operand itself. Usually one operator was typed twice, or the operand was meant to
/// change. `~~x` is left alone: code compiled to JavaScript uses it to force a 32-bit
/// integer.
pub(crate) struct DoubledUnary(RuleInfo);

impl DoubledUnary {
    pub(crate) fn new() -> Self {
        Self(info(
            "doubled-unary",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a unary `!`, `-` or `+` is applied twice in a row and cancels out",
        ))
    }
}

impl Default for DoubledUnary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubledUnary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PREFIX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for outer in cx.nodes_of(PREFIX_EXPR) {
            let Some(op) = outer.first_token().map(tx0_syntax::SyntaxToken::kind) else { continue };
            if ![BANG, MINUS, PLUS].contains(&op) {
                continue;
            }
            let Some(inner) = outer.first_child().filter(|i| i.kind() == PREFIX_EXPR) else { continue };
            if inner.first_token().map(tx0_syntax::SyntaxToken::kind) != Some(op) {
                continue;
            }
            if outer.parent().is_some_and(|p| {
                p.kind() == PREFIX_EXPR && p.first_token().map(tx0_syntax::SyntaxToken::kind) == Some(op)
            }) {
                continue;
            }
            let Some(operand) = inner.first_child() else { continue };
            let text = one_line(cx, outer);
            let fix = if op == BANG { Some(replace(outer, cx.text_of(operand).to_owned())) } else { None };
            let report =
                cx.report(outer, format!("`{text}` applies the same operator twice, which cancels out"));
            let report = match fix {
                Some(edit) => report.fix(Applicability::Unsafe, "drop both operators", vec![edit]),
                None => report,
            };
            report.emit();
        }
    }
}
