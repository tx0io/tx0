use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BINARY_EXPR, ELEMENT_ACCESS, INVOCATION_EXPR, MEMBER_ACCESS, NAME_REF, PAREN_EXPR, THIS_EXPR,
};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::syntax::{Call, operation, snippet, unparen};

/// `items.Count() > 0` enumerates the whole sequence to count it, only to learn whether it is
/// empty. `items.Any()` stops at the first element. Collections with a `Count` property make
/// the call cheap, but the property says the same more directly.
pub(crate) struct CountInsteadOfAny(RuleInfo);

impl CountInsteadOfAny {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-instead-of-any",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`Count()` is compared with zero where `Any()` would stop at the first element",
        ))
    }
}

impl Default for CountInsteadOfAny {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountInsteadOfAny {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (count, value) = match (Call::of(unparen(op.left)), Call::of(unparen(op.right))) {
                (Some(c), _) => (c, op.right),
                (_, Some(c)) => (c, op.left),
                _ => continue,
            };
            if !count.named("Count") || count.arg_count() != 0 || count.receiver.is_none() {
                continue;
            }
            let zero = value.text() == b"0";
            let one = value.text() == b"1";
            let tests_empty = match op.operator {
                "==" | "!=" | ">" | "<=" => zero,
                ">=" | "<" => one,
                _ => false,
            };
            if tests_empty {
                let shown = snippet(expr);
                let count_left = Call::of(unparen(op.left)).is_some();
                // Whether the comparison is true for an empty sequence.
                let empty = matches!(
                    (op.operator, count_left),
                    ("==" | "<=" | "<", true) | ("==" | ">=" | ">", false)
                );
                let Some(receiver_node) = count.receiver else { continue };
                let mut receiver = String::from_utf8_lossy(receiver_node.text()).into_owned();
                let simple =
                    [NAME_REF, MEMBER_ACCESS, INVOCATION_EXPR, PAREN_EXPR, THIS_EXPR, ELEMENT_ACCESS]
                        .contains(&receiver_node.kind());
                if !simple {
                    receiver = format!("({receiver})");
                }
                let negation = if empty { "!" } else { "" };
                let replacement = format!("{negation}{receiver}.Any()");
                cx.report(expr, format!("`{shown}` counts every element to test for emptiness"))
                    .note("use `Any()`")
                    .fix(Applicability::Unsafe, "use `Any()`", vec![replace(expr, replacement)])
                    .emit();
            }
        }
    }
}
