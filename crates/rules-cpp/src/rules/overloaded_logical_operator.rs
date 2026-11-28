use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP2, COMMA, FUNCTION_DECLARATOR, OPERATOR_NAME, PIPE2, QUALIFIED_NAME};
use tx0_rule::{Context, Rule};

use super::info;

/// The built-in `&&` and `||` skip their right operand when the left decides the result, and
/// the built-in comma evaluates left to right. Overloads are ordinary function calls that
/// evaluate both operands, which surprises readers of `a && b`.
pub(crate) struct OverloadedLogicalOperator(RuleInfo);

impl OverloadedLogicalOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "overloaded-logical-operator",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`operator&&`, `operator||` or `operator,` is overloaded, which loses the evaluation order and short-circuiting of the built-in operator",
        ))
    }
}

impl Default for OverloadedLogicalOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverloadedLogicalOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("operator") {
            return;
        }
        for name in cx.nodes_of(OPERATOR_NAME) {
            let declared =
                name.parent().is_some_and(|p| p.kind() == FUNCTION_DECLARATOR || p.kind() == QUALIFIED_NAME);
            let Some(op) = name.child_tokens().nth(1) else { continue };
            if !declared || ![AMP2, PIPE2, COMMA].contains(&op.kind()) || name.child_tokens().count() != 2 {
                continue;
            }
            let written = String::from_utf8_lossy(op.text());
            cx.report(name, format!("`operator{written}` is overloaded and evaluates both operands"))
                .note("use a named function, so that calls do not read like the built-in operator")
                .emit();
        }
    }
}
