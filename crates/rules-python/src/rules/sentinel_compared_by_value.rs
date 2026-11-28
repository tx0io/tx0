use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, BANG_EQ, COMPARE_EXPR, EQ_EQ, MODULE, NAME};
use tx0_rule::{Context, Rule};

use crate::api::{Args, callee_last};

use super::info;

/// A module-level `_MISSING = object()` is a unique marker; `x == _MISSING` calls the `__eq__` of
/// `x`, which may say yes for unrelated objects or fail, while `x is _MISSING` asks the one
/// question that matters.
pub(crate) struct SentinelComparedByValue(RuleInfo);

impl SentinelComparedByValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "sentinel-compared-by-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a value is compared with `==` to a sentinel made by `object()`, where only `is` tests for that very object",
        ))
    }
}

impl Default for SentinelComparedByValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SentinelComparedByValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("object()") {
            return;
        }
        let mut sentinels: Vec<&[u8]> = Vec::new();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            if let [target, value] = parts.as_slice()
                && target.kind() == NAME
                && callee_last(*value) == Some(b"object")
                && Args::of(*value).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty())
            {
                sentinels.push(target.text());
            }
        }
        if sentinels.is_empty() {
            return;
        }
        for compare in cx.nodes_of(COMPARE_EXPR) {
            if !compare.child_tokens().any(|t| t.kind() == EQ_EQ || t.kind() == BANG_EQ) {
                continue;
            }
            if let Some(side) = compare.children().find(|c| c.kind() == NAME && sentinels.contains(&c.text()))
            {
                cx.report(side, "a sentinel object is compared with `==`; `is` tests for the object itself")
                    .emit();
            }
        }
    }
}
