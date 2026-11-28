use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, one_line, operation, unparen};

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
                let shown = one_line(cx, expr);
                cx.report(expr, format!("`{shown}` counts every element to test for emptiness"))
                    .note("use `Any()`")
                    .emit();
            }
        }
    }
}
