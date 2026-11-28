use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::BINARY_EXPR;

use super::facts::int_value;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, operation, unparen};
use crate::types::{STRING, type_of};

/// `name.indexOf(':') > 0` is false when the colon is the first character: `indexOf`
/// returns 0 for a match at the start and -1 for none, as the `String` documentation says.
/// The test for a match is `>= 0`, or `contains`.
///
/// Reported is `indexOf(...) > 0` or `0 < indexOf(...)` on a string.
pub(crate) struct IndexOfPositive(RuleInfo);

impl IndexOfPositive {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-of-positive",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the result of indexOf is compared with > 0, which misses a match at the start",
        ))
    }
}

impl Default for IndexOfPositive {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexOfPositive {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let call = match op.operator {
                ">" if int_value(op.right) == Some(0) => op.left,
                "<" if int_value(op.left) == Some(0) => op.right,
                _ => continue,
            };
            let Some(parts) = Call::of(unparen(call)) else { continue };
            if parts.named("indexOf")
                && parts.arg_count() == 1
                && parts.receiver.is_some_and(|r| type_of(&scopes, r) == Some(STRING))
            {
                found.push((expr, format!("`{}` misses a match at index 0", one_line(cx, expr))));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
