use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{BINARY_EXPR, LITERAL, STRING_LITERAL};

use super::support::string_value;
use crate::syntax::{operation, unparen};

/// `"" + 42` turns a constant into text by concatenation, which reads like an accident;
/// `"42"` or `String.valueOf(42)` says it directly.
///
/// Reported is an empty string literal joined with `+` to a number, character or boolean
/// literal.
pub(crate) struct EmptyStringConversion(RuleInfo);

impl EmptyStringConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-string-conversion",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a literal is turned into a string by adding it to an empty string",
        ))
    }
}

impl Default for EmptyStringConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyStringConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "+") else { continue };
            for (a, b) in [(op.left, op.right), (op.right, op.left)] {
                let empty = string_value(a).is_some_and(|s| s.is_empty());
                let b = unparen(b);
                let literal = b.kind() == LITERAL
                    && b.first_token().is_some_and(|t| {
                        t.kind() != STRING_LITERAL
                            && t.kind() != tx0_java::kind::NULL_KW
                            && t.kind() != tx0_java::kind::TEXT_BLOCK
                    });
                if empty && literal {
                    found.push((expr, "a literal is made a string by adding it to `\"\"`"));
                    break;
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
