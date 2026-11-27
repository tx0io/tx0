use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `for (i in 10..0)` runs zero times: `..` counts up, and an empty range is not an error.
/// Counting down needs `downTo`. Likewise `0 downTo 10` and `10 until 0` are empty. Reported
/// for ranges whose ends are integer literals.
pub(crate) struct EmptyRange(RuleInfo);

impl EmptyRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a range of literals is empty because its start is past its end",
        ))
    }
}

impl Default for EmptyRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            let Some((left, right)) = operands(node) else { continue };
            let (Some(start), Some(end)) = (int_value(left), int_value(right)) else { continue };
            let (operator, empty, fix) = match (op.kind(), token_text(op)) {
                (RANGE, _) => ("..", start > end, "downTo"),
                (RANGE_UNTIL, _) => ("..<", start >= end, "downTo"),
                (IDENT, "until") => ("until", start > end, "downTo"),
                (IDENT, "downTo") => ("downTo", start < end, ".."),
                _ => continue,
            };
            if !empty {
                continue;
            }
            cx.report(node, format!("`{start} {operator} {end}` is empty"))
                .note(format!("use `{fix}` to count the other way"))
                .emit();
        }
    }
}
