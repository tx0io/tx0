use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::types::{type_of, unbox};

/// `x++` on a `float` or `double` reads like counting, but floating-point numbers lose
/// whole steps once they are large: from 2^24 on, `f++` on a `float` leaves it unchanged.
/// Counting belongs in an integer type; a floating-point value is better changed with an
/// explicit `+= 1.0` that shows what it is.
pub(crate) struct FloatCounter(RuleInfo);

impl FloatCounter {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-increment",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a floating-point variable is changed with `++` or `--`",
        ))
    }
}

impl Default for FloatCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatCounter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [PREFIX_EXPR, POSTFIX_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(operator) = expr.child_tokens().find(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
                else {
                    continue;
                };
                let Some(operand) = expr.first_child() else { continue };
                if type_of(&scopes, operand).map(unbox).is_some_and(super::super::types::Type::is_floating) {
                    found.push((expr, String::from_utf8_lossy(operator.text()).into_owned()));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (expr, operator) in found {
            cx.report(expr, format!("`{operator}` is applied to a floating-point value")).emit();
        }
    }
}
