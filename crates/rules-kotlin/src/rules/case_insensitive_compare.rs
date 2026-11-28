use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `a.lowercase() == b.lowercase()` makes two new strings to compare them.
/// `a.equals(b, ignoreCase = true)` compares in place.
pub(crate) struct CaseInsensitiveCompare(RuleInfo);

impl CaseInsensitiveCompare {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-converted-for-comparison",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "two strings are compared after converting both to the same case",
        ))
    }
}

impl Default for CaseInsensitiveCompare {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseInsensitiveCompare {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| !matches!(op.kind(), EQ2 | NEQ)) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let case = |e| {
                Call::of(unparen(e))
                    .filter(|c| c.arg_count() == 0 && c.receiver().is_some())
                    .and_then(Call::name)
                    .filter(|n| matches!(*n, "lowercase" | "uppercase" | "toLowerCase" | "toUpperCase"))
            };
            let (Some(a), Some(b)) = (case(left), case(right)) else { continue };
            if a != b {
                continue;
            }
            cx.report(node, format!("both sides are converted with `{a}()` only to compare them"))
                .note("use `equals(other, ignoreCase = true)`")
                .emit();
        }
    }
}
