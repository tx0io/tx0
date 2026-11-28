use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BINARY_EXPR, EQ2, EQ3, NEQ, TRUE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{literal_keyword, operation};

/// `if ($done == true)` and `$x === true`: comparing with `true` adds nothing to a value
/// that is already a boolean, and a loose comparison with `true` or `false` hides what
/// the value really is. `=== false`, which tells `false` from `0` and `''`, is left alone.
pub(crate) struct BooleanLiteralComparison(RuleInfo);

impl BooleanLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is compared with `true`, or loosely with `false`",
        ))
    }
}

impl Rule for BooleanLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let literal = literal_keyword(op.left).or_else(|| literal_keyword(op.right));
            let Some(literal) = literal.filter(|l| *l != tx0_php::kind::NULL_KW) else { continue };
            let reported = match op.op.kind() {
                EQ2 | NEQ => true,
                EQ3 => literal == TRUE_KW,
                _ => false,
            };
            if reported {
                found.push(expr);
            }
        }
        for node in found {
            cx.report(node, "a value is compared with a boolean literal")
                .note("test the value directly, or compare strictly")
                .emit();
        }
    }
}
